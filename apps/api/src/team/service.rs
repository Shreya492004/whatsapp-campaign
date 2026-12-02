//! services/teamService.ts on the server: role permission, seat quota and
//! resource-state checks, with the same messages.

use uuid::Uuid;

use crate::audit;
use crate::auth::extract::ClientInfo;
use crate::auth::service::{is_valid_email, issue_session, normalize_email, IssuedSession};
use crate::auth::{password, repo as auth_repo};
use crate::entitlements::{self, Entitlements};
use crate::error::{ApiError, ApiResult};
use crate::integrations::mail::Email;
use crate::jobs::handlers::MAIL_SEND;
use crate::jobs::queue::{self, NewJob};
use crate::notifications::{self, Kind};
use crate::permissions::{assignable_roles, has_permission, Permission, Role};
use crate::state::AppState;
use crate::team::dto::{
    Invitation, InvitationStatus, Member, MemberStatus, PublicInvitation, TeamSnapshot,
};
use crate::team::repo;
use crate::tenancy::{self, Actor, OrgCtx, OrgId};

/// `canManageMember` in config/permissions.ts.
pub fn can_manage_member(actor: &Actor, target_id: Uuid, target_role: Role) -> bool {
    has_permission(actor.role, Permission::TeamManage)
        && actor.id != target_id
        && assignable_roles(actor.role).contains(&target_role)
}

fn require_seat(ent: &Entitlements, used: i64) -> ApiResult<()> {
    ent.require_quota(used, ent.plan.limits.team_members, "team member seats")
}

pub async fn snapshot(state: &AppState, ctx: &OrgCtx) -> ApiResult<TeamSnapshot> {
    let mut conn = state.db.acquire().await?;
    repo::expire_stale(&mut conn, ctx.org()).await?;
    let ent = entitlements::load(&mut conn, ctx.org()).await?;
    Ok(TeamSnapshot {
        members: repo::list_members(&mut conn, ctx.org()).await?,
        invitations: repo::list_invitations(&mut conn, ctx.org()).await?,
        audit: audit::list(&mut *conn, ctx.org(), Some("team")).await?,
        seat_limit: ent.plan.limits.team_members,
        seats_used: repo::seats_used(&mut conn, ctx.org()).await?,
        plan_name: ent.plan.name,
    })
}

pub async fn active_members(state: &AppState, ctx: &OrgCtx) -> ApiResult<Vec<Member>> {
    let mut conn = state.db.acquire().await?;
    Ok(repo::list_members(&mut conn, ctx.org())
        .await?
        .into_iter()
        .filter(|m| m.status == MemberStatus::Active)
        .collect())
}

fn invitation_email(state: &AppState, org_name: &str, invite: &Invitation) -> Email {
    let link = format!("{}/invite/{}", state.config.app_base_url, invite.id);
    Email {
        to: invite.email.clone(),
        subject: format!("{} invited you to {org_name} on Zenvora", invite.invited_by),
        text: format!(
            "{} invited you to join {org_name} on Zenvora as {}.\n\n\
             Accept the invitation: {link}\n\n\
             The link expires in {} days. If you weren't expecting this, you can ignore it.",
            invite.invited_by,
            invite.role.label(),
            repo::INVITATION_TTL_DAYS
        ),
    }
}

/// Queues the email in the same transaction as the invitation, so it is sent
/// (with retries) exactly when the invitation exists.
async fn queue_invitation_email(
    state: &AppState,
    tx: &mut sqlx::PgConnection,
    org: &OrgId,
    invite: &Invitation,
) -> ApiResult<()> {
    let org_name = repo::org_name(tx, org).await?;
    let email = invitation_email(state, &org_name, invite);
    let job = NewJob::new(MAIL_SEND, &email)?.org(org).max_attempts(5);
    queue::enqueue(&mut *tx, job).await?;
    Ok(())
}

pub async fn invite(
    state: &AppState,
    ctx: &OrgCtx,
    email: &str,
    role: Role,
) -> ApiResult<Invitation> {
    let email = normalize_email(email);
    if email.is_empty() {
        return Err(ApiError::validation("Enter an email address."));
    }
    if !is_valid_email(&email) {
        return Err(ApiError::validation(
            "Enter a valid email address, like name@company.com.",
        ));
    }
    if !assignable_roles(ctx.actor.role).contains(&role) {
        return Err(ApiError::forbidden(format!(
            "You can't invite someone as {}.",
            role.label()
        )));
    }

    let mut tx = state.db.begin().await?;
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    repo::expire_stale(&mut tx, ctx.org()).await?;
    if repo::is_member_email(&mut tx, ctx.org(), &email).await? {
        return Err(ApiError::conflict(
            "This person is already a member of the organization.",
        ));
    }
    if repo::has_pending_invitation(&mut tx, ctx.org(), &email).await? {
        return Err(ApiError::conflict(
            "A pending invitation already exists for this email.",
        ));
    }
    require_seat(&ent, repo::seats_used(&mut tx, ctx.org()).await?)?;
    let invite = repo::insert_invitation(&mut tx, ctx.org(), &email, role, &ctx.actor).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "team",
        &format!("invited {email} as {}", role.label()),
    )
    .await?;
    queue_invitation_email(state, &mut tx, ctx.org(), &invite).await?;
    tx.commit().await?;
    Ok(invite)
}

/// `findManageableInvite`.
async fn manageable_invite(
    tx: &mut sqlx::PgConnection,
    ctx: &OrgCtx,
    id: Uuid,
) -> ApiResult<Invitation> {
    let invite = repo::find_invitation_for_update(tx, ctx.org(), id)
        .await?
        .ok_or_else(|| ApiError::not_found("This invitation no longer exists."))?;
    if !assignable_roles(ctx.actor.role).contains(&invite.role) {
        return Err(ApiError::forbidden("You can't manage this invitation."));
    }
    Ok(invite)
}

pub async fn resend(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    repo::expire_stale(&mut tx, ctx.org()).await?;
    let invite = manageable_invite(&mut tx, ctx, id).await?;
    match invite.status {
        InvitationStatus::Revoked | InvitationStatus::Accepted => {
            return Err(ApiError::conflict("This invitation can't be resent."));
        }
        InvitationStatus::Expired => {
            require_seat(&ent, repo::seats_used(&mut tx, ctx.org()).await?)?;
        }
        InvitationStatus::Pending => {}
    }
    repo::resend_invitation(&mut tx, ctx.org(), id).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "team",
        &format!("resent the invitation to {}", invite.email),
    )
    .await?;
    let refreshed = repo::find_invitation_for_update(&mut tx, ctx.org(), id)
        .await?
        .ok_or_else(ApiError::internal)?;
    queue_invitation_email(state, &mut tx, ctx.org(), &refreshed).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn revoke(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    repo::expire_stale(&mut tx, ctx.org()).await?;
    let invite = manageable_invite(&mut tx, ctx, id).await?;
    if invite.status != InvitationStatus::Pending {
        return Err(ApiError::conflict(
            "Only pending invitations can be revoked.",
        ));
    }
    repo::set_invitation_status(&mut tx, ctx.org(), id, "revoked", None).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "team",
        &format!("revoked the invitation to {}", invite.email),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// `findManageableMember`.
async fn manageable_member(
    tx: &mut sqlx::PgConnection,
    ctx: &OrgCtx,
    id: Uuid,
) -> ApiResult<Member> {
    let member = repo::find_member_for_update(tx, ctx.org(), id)
        .await?
        .ok_or_else(|| ApiError::not_found("This member no longer exists."))?;
    if !can_manage_member(&ctx.actor, member.id, member.role) {
        return Err(ApiError::forbidden("You can't manage this member."));
    }
    Ok(member)
}

pub async fn change_role(state: &AppState, ctx: &OrgCtx, id: Uuid, role: Role) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let member = manageable_member(&mut tx, ctx, id).await?;
    if !assignable_roles(ctx.actor.role).contains(&role) {
        return Err(ApiError::forbidden(format!(
            "You can't assign the {} role.",
            role.label()
        )));
    }
    if member.role == role {
        return Ok(());
    }
    repo::set_member_role(&mut tx, ctx.org(), id, role).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "team",
        &format!(
            "changed {}'s role from {} to {}",
            member.name,
            member.role.label(),
            role.label()
        ),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

pub async fn set_status(
    state: &AppState,
    ctx: &OrgCtx,
    id: Uuid,
    status: MemberStatus,
) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let ent = entitlements::lock(&mut tx, ctx.org()).await?;
    let member = manageable_member(&mut tx, ctx, id).await?;
    if member.status == status {
        return Ok(());
    }
    if status == MemberStatus::Active {
        require_seat(&ent, repo::seats_used(&mut tx, ctx.org()).await?)?;
    }
    repo::set_member_status(&mut tx, ctx.org(), id, status).await?;
    let verb = if status == MemberStatus::Active {
        "reactivated"
    } else {
        "deactivated"
    };
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "team",
        &format!("{verb} {}", member.name),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Removes the membership. Conversations assigned to the member become
/// unassigned through their foreign key (ON DELETE SET NULL).
pub async fn remove(state: &AppState, ctx: &OrgCtx, id: Uuid) -> ApiResult<()> {
    let mut tx = state.db.begin().await?;
    let member = manageable_member(&mut tx, ctx, id).await?;
    repo::delete_member(&mut tx, ctx.org(), id).await?;
    audit::record(
        &mut *tx,
        ctx.org(),
        (&ctx.actor).into(),
        "team",
        &format!("removed {} from the organization", member.name),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

fn invalid_link() -> ApiError {
    ApiError::not_found("This invitation link is invalid.")
}

async fn resolve(state: &AppState, invitation_id: Uuid) -> ApiResult<OrgId> {
    tenancy::resolve_invitation(&state.db, invitation_id)
        .await?
        .ok_or_else(invalid_link)
}

/// Public: what the invite link shows before the invitee signs in.
pub async fn get_public(state: &AppState, invitation_id: Uuid) -> ApiResult<PublicInvitation> {
    let org = resolve(state, invitation_id).await?;
    let mut tx = state.db.begin().await?;
    repo::expire_stale(&mut tx, &org).await?;
    let invitation = repo::find_invitation_for_update(&mut tx, &org, invitation_id)
        .await?
        .ok_or_else(invalid_link)?;
    let org_name = repo::org_name(&mut tx, &org).await?;
    tx.commit().await?;
    Ok(PublicInvitation {
        invitation,
        org_id: org.as_uuid(),
        org_name,
    })
}

pub struct Accepted {
    pub session: IssuedSession,
    pub org_id: Uuid,
    pub actor: Actor,
}

/// Accepts a single-use invitation: joins the inviting business, never
/// creates a new one. Someone who already has a Zenvora account proves it with
/// that account's password and gains another membership.
pub async fn accept(
    state: &AppState,
    invitation_id: Uuid,
    name: &str,
    password_input: String,
    client: &ClientInfo,
) -> ApiResult<Accepted> {
    let org = resolve(state, invitation_id).await?;
    let name = name.trim();
    if name.is_empty() {
        return Err(ApiError::validation("Enter your name."));
    }
    if name.chars().count() > 120 {
        return Err(ApiError::validation(
            "Use at most 120 characters for names.",
        ));
    }
    password::check_new_password(&password_input, "Use a password of at least 10 characters.")?;

    let mut tx = state.db.begin().await?;
    repo::expire_stale(&mut tx, &org).await?;
    let invite = repo::find_invitation_for_update(&mut tx, &org, invitation_id)
        .await?
        .ok_or_else(invalid_link)?;
    match invite.status {
        InvitationStatus::Expired => {
            return Err(ApiError::conflict(
                "This invitation has expired. Ask your admin to resend it.",
            ))
        }
        InvitationStatus::Revoked => {
            return Err(ApiError::conflict("This invitation was revoked."))
        }
        InvitationStatus::Accepted => {
            return Err(ApiError::conflict("This invitation has already been used."))
        }
        InvitationStatus::Pending => {}
    }
    if repo::is_member_email(&mut tx, &org, &invite.email).await? {
        return Err(ApiError::conflict(
            "You're already a member of this organization. Log in instead.",
        ));
    }

    let (user_id, member_name) =
        match auth_repo::find_user_by_email(&mut *tx, &invite.email).await? {
            Some(user) => {
                if !password::verify(password_input, Some(user.password_hash)).await? {
                    return Err(ApiError::unauthorized(
                        "This email already has a Zenvora account. Enter its password to accept.",
                    )
                    .with_code("existing_account_password"));
                }
                (user.id, user.name)
            }
            None => {
                let hash = password::hash(password_input).await?;
                let id = auth_repo::insert_user(&mut tx, &invite.email, name, &hash)
                    .await?
                    .ok_or_else(|| ApiError::conflict("Please try again."))?;
                (id, name.to_owned())
            }
        };

    let member_id = auth_repo::insert_member(&mut tx, &org, user_id, invite.role).await?;
    repo::set_invitation_status(&mut tx, &org, invitation_id, "accepted", Some(member_id)).await?;
    let label = invite.role.label();
    audit::record(
        &mut *tx,
        &org,
        audit::By::Member {
            id: member_id,
            name: &member_name,
        },
        "team",
        &format!("accepted the invitation and joined as {label}"),
    )
    .await?;
    notifications::notify(
        &mut tx,
        &org,
        Kind::Invitation,
        "Invitation accepted",
        &format!("{member_name} joined as {label}."),
        Some("/app/team"),
    )
    .await?;
    let session = issue_session(state, &mut *tx, user_id, client).await?;
    tx.commit().await?;

    Ok(Accepted {
        session,
        org_id: org.as_uuid(),
        actor: Actor {
            id: member_id,
            name: member_name,
            role: invite.role,
        },
    })
}

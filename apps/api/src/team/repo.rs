//! Members and invitations of one business. Every function takes the `OrgId`
//! and filters by it.

use sqlx::PgConnection;
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};
use crate::permissions::Role;
use crate::team::dto::{Invitation, InvitationStatus, Member, MemberStatus};
use crate::tenancy::{Actor, OrgId};

pub const INVITATION_TTL_DAYS: i32 = 7;

fn role(s: &str) -> ApiResult<Role> {
    s.parse().map_err(ApiError::from)
}

fn member_status(s: &str) -> MemberStatus {
    if s == "active" {
        MemberStatus::Active
    } else {
        MemberStatus::Deactivated
    }
}

fn invitation_status(s: &str) -> InvitationStatus {
    match s {
        "pending" => InvitationStatus::Pending,
        "expired" => InvitationStatus::Expired,
        "revoked" => InvitationStatus::Revoked,
        _ => InvitationStatus::Accepted,
    }
}

/// `expireStaleInvitations`.
pub async fn expire_stale(conn: &mut PgConnection, org: &OrgId) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE invitations SET status = 'expired'
         WHERE organization_id = $1 AND status = 'pending' AND expires_at <= now()",
        org.as_uuid()
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn list_members(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<Member>> {
    let rows = sqlx::query!(
        r#"SELECT m.id, u.name, u.email, m.role, m.status, m.joined_at, m.last_login_at
           FROM organization_members m JOIN users u ON u.id = m.user_id
           WHERE m.organization_id = $1
           ORDER BY m.joined_at, m.id"#,
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?;
    rows.into_iter()
        .map(|r| {
            Ok(Member {
                id: r.id,
                name: r.name,
                email: r.email,
                role: role(&r.role)?,
                status: member_status(&r.status),
                joined_at: r.joined_at,
                last_login_at: r.last_login_at,
            })
        })
        .collect()
}

/// Loads one member and locks the row for the rest of the transaction.
pub async fn find_member_for_update(
    conn: &mut PgConnection,
    org: &OrgId,
    member_id: Uuid,
) -> ApiResult<Option<Member>> {
    let row = sqlx::query!(
        r#"SELECT m.id, u.name, u.email, m.role, m.status, m.joined_at, m.last_login_at
           FROM organization_members m JOIN users u ON u.id = m.user_id
           WHERE m.organization_id = $1 AND m.id = $2
           FOR UPDATE OF m"#,
        org.as_uuid(),
        member_id
    )
    .fetch_optional(&mut *conn)
    .await?;
    row.map(|r| {
        Ok(Member {
            id: r.id,
            name: r.name,
            email: r.email,
            role: role(&r.role)?,
            status: member_status(&r.status),
            joined_at: r.joined_at,
            last_login_at: r.last_login_at,
        })
    })
    .transpose()
}

/// Active memberships plus pending invitations hold a seat.
pub async fn seats_used(conn: &mut PgConnection, org: &OrgId) -> ApiResult<i64> {
    Ok(sqlx::query_scalar!(
        r#"SELECT
             (SELECT count(*) FROM organization_members
               WHERE organization_id = $1 AND status = 'active')
           + (SELECT count(*) FROM invitations
               WHERE organization_id = $1 AND status = 'pending' AND expires_at > now())
           AS "used!""#,
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn is_member_email(conn: &mut PgConnection, org: &OrgId, email: &str) -> ApiResult<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (
             SELECT 1 FROM organization_members m JOIN users u ON u.id = m.user_id
             WHERE m.organization_id = $1 AND u.email = $2) AS "exists!""#,
        org.as_uuid(),
        email
    )
    .fetch_one(&mut *conn)
    .await?)
}

pub async fn has_pending_invitation(
    conn: &mut PgConnection,
    org: &OrgId,
    email: &str,
) -> ApiResult<bool> {
    Ok(sqlx::query_scalar!(
        r#"SELECT EXISTS (
             SELECT 1 FROM invitations
             WHERE organization_id = $1 AND email = $2 AND status = 'pending') AS "exists!""#,
        org.as_uuid(),
        email
    )
    .fetch_one(&mut *conn)
    .await?)
}

struct InvitationRow {
    id: Uuid,
    email: String,
    role: String,
    invited_by_name: String,
    sent_at: chrono::DateTime<chrono::Utc>,
    expires_at: chrono::DateTime<chrono::Utc>,
    status: String,
}

impl InvitationRow {
    fn into_dto(self) -> ApiResult<Invitation> {
        Ok(Invitation {
            id: self.id,
            email: self.email,
            role: role(&self.role)?,
            invited_by: self.invited_by_name,
            sent_at: self.sent_at,
            expires_at: self.expires_at,
            status: invitation_status(&self.status),
        })
    }
}

pub async fn insert_invitation(
    conn: &mut PgConnection,
    org: &OrgId,
    email: &str,
    invite_role: Role,
    by: &Actor,
) -> ApiResult<Invitation> {
    sqlx::query_as!(
        InvitationRow,
        "INSERT INTO invitations
           (organization_id, email, role, invited_by_member_id, invited_by_name, expires_at)
         VALUES ($1, $2, $3, $4, $5, now() + make_interval(days => $6))
         RETURNING id, email, role, invited_by_name, sent_at, expires_at, status",
        org.as_uuid(),
        email,
        invite_role.as_str(),
        by.id,
        by.name,
        INVITATION_TTL_DAYS
    )
    .fetch_one(&mut *conn)
    .await?
    .into_dto()
}

pub async fn list_invitations(conn: &mut PgConnection, org: &OrgId) -> ApiResult<Vec<Invitation>> {
    sqlx::query_as!(
        InvitationRow,
        "SELECT id, email, role, invited_by_name, sent_at, expires_at, status
         FROM invitations WHERE organization_id = $1
         ORDER BY sent_at DESC, id",
        org.as_uuid()
    )
    .fetch_all(&mut *conn)
    .await?
    .into_iter()
    .map(InvitationRow::into_dto)
    .collect()
}

pub async fn find_invitation_for_update(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
) -> ApiResult<Option<Invitation>> {
    sqlx::query_as!(
        InvitationRow,
        "SELECT id, email, role, invited_by_name, sent_at, expires_at, status
         FROM invitations WHERE organization_id = $1 AND id = $2
         FOR UPDATE",
        org.as_uuid(),
        id
    )
    .fetch_optional(&mut *conn)
    .await?
    .map(InvitationRow::into_dto)
    .transpose()
}

pub async fn resend_invitation(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE invitations
         SET status = 'pending', sent_at = now(), expires_at = now() + make_interval(days => $3)
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        INVITATION_TTL_DAYS
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn set_invitation_status(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    status: &str,
    accepted_member: Option<Uuid>,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE invitations SET status = $3, accepted_member_id = COALESCE($4, accepted_member_id)
         WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        status,
        accepted_member
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn set_member_role(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    new_role: Role,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE organization_members SET role = $3 WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        new_role.as_str()
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn set_member_status(
    conn: &mut PgConnection,
    org: &OrgId,
    id: Uuid,
    status: MemberStatus,
) -> ApiResult<()> {
    sqlx::query!(
        "UPDATE organization_members SET status = $3 WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id,
        status.as_str()
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn delete_member(conn: &mut PgConnection, org: &OrgId, id: Uuid) -> ApiResult<()> {
    sqlx::query!(
        "DELETE FROM organization_members WHERE organization_id = $1 AND id = $2",
        org.as_uuid(),
        id
    )
    .execute(&mut *conn)
    .await?;
    Ok(())
}

pub async fn org_name(conn: &mut PgConnection, org: &OrgId) -> ApiResult<String> {
    Ok(sqlx::query_scalar!(
        "SELECT name FROM organizations WHERE id = $1",
        org.as_uuid()
    )
    .fetch_one(&mut *conn)
    .await?)
}

//! Sign-up, login, choose-org, refresh, logout and password change. Messages
//! are the ones services/authService.ts and the auth pages show.

use chrono::{Duration, Utc};
use uuid::Uuid;

use crate::audit;
use crate::auth::dto::{LoginResult, Membership, RegisterRequest};
use crate::auth::extract::ClientInfo;
use crate::auth::password::{self, check_new_password};
use crate::auth::{repo, throttle, tokens};
use crate::entitlements;
use crate::error::{ApiError, ApiResult};
use crate::permissions::Role;
use crate::state::AppState;
use crate::tenancy::{self, deactivated, not_a_member, Actor, NewOrganization};

/// A rotated-out refresh token presented within this window is treated as two
/// tabs refreshing at once (the client retries) rather than as theft.
const REFRESH_RACE_GRACE_SECS: i64 = 10;

/// `normalizeEmail` in utils/format.ts.
pub fn normalize_email(value: &str) -> String {
    value.trim().to_lowercase()
}

/// `isValidEmail` in utils/format.ts: `/^[^\s@]+@[^\s@]+\.[^\s@]+$/`.
pub fn is_valid_email(value: &str) -> bool {
    let Some((local, domain)) = value.split_once('@') else {
        return false;
    };
    let ok = |s: &str| !s.is_empty() && !s.contains('@') && !s.chars().any(char::is_whitespace);
    if !ok(local) || !ok(domain) {
        return false;
    }
    // The domain needs a dot with at least one character on each side; the
    // regex backtracks, so any such dot will do.
    domain
        .char_indices()
        .any(|(i, c)| c == '.' && i > 0 && i + 1 < domain.len())
}

/// `isValidPhone` in services/whatsappService.ts: E.164 after stripping formatting.
pub fn is_valid_phone(value: &str) -> bool {
    let trimmed = value.trim();
    let digits: String = trimmed.chars().filter(char::is_ascii_digit).collect();
    trimmed.starts_with('+') && (8..=15).contains(&digits.len()) && !digits.starts_with('0')
}

fn invalid_credentials() -> ApiError {
    ApiError::unauthorized("Email or password is incorrect.").with_code("invalid_credentials")
}

/// A new session plus its refresh token, ready for the cookie.
pub struct IssuedSession {
    pub session_id: Uuid,
    pub refresh_token: String,
    pub access_token: String,
    pub expires_in: i64,
}

pub(crate) async fn issue_session(
    state: &AppState,
    db: impl sqlx::PgExecutor<'_>,
    user_id: Uuid,
    client: &ClientInfo,
) -> ApiResult<IssuedSession> {
    let refresh_token = tokens::new_refresh_token();
    let hash = tokens::hash_refresh_token(&refresh_token);
    let device = client.device();
    let session_id = repo::create_session(
        db,
        repo::NewSession {
            user_id,
            token_hash: &hash,
            device: &device,
            user_agent: client.user_agent.as_deref(),
            ip: &client.ip,
        },
    )
    .await?;
    let (access_token, expires_in) = state.tokens.issue(user_id, session_id)?;
    Ok(IssuedSession {
        session_id,
        refresh_token,
        access_token,
        expires_in,
    })
}

pub struct Registered {
    pub session: IssuedSession,
    pub org_id: Uuid,
    pub actor: Actor,
}

/// `authService.register`: a new, empty business with its Owner, on a trial.
pub async fn register(
    state: &AppState,
    input: RegisterRequest,
    client: &ClientInfo,
) -> ApiResult<Registered> {
    let business_name = input.business_name.trim();
    let owner_name = input.owner_name.trim();
    let email = normalize_email(&input.email);
    let phone = input.phone.trim();
    let timezone = input.timezone.trim();

    // The sign-up form's field rules, enforced again here.
    if business_name.is_empty() {
        return Err(ApiError::validation("Enter your business name."));
    }
    if owner_name.is_empty() {
        return Err(ApiError::validation("Enter your name."));
    }
    if !is_valid_email(&email) {
        return Err(ApiError::validation("Enter a valid work email."));
    }
    if !is_valid_phone(phone) {
        return Err(ApiError::validation(
            "Include the country code, like +91 98765 43210.",
        ));
    }
    check_new_password(&input.password, "Use at least 10 characters.")?;
    if business_name.chars().count() > 120 || owner_name.chars().count() > 120 {
        return Err(ApiError::validation(
            "Use at most 120 characters for names.",
        ));
    }
    let timezone = if timezone.is_empty() { "UTC" } else { timezone };

    if !repo::signups_enabled(&state.db).await? {
        return Err(ApiError::forbidden(
            "New sign-ups are paused right now. Please try again later or contact sales.",
        )
        .with_code("signups_paused"));
    }

    let password_hash = password::hash(input.password).await?;

    let mut tx = state.db.begin().await?;
    let user_id = repo::insert_user(&mut tx, &email, owner_name, &password_hash)
        .await?
        .ok_or_else(|| {
            ApiError::conflict("An account with this email already exists. Log in instead.")
                .with_code("email_taken")
        })?;
    let org = tenancy::create_organization(
        &mut tx,
        NewOrganization {
            name: business_name,
            email: &email,
            phone,
            timezone,
        },
    )
    .await?;
    let member_id = repo::insert_member(&mut tx, &org, user_id, Role::Owner).await?;
    entitlements::start_trial(&mut tx, &org).await?;
    audit::record(
        &mut *tx,
        &org,
        audit::By::Member {
            id: member_id,
            name: owner_name,
        },
        "settings",
        &format!("created the organization {business_name}"),
    )
    .await?;
    let session = issue_session(state, &mut *tx, user_id, client).await?;
    tx.commit().await?;

    Ok(Registered {
        session,
        org_id: org.as_uuid(),
        actor: Actor {
            id: member_id,
            name: owner_name.to_owned(),
            role: Role::Owner,
        },
    })
}

/// `authService.login`.
pub async fn login(
    state: &AppState,
    email: &str,
    password_input: String,
    client: &ClientInfo,
) -> ApiResult<(IssuedSession, LoginResult)> {
    let email = normalize_email(email);
    if email.is_empty() || password_input.is_empty() {
        return Err(ApiError::validation("Enter your email and password."));
    }
    throttle::check(&state.db, &email, &client.ip).await?;

    let user = repo::find_user_by_email(&state.db, &email).await?;
    let ok = password::verify(
        password_input,
        user.as_ref().map(|u| u.password_hash.clone()),
    )
    .await?;
    let user = match (ok, user) {
        (true, Some(user)) => user,
        _ => {
            throttle::record_failure(&state.db, &email, &client.ip).await?;
            return Err(invalid_credentials());
        }
    };

    // The password is right; only now say anything about memberships.
    let all = repo::memberships(&state.db, user.id).await?;
    if all.is_empty() {
        throttle::record_failure(&state.db, &email, &client.ip).await?;
        return Err(invalid_credentials());
    }
    let active: Vec<Membership> = all.into_iter().filter(|m| m.active).collect();
    if active.is_empty() {
        return Err(deactivated());
    }
    throttle::clear(&state.db, &email).await?;

    let session = issue_session(state, &state.db, user.id, client).await?;
    let result = if active.len() == 1 {
        let m = active.into_iter().next().expect("one membership");
        repo::touch_login(&state.db, m.actor.id).await?;
        LoginResult::Org {
            org_id: m.org_id,
            actor: m.actor,
        }
    } else {
        LoginResult::Choose {
            memberships: active,
        }
    };
    Ok((session, result))
}

/// `authService.chooseOrg`: opens one of the user's businesses and records the login.
pub async fn choose_org(state: &AppState, user_id: Uuid, org_id: Uuid) -> ApiResult<Membership> {
    let membership = repo::memberships(&state.db, user_id)
        .await?
        .into_iter()
        .find(|m| m.org_id == org_id)
        .ok_or_else(not_a_member)?;
    if !membership.active {
        return Err(deactivated());
    }
    repo::touch_login(&state.db, membership.actor.id).await?;
    Ok(membership)
}

pub enum RefreshOutcome {
    Rotated {
        refresh_token: String,
        access_token: String,
        expires_in: i64,
    },
    /// Another tab refreshed a moment ago; the browser now holds the new cookie.
    Race,
    /// No live session for this token (expired, revoked, unknown or replayed).
    Ended,
}

/// Rotates the refresh token. Replaying an old token after the grace window
/// revokes the whole session (it was probably stolen).
pub async fn refresh(state: &AppState, presented: &str) -> ApiResult<RefreshOutcome> {
    let old_hash = tokens::hash_refresh_token(presented);
    let new_token = tokens::new_refresh_token();
    let new_hash = tokens::hash_refresh_token(&new_token);

    if let Some(rotated) = repo::rotate_session(&state.db, &old_hash, &new_hash).await? {
        let (access_token, expires_in) = state.tokens.issue(rotated.user_id, rotated.session_id)?;
        return Ok(RefreshOutcome::Rotated {
            refresh_token: new_token,
            access_token,
            expires_in,
        });
    }

    match repo::find_by_previous_token(&state.db, &old_hash).await? {
        Some(replayed) if !replayed.revoked => {
            let recent = replayed
                .rotated_at
                .is_some_and(|t| Utc::now() - t < Duration::seconds(REFRESH_RACE_GRACE_SECS));
            if recent {
                Ok(RefreshOutcome::Race)
            } else {
                tracing::warn!(session_id = %replayed.session_id, "refresh token reuse detected; revoking session");
                repo::revoke_session(&state.db, replayed.session_id, "refresh_token_reuse").await?;
                Ok(RefreshOutcome::Ended)
            }
        }
        _ => Ok(RefreshOutcome::Ended),
    }
}

pub async fn logout(state: &AppState, presented: Option<&str>) -> ApiResult<()> {
    if let Some(token) = presented {
        let hash = tokens::hash_refresh_token(token);
        repo::revoke_by_token(&state.db, &hash, "logout").await?;
    }
    Ok(())
}

/// `settingsService.changePassword`.
pub async fn change_password(
    state: &AppState,
    user_id: Uuid,
    current: String,
    next: String,
) -> ApiResult<()> {
    if current.is_empty() {
        return Err(ApiError::validation("Enter your current password."));
    }
    check_new_password(&next, "Use at least 10 characters for the new password.")?;
    if next == current {
        return Err(ApiError::validation("The new password must be different."));
    }
    let user = repo::find_user(&state.db, user_id).await?;
    if !password::verify(current, Some(user.password_hash)).await? {
        return Err(
            ApiError::validation("Your current password is incorrect.").with_code("wrong_password")
        );
    }
    let hash = password::hash(next).await?;
    repo::set_password(&state.db, user_id, &hash).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn email_rules_match_the_web() {
        for ok in ["a@b.co", "first.last@example.com", "x@y.z", "a@b.c.d"] {
            assert!(is_valid_email(ok), "{ok}");
        }
        for bad in [
            "", "a@b", "a b@c.d", "@b.co", "a@.", "a@b.", "a@@b.co", "a@.co",
        ] {
            assert!(!is_valid_email(bad), "{bad}");
        }
        assert_eq!(
            normalize_email("  Taylor@Zenvora-Demo.com "),
            "taylor@zenvora-demo.com"
        );
    }

    #[test]
    fn phone_rules_match_the_web() {
        assert!(is_valid_phone("+91 98765 43210"));
        assert!(is_valid_phone("+1 (415) 555-0100"));
        assert!(!is_valid_phone("98765 43210"), "needs a country code");
        assert!(!is_valid_phone("+0123456789"));
        assert!(!is_valid_phone("+1234567"), "too short");
        assert!(!is_valid_phone("+1234567890123456"), "too long");
    }
}

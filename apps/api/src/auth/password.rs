//! Argon2id password hashing (crate defaults: m=19 MiB, t=2, p=1), run on the
//! blocking pool so it never stalls the async runtime.

use std::sync::LazyLock;

use argon2::password_hash::rand_core::OsRng;
use argon2::password_hash::{PasswordHash, PasswordHasher, PasswordVerifier, SaltString};
use argon2::Argon2;

use crate::error::{ApiError, ApiResult};

pub const MIN_PASSWORD_LEN: usize = 10;
const MAX_PASSWORD_LEN: usize = 256;

/// A real hash of a random value. Verifying against it when the email is
/// unknown keeps response times the same as for a wrong password.
static DUMMY_HASH: LazyLock<String> = LazyLock::new(|| {
    hash_blocking(&crate::auth::tokens::new_refresh_token()).expect("hashing works")
});

fn hash_blocking(password: &str) -> anyhow::Result<String> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(password.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|e| anyhow::anyhow!("argon2 hash failed: {e}"))
}

fn verify_blocking(password: &str, hash: &str) -> bool {
    PasswordHash::new(hash)
        .map(|parsed| {
            Argon2::default()
                .verify_password(password.as_bytes(), &parsed)
                .is_ok()
        })
        .unwrap_or(false)
}

/// Length rule from the sign-up and change-password forms.
pub fn check_new_password(password: &str, message: &'static str) -> ApiResult<()> {
    let len = password.chars().count();
    if len < MIN_PASSWORD_LEN {
        return Err(ApiError::validation(message));
    }
    if len > MAX_PASSWORD_LEN {
        return Err(ApiError::validation("Use at most 256 characters."));
    }
    Ok(())
}

pub async fn hash(password: String) -> ApiResult<String> {
    tokio::task::spawn_blocking(move || hash_blocking(&password))
        .await
        .map_err(|e| ApiError::from(anyhow::anyhow!(e)))?
        .map_err(ApiError::from)
}

/// Verifies `password` against `hash`, or against a dummy hash when there is
/// no user, so both paths take the same time.
pub async fn verify(password: String, hash: Option<String>) -> ApiResult<bool> {
    tokio::task::spawn_blocking(move || match hash {
        Some(h) => verify_blocking(&password, &h),
        None => {
            let _ = verify_blocking(&password, &DUMMY_HASH);
            false
        }
    })
    .await
    .map_err(|e| ApiError::from(anyhow::anyhow!(e)))
}

/// Builds the dummy hash at startup instead of on the first failed login.
pub fn init() {
    LazyLock::force(&DUMMY_HASH);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn hash_then_verify() {
        let h = hash("correct horse battery".into()).await.unwrap();
        assert!(h.starts_with("$argon2id$"));
        assert!(verify("correct horse battery".into(), Some(h.clone()))
            .await
            .unwrap());
        assert!(!verify("wrong password!".into(), Some(h)).await.unwrap());
        assert!(!verify("anything at all".into(), None).await.unwrap());
    }

    #[test]
    fn length_rule() {
        assert!(check_new_password("123456789", "short").is_err());
        assert!(check_new_password("1234567890", "short").is_ok());
        assert_eq!(
            check_new_password("abc", "Use at least 10 characters.")
                .unwrap_err()
                .message(),
            "Use at least 10 characters."
        );
    }
}

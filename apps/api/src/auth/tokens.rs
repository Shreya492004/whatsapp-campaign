//! Access tokens (15-minute HS256 JWT in the Authorization header) and refresh
//! tokens (random 256-bit values in an httpOnly cookie, stored as SHA-256).

use axum::http::header::AUTHORIZATION;
use axum::http::request::Parts;
use axum_extra::extract::cookie::{Cookie, SameSite};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use chrono::Utc;
use jsonwebtoken::{Algorithm, DecodingKey, EncodingKey, Header, Validation};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use crate::error::{ApiError, ApiResult};

pub const ACCESS_TOKEN_TTL_SECS: i64 = 15 * 60;
pub const REFRESH_TOKEN_TTL_DAYS: i64 = 30;
pub const REFRESH_COOKIE: &str = "zenvora_refresh";
/// The refresh cookie is only ever sent to the auth endpoints.
pub const REFRESH_COOKIE_PATH: &str = "/api/v1/auth";
const ISSUER: &str = "zenvora-api";
const AUDIENCE: &str = "zenvora-web";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Claims {
    /// User id.
    pub sub: Uuid,
    /// Session id (`user_sessions.id`); checked on every request.
    pub sid: Uuid,
    pub iat: i64,
    pub exp: i64,
    pub iss: String,
    pub aud: String,
}

pub struct TokenKeys {
    encoding: EncodingKey,
    decoding: DecodingKey,
    validation: Validation,
}

impl TokenKeys {
    pub fn new(secret: &[u8]) -> Self {
        let mut validation = Validation::new(Algorithm::HS256);
        validation.set_issuer(&[ISSUER]);
        validation.set_audience(&[AUDIENCE]);
        validation.set_required_spec_claims(&["exp", "iat", "iss", "aud", "sub"]);
        validation.leeway = 30;
        Self {
            encoding: EncodingKey::from_secret(secret),
            decoding: DecodingKey::from_secret(secret),
            validation,
        }
    }

    /// Returns the token and its lifetime in seconds.
    pub fn issue(&self, user_id: Uuid, session_id: Uuid) -> ApiResult<(String, i64)> {
        let now = Utc::now().timestamp();
        let claims = Claims {
            sub: user_id,
            sid: session_id,
            iat: now,
            exp: now + ACCESS_TOKEN_TTL_SECS,
            iss: ISSUER.into(),
            aud: AUDIENCE.into(),
        };
        let token =
            jsonwebtoken::encode(&Header::new(Algorithm::HS256), &claims, &self.encoding)
                .map_err(|e| ApiError::from(anyhow::anyhow!("could not sign access token: {e}")))?;
        Ok((token, ACCESS_TOKEN_TTL_SECS))
    }

    pub fn verify(&self, token: &str) -> ApiResult<Claims> {
        jsonwebtoken::decode::<Claims>(token, &self.decoding, &self.validation)
            .map(|data| data.claims)
            .map_err(|_| {
                ApiError::unauthorized("Your session has expired. Please log in again.")
                    .with_code("token_invalid")
            })
    }
}

pub fn not_signed_in() -> ApiError {
    ApiError::unauthorized("Please log in to continue.")
}

pub fn session_ended() -> ApiError {
    ApiError::unauthorized("Your session has ended. Please log in again.")
        .with_code("session_ended")
}

/// Verifies `Authorization: Bearer <jwt>`. The session row is checked by the caller.
pub fn verify_bearer(parts: &Parts, keys: &TokenKeys) -> ApiResult<Claims> {
    let header = parts
        .headers
        .get(AUTHORIZATION)
        .ok_or_else(not_signed_in)?
        .to_str()
        .map_err(|_| not_signed_in())?;
    let token = header
        .strip_prefix("Bearer ")
        .or_else(|| header.strip_prefix("bearer "))
        .ok_or_else(not_signed_in)?
        .trim();
    keys.verify(token)
}

/// A new refresh token: 32 random bytes, base64url.
pub fn new_refresh_token() -> String {
    let mut bytes = [0u8; 32];
    rand::rng().fill_bytes(&mut bytes);
    URL_SAFE_NO_PAD.encode(bytes)
}

pub fn hash_refresh_token(token: &str) -> Vec<u8> {
    Sha256::digest(token.as_bytes()).to_vec()
}

pub fn refresh_cookie(token: String, secure: bool) -> Cookie<'static> {
    Cookie::build((REFRESH_COOKIE, token))
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Strict)
        .path(REFRESH_COOKIE_PATH)
        .max_age(time::Duration::days(REFRESH_TOKEN_TTL_DAYS))
        .build()
}

/// A cookie that deletes the refresh cookie (same name and path).
pub fn clear_refresh_cookie(secure: bool) -> Cookie<'static> {
    let mut cookie = Cookie::build((REFRESH_COOKIE, ""))
        .http_only(true)
        .secure(secure)
        .same_site(SameSite::Strict)
        .path(REFRESH_COOKIE_PATH)
        .build();
    cookie.make_removal();
    cookie
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn issue_and_verify_round_trip() {
        let keys = TokenKeys::new(b"0123456789abcdef0123456789abcdef");
        let (user, session) = (Uuid::new_v4(), Uuid::new_v4());
        let (token, ttl) = keys.issue(user, session).unwrap();
        assert_eq!(ttl, 900);
        let claims = keys.verify(&token).unwrap();
        assert_eq!((claims.sub, claims.sid), (user, session));
    }

    #[test]
    fn rejects_other_keys_expired_and_alg_none() {
        let keys = TokenKeys::new(b"0123456789abcdef0123456789abcdef");
        let other = TokenKeys::new(b"fedcba9876543210fedcba9876543210");
        let (token, _) = other.issue(Uuid::new_v4(), Uuid::new_v4()).unwrap();
        assert!(keys.verify(&token).is_err());

        let now = Utc::now().timestamp();
        let expired = Claims {
            sub: Uuid::new_v4(),
            sid: Uuid::new_v4(),
            iat: now - 3600,
            exp: now - 600,
            iss: ISSUER.into(),
            aud: AUDIENCE.into(),
        };
        let token =
            jsonwebtoken::encode(&Header::new(Algorithm::HS256), &expired, &keys.encoding).unwrap();
        assert_eq!(keys.verify(&token).unwrap_err().code(), "token_invalid");

        // {"alg":"none"} with no signature.
        let unsigned = format!(
            "{}.{}.",
            URL_SAFE_NO_PAD.encode(br#"{"alg":"none","typ":"JWT"}"#),
            URL_SAFE_NO_PAD.encode(serde_json::to_vec(&expired).unwrap())
        );
        assert!(keys.verify(&unsigned).is_err());
    }

    #[test]
    fn refresh_tokens_are_random_and_hashed() {
        let (a, b) = (new_refresh_token(), new_refresh_token());
        assert_ne!(a, b);
        assert_eq!(a.len(), 43);
        assert_eq!(hash_refresh_token(&a).len(), 32);
        assert_eq!(hash_refresh_token(&a), hash_refresh_token(&a));
    }
}

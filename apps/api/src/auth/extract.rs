use std::net::SocketAddr;

use axum::extract::{ConnectInfo, FromRequestParts};
use axum::http::header::USER_AGENT;
use axum::http::request::Parts;
use uuid::Uuid;

use crate::auth::tokens;
use crate::error::{ApiError, ApiResult};
use crate::state::AppState;

/// A signed-in user acting outside any business (auth endpoints such as
/// /auth/me and /auth/choose-org). Checks the token and that the session is live.
#[derive(Debug, Clone, Copy)]
pub struct AuthUser {
    pub user_id: Uuid,
    pub session_id: Uuid,
}

impl FromRequestParts<AppState> for AuthUser {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> ApiResult<Self> {
        let claims = tokens::verify_bearer(parts, &state.tokens)?;
        let live = sqlx::query_scalar!(
            r#"SELECT EXISTS (
                 SELECT 1 FROM user_sessions
                 WHERE id = $1 AND user_id = $2 AND revoked_at IS NULL AND expires_at > now()
               ) AS "live!""#,
            claims.sid,
            claims.sub
        )
        .fetch_one(&state.db)
        .await?;
        if !live {
            return Err(tokens::session_ended());
        }
        Ok(Self {
            user_id: claims.sub,
            session_id: claims.sid,
        })
    }
}

/// Where a request came from, for session records and login throttling.
#[derive(Debug, Clone)]
pub struct ClientInfo {
    pub ip: String,
    pub user_agent: Option<String>,
}

impl ClientInfo {
    /// "Chrome on Windows", like the web app's session list.
    pub fn device(&self) -> String {
        describe_device(self.user_agent.as_deref().unwrap_or(""))
    }
}

impl FromRequestParts<AppState> for ClientInfo {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> ApiResult<Self> {
        let forwarded = state
            .config
            .trust_proxy
            .then(|| {
                parts
                    .headers
                    .get("x-forwarded-for")
                    .and_then(|v| v.to_str().ok())
                    .and_then(proxy_client_ip)
            })
            .flatten();
        let peer = parts
            .extensions
            .get::<ConnectInfo<SocketAddr>>()
            .map(|ConnectInfo(addr)| addr.ip().to_string());
        let ip = forwarded.or(peer).unwrap_or_else(|| "unknown".into());
        let user_agent = parts
            .headers
            .get(USER_AGENT)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.chars().take(400).collect());
        Ok(Self { ip, user_agent })
    }
}

/// The client address our own proxy appended: the *last* `X-Forwarded-For`
/// entry. Earlier entries come from the client and can be forged.
pub fn proxy_client_ip(header: &str) -> Option<String> {
    header
        .rsplit(',')
        .next()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_owned)
}

pub fn describe_device(ua: &str) -> String {
    let browser = if ua.contains("Edg/") {
        "Edge"
    } else if ua.contains("OPR/") || ua.contains("Opera") {
        "Opera"
    } else if ua.contains("Firefox/") {
        "Firefox"
    } else if ua.contains("Chrome/") || ua.contains("CriOS/") {
        "Chrome"
    } else if ua.contains("Safari/") {
        "Safari"
    } else {
        ""
    };
    let os = if ua.contains("iPhone") {
        "iPhone"
    } else if ua.contains("iPad") {
        "iPad"
    } else if ua.contains("Android") {
        "Android"
    } else if ua.contains("Windows") {
        "Windows"
    } else if ua.contains("Mac OS X") || ua.contains("Macintosh") {
        "macOS"
    } else if ua.contains("Linux") {
        "Linux"
    } else {
        ""
    };
    match (browser, os) {
        ("", "") => "Unknown device".into(),
        (b, "") => b.into(),
        ("", o) => o.into(),
        (b, o) => format!("{b} on {o}"),
    }
}

#[cfg(test)]
mod tests {
    use super::{describe_device, proxy_client_ip};

    #[test]
    fn forwarded_ip_uses_the_proxy_appended_entry() {
        assert_eq!(
            proxy_client_ip("6.6.6.6, 203.0.113.7").as_deref(),
            Some("203.0.113.7"),
            "a client-supplied first entry is ignored"
        );
        assert_eq!(
            proxy_client_ip("203.0.113.7").as_deref(),
            Some("203.0.113.7")
        );
        assert_eq!(proxy_client_ip(" , ").as_deref(), None);
    }

    #[test]
    fn describes_common_browsers() {
        assert_eq!(
            describe_device("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0 Safari/537.36"),
            "Chrome on Windows"
        );
        assert_eq!(
            describe_device("Mozilla/5.0 (iPhone; CPU iPhone OS 17_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/17.0 Mobile/15E148 Safari/604.1"),
            "Safari on iPhone"
        );
        assert_eq!(
            describe_device("Mozilla/5.0 (Windows NT 10.0) AppleWebKit/537.36 Chrome/131.0 Safari/537.36 Edg/131.0"),
            "Edge on Windows"
        );
        assert_eq!(describe_device(""), "Unknown device");
    }
}

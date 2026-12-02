//! Authentication: sign-up, login, sessions and tokens (authService.ts and the
//! session parts of settingsService.ts).
//!
//! * Access: 15-minute HS256 JWT, sent as `Authorization: Bearer`.
//! * Refresh: random token in the httpOnly `zenvora_refresh` cookie (path
//!   `/api/v1/auth`, SameSite=Strict), stored hashed in `user_sessions`,
//!   rotated on every refresh. Replaying an old token revokes the session.
//! * Every authenticated request re-checks the session row, so logout and
//!   revocation take effect immediately.

pub mod dto;
pub mod extract;
pub mod password;
pub mod repo;
mod routes;
pub mod service;
pub mod throttle;
pub mod tokens;

pub use routes::routes;

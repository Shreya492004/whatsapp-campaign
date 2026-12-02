use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use anyhow::{bail, Context};
use axum::http::HeaderValue;

/// Runtime settings, read once from the environment at startup.
#[derive(Clone)]
pub struct Config {
    pub host: IpAddr,
    pub port: u16,
    pub database_url: String,
    pub db_max_connections: u32,
    /// Browser origins allowed to call the API with credentials (cookies).
    pub cors_origins: Vec<HeaderValue>,
    pub log_format: LogFormat,
    pub app_env: AppEnv,
    /// HMAC key for access tokens (HS256). At least 32 bytes outside development.
    pub jwt_secret: String,
    /// Mark the refresh cookie `Secure` (on whenever the site is served over HTTPS).
    pub cookie_secure: bool,
    /// Read the client IP from `X-Forwarded-For` (only behind a trusted reverse proxy).
    pub trust_proxy: bool,
    /// Where the web app is served; used to build links in emails.
    pub app_base_url: String,
    /// `None` = fake mailer (MAIL_MODE=fake, the default).
    pub smtp: Option<SmtpSettings>,
    pub meta: MetaSettings,
    /// AES-256 key for secrets at rest (Meta tokens).
    pub token_encryption_key: [u8; 32],
    /// Background workers started with the API (0 = none).
    pub worker_concurrency: usize,
    pub payments: PaymentSettings,
    pub storage: StorageSettings,
}

#[derive(Debug, Clone)]
pub struct PaymentSettings {
    /// PAYMENTS_MODE=live; the fake provider otherwise.
    pub live: bool,
    /// Signs and verifies provider webhooks.
    pub webhook_secret: String,
    /// Razorpay API keys (PAYMENTS_MODE=live).
    pub razorpay_key_id: String,
    pub razorpay_key_secret: String,
}

#[derive(Debug, Clone)]
pub enum StorageSettings {
    Memory,
    Local(std::path::PathBuf),
    S3(crate::integrations::storage::S3Settings),
}

const DEV_PAYMENT_WEBHOOK_SECRET: &str = "dev-payment-webhook-secret";

#[derive(Clone, Debug)]
pub struct MetaSettings {
    pub live: bool,
    /// Verifies X-Hub-Signature-256 on webhooks.
    pub app_secret: String,
    /// Echoed during Meta's webhook subscription handshake.
    pub verify_token: String,
    pub app_id: String,
    pub graph_version: String,
}

const DEV_META_APP_SECRET: &str = "dev-meta-app-secret";
const DEV_TOKEN_KEY: [u8; 32] = *b"zenvora-dev-only-token-key-32byt";

pub use crate::integrations::mail::SmtpSettings;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LogFormat {
    Pretty,
    Json,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppEnv {
    Development,
    Production,
}

const DEFAULT_DATABASE_URL: &str = "postgres://zenvora:zenvora@127.0.0.1:5434/zenvora";
const DEFAULT_CORS_ORIGINS: &str = "http://localhost:5173,http://127.0.0.1:5173";
/// Development-only signing key. Production refuses to start without JWT_SECRET.
const DEV_JWT_SECRET: &str = "zenvora-development-only-jwt-secret-do-not-use";
const MIN_JWT_SECRET_BYTES: usize = 32;

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        let app_env = match env::var("APP_ENV").as_deref() {
            Ok("production") => AppEnv::Production,
            Ok("development") | Err(_) => AppEnv::Development,
            Ok(other) => bail!("APP_ENV must be `development` or `production`, got {other:?}"),
        };
        let jwt_secret = match (env::var("JWT_SECRET"), app_env) {
            (Ok(s), _) if s.len() >= MIN_JWT_SECRET_BYTES => s,
            (Ok(_), _) => bail!("JWT_SECRET must be at least {MIN_JWT_SECRET_BYTES} bytes"),
            (Err(_), AppEnv::Development) => DEV_JWT_SECRET.to_owned(),
            (Err(_), AppEnv::Production) => bail!("JWT_SECRET is required when APP_ENV=production"),
        };
        let cookie_secure = parse_or("COOKIE_SECURE", app_env == AppEnv::Production)?;
        let trust_proxy = parse_or("TRUST_PROXY", false)?;
        let app_base_url = env::var("APP_BASE_URL")
            .unwrap_or_else(|_| "http://localhost:5173".into())
            .trim_end_matches('/')
            .to_owned();
        let smtp = match env::var("MAIL_MODE").as_deref() {
            Ok("fake") | Err(_) => None,
            Ok("live") => Some(SmtpSettings {
                host: env::var("SMTP_HOST").unwrap_or_else(|_| "127.0.0.1".into()),
                port: parse_or("SMTP_PORT", 1025)?,
                tls: parse_or("SMTP_TLS", app_env == AppEnv::Production)?,
                username: env::var("SMTP_USERNAME").ok(),
                password: env::var("SMTP_PASSWORD").ok(),
                from: env::var("MAIL_FROM")
                    .unwrap_or_else(|_| "Zenvora <no-reply@zenvora.app>".into()),
            }),
            Ok(other) => bail!("MAIL_MODE must be `fake` or `live`, got {other:?}"),
        };
        let production = app_env == AppEnv::Production;
        let meta_live = match env::var("META_MODE").as_deref() {
            Ok("fake") | Err(_) => false,
            Ok("live") => true,
            Ok(other) => bail!("META_MODE must be `fake` or `live`, got {other:?}"),
        };
        let required = |key: &str, dev: &str| -> anyhow::Result<String> {
            match env::var(key) {
                Ok(v) if !v.is_empty() => Ok(v),
                _ if production || meta_live => {
                    bail!("{key} is required in production or with META_MODE=live")
                }
                _ => Ok(dev.to_owned()),
            }
        };
        let meta = MetaSettings {
            live: meta_live,
            app_secret: required("META_APP_SECRET", DEV_META_APP_SECRET)?,
            verify_token: required("META_VERIFY_TOKEN", "dev-verify-token")?,
            app_id: env::var("META_APP_ID").unwrap_or_default(),
            graph_version: env::var("META_GRAPH_VERSION").unwrap_or_else(|_| "v21.0".into()),
        };
        let token_encryption_key = match env::var("TOKEN_ENCRYPTION_KEY") {
            Ok(v) => {
                use base64::Engine;
                let bytes = base64::engine::general_purpose::STANDARD
                    .decode(v.trim())
                    .context("TOKEN_ENCRYPTION_KEY must be base64")?;
                <[u8; 32]>::try_from(bytes.as_slice())
                    .map_err(|_| anyhow::anyhow!("TOKEN_ENCRYPTION_KEY must decode to 32 bytes"))?
            }
            Err(_) if production => {
                bail!("TOKEN_ENCRYPTION_KEY is required when APP_ENV=production")
            }
            Err(_) => DEV_TOKEN_KEY,
        };
        let payments_live = match env::var("PAYMENTS_MODE").as_deref() {
            Ok("fake") | Err(_) => false,
            Ok("live") => true,
            Ok(other) => bail!("PAYMENTS_MODE must be `fake` or `live`, got {other:?}"),
        };
        let payments = PaymentSettings {
            live: payments_live,
            webhook_secret: match env::var("PAYMENT_WEBHOOK_SECRET") {
                Ok(v) if !v.is_empty() => v,
                _ if production || payments_live => {
                    bail!("PAYMENT_WEBHOOK_SECRET is required in production or with PAYMENTS_MODE=live")
                }
                _ => DEV_PAYMENT_WEBHOOK_SECRET.into(),
            },
            razorpay_key_id: env::var("RAZORPAY_KEY_ID").unwrap_or_default(),
            razorpay_key_secret: env::var("RAZORPAY_KEY_SECRET").unwrap_or_default(),
        };
        let storage = match env::var("STORAGE_MODE").as_deref() {
            Ok("memory") => StorageSettings::Memory,
            Ok("local") | Err(_) if !production => StorageSettings::Local(
                env::var("STORAGE_DIR")
                    .unwrap_or_else(|_| "apps/api/.data/uploads".into())
                    .into(),
            ),
            Ok("local") => StorageSettings::Local(
                env::var("STORAGE_DIR")
                    .context("STORAGE_DIR is required")?
                    .into(),
            ),
            Ok("s3") | Err(_) => {
                let need = |k: &str| {
                    env::var(k).with_context(|| format!("{k} is required with STORAGE_MODE=s3"))
                };
                StorageSettings::S3(crate::integrations::storage::S3Settings {
                    bucket: need("S3_BUCKET")?,
                    region: env::var("S3_REGION").unwrap_or_else(|_| "us-east-1".into()),
                    endpoint: need("S3_ENDPOINT")?,
                    access_key: need("S3_ACCESS_KEY")?,
                    secret_key: need("S3_SECRET_KEY")?,
                    path_style: parse_or("S3_PATH_STYLE", true)?,
                })
            }
            Ok(other) => bail!("STORAGE_MODE must be `memory`, `local` or `s3`, got {other:?}"),
        };
        let worker_concurrency = parse_or("WORKER_CONCURRENCY", 2)?;
        let host = match env::var("API_HOST") {
            Ok(v) => v
                .parse()
                .with_context(|| format!("API_HOST {v:?} is not an IP address"))?,
            Err(_) => IpAddr::V4(Ipv4Addr::LOCALHOST),
        };
        let port = parse_or("API_PORT", 8080)?;
        let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into());
        let db_max_connections = parse_or("DB_MAX_CONNECTIONS", 10)?;
        let cors_origins = parse_origins(
            &env::var("CORS_ORIGINS").unwrap_or_else(|_| DEFAULT_CORS_ORIGINS.into()),
        )?;
        let log_format = match env::var("LOG_FORMAT").as_deref() {
            Ok("json") => LogFormat::Json,
            Ok("pretty") | Err(_) => LogFormat::Pretty,
            Ok(other) => bail!("LOG_FORMAT must be `pretty` or `json`, got {other:?}"),
        };
        Ok(Self {
            host,
            port,
            database_url,
            db_max_connections,
            cors_origins,
            log_format,
            app_env,
            jwt_secret,
            cookie_secure,
            trust_proxy,
            app_base_url,
            smtp,
            meta,
            token_encryption_key,
            worker_concurrency,
            payments,
            storage,
        })
    }

    /// Settings for tests: the defaults, with the given database URL.
    pub fn for_tests(database_url: impl Into<String>) -> Self {
        Self {
            host: IpAddr::V4(Ipv4Addr::LOCALHOST),
            port: 0,
            database_url: database_url.into(),
            db_max_connections: 5,
            cors_origins: parse_origins(DEFAULT_CORS_ORIGINS).expect("default origins are valid"),
            log_format: LogFormat::Pretty,
            app_env: AppEnv::Development,
            jwt_secret: DEV_JWT_SECRET.to_owned(),
            cookie_secure: false,
            trust_proxy: false,
            app_base_url: "http://localhost:5173".into(),
            smtp: None,
            meta: MetaSettings {
                live: false,
                app_secret: DEV_META_APP_SECRET.into(),
                verify_token: "dev-verify-token".into(),
                app_id: String::new(),
                graph_version: "v21.0".into(),
            },
            token_encryption_key: DEV_TOKEN_KEY,
            worker_concurrency: 0,
            payments: PaymentSettings {
                live: false,
                webhook_secret: DEV_PAYMENT_WEBHOOK_SECRET.into(),
                razorpay_key_id: String::new(),
                razorpay_key_secret: String::new(),
            },
            storage: StorageSettings::Memory,
        }
    }

    pub fn socket_addr(&self) -> SocketAddr {
        SocketAddr::new(self.host, self.port)
    }

    /// The database URL with its password replaced, safe to log.
    pub fn database_url_redacted(&self) -> String {
        redact_url(&self.database_url)
    }
}

impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("database_url", &self.database_url_redacted())
            .field("db_max_connections", &self.db_max_connections)
            .field("cors_origins", &self.cors_origins)
            .field("log_format", &self.log_format)
            .field("app_env", &self.app_env)
            .field("jwt_secret", &"***")
            .field("cookie_secure", &self.cookie_secure)
            .field("trust_proxy", &self.trust_proxy)
            .field("app_base_url", &self.app_base_url)
            .field(
                "mail",
                &self.smtp.as_ref().map(|s| format!("{}:{}", s.host, s.port)),
            )
            .finish()
    }
}

fn parse_or<T: std::str::FromStr>(key: &str, default: T) -> anyhow::Result<T> {
    match env::var(key) {
        Ok(v) => v
            .trim()
            .parse()
            .map_err(|_| anyhow::anyhow!("{key} has an invalid value {v:?}")),
        Err(_) => Ok(default),
    }
}

fn parse_origins(raw: &str) -> anyhow::Result<Vec<HeaderValue>> {
    let origins: Vec<HeaderValue> = raw
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            if s == "*" {
                bail!(
                    "CORS_ORIGINS cannot be `*`: the API uses cookies, so origins must be explicit"
                );
            }
            HeaderValue::from_str(s).with_context(|| format!("invalid CORS origin {s:?}"))
        })
        .collect::<anyhow::Result<_>>()?;
    if origins.is_empty() {
        bail!("CORS_ORIGINS must list at least one origin");
    }
    Ok(origins)
}

fn redact_url(url: &str) -> String {
    // scheme://user:password@host -> scheme://user:***@host
    let Some((scheme, rest)) = url.split_once("://") else {
        return url.to_owned();
    };
    let Some((creds, host)) = rest.rsplit_once('@') else {
        return url.to_owned();
    };
    match creds.split_once(':') {
        Some((user, _)) => format!("{scheme}://{user}:***@{host}"),
        None => url.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn redacts_password() {
        assert_eq!(
            redact_url("postgres://zenvora:secret@127.0.0.1:5434/zenvora"),
            "postgres://zenvora:***@127.0.0.1:5434/zenvora"
        );
        assert_eq!(
            redact_url("postgres://localhost/db"),
            "postgres://localhost/db"
        );
    }

    #[test]
    fn rejects_wildcard_and_empty_origins() {
        assert!(parse_origins("*").is_err());
        assert!(parse_origins(" , ").is_err());
        assert_eq!(
            parse_origins("http://a.test, http://b.test").unwrap().len(),
            2
        );
    }
}

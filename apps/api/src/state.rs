use std::sync::Arc;

use sqlx::PgPool;

use crate::auth::tokens::TokenKeys;
use crate::config::Config;
use crate::crypto::SecretBox;
use crate::integrations::mail::{FakeMailer, Mailer, SmtpMailer};
use crate::integrations::meta::{FakeMeta, MetaClient};
use crate::integrations::payments::{FakePayments, PaymentProvider};
use crate::integrations::storage::{LocalStorage, MemoryStorage, S3Storage, Storage};

/// Composition root and shared state handed to every inbound adapter.
///
/// This is the dependency-injection boundary: concrete infrastructure
/// implementations are assembled here and exposed through application ports.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub tokens: Arc<TokenKeys>,
    pub secrets: Arc<SecretBox>,
    pub mailer: Arc<dyn Mailer>,
    pub meta: Arc<dyn MetaClient>,
    pub payments: Arc<dyn PaymentProvider>,
    pub storage: Arc<dyn Storage>,
}

/// Handles on the fake integrations, so tests can see what was "sent".
#[derive(Clone, Default)]
pub struct Fakes {
    pub mailer: FakeMailer,
    pub meta: FakeMeta,
    pub storage: MemoryStorage,
}

/// The integrations an `AppState` talks to.
pub struct Integrations {
    pub mailer: Arc<dyn Mailer>,
    pub meta: Arc<dyn MetaClient>,
    pub payments: Arc<dyn PaymentProvider>,
    pub storage: Arc<dyn Storage>,
}

impl AppState {
    /// Production wiring: each integration is live or fake per the config.
    pub fn from_config(db: PgPool, config: Config) -> anyhow::Result<Self> {
        let mailer: Arc<dyn Mailer> = match &config.smtp {
            Some(smtp) => Arc::new(SmtpMailer::new(smtp)?),
            None => Arc::new(FakeMailer::default()),
        };
        let meta: Arc<dyn MetaClient> = if config.meta.live {
            Arc::new(crate::integrations::meta_live::LiveMeta::new(&config.meta)?)
        } else {
            Arc::new(FakeMeta::default())
        };
        let payments: Arc<dyn PaymentProvider> = if config.payments.live {
            Arc::new(crate::integrations::payments_live::LivePayments::new(
                crate::integrations::payments_live::RazorpaySettings {
                    key_id: config.payments.razorpay_key_id.clone(),
                    key_secret: config.payments.razorpay_key_secret.clone(),
                    webhook_secret: config.payments.webhook_secret.clone(),
                },
            )?)
        } else {
            Arc::new(FakePayments::new(&config.payments.webhook_secret))
        };
        let storage: Arc<dyn Storage> = match &config.storage {
            crate::config::StorageSettings::Memory => Arc::new(MemoryStorage::default()),
            crate::config::StorageSettings::Local(dir) => Arc::new(LocalStorage::new(dir.clone())),
            crate::config::StorageSettings::S3(s) => Arc::new(S3Storage::new(s)?),
        };
        Ok(Self::assemble(
            db,
            config,
            Integrations {
                mailer,
                meta,
                payments,
                storage,
            },
        ))
    }

    /// Every integration fake; returns the fakes for inspection.
    pub fn with_fakes(db: PgPool, config: Config) -> (Self, Fakes) {
        let fakes = Fakes::default();
        let payments = Arc::new(FakePayments::new(&config.payments.webhook_secret));
        let state = Self::assemble(
            db,
            config,
            Integrations {
                mailer: Arc::new(fakes.mailer.clone()),
                meta: Arc::new(fakes.meta.clone()),
                payments,
                storage: Arc::new(fakes.storage.clone()),
            },
        );
        (state, fakes)
    }

    /// Same as [`AppState::with_fakes`], dropping the handles.
    pub fn new(db: PgPool, config: Config) -> Self {
        Self::with_fakes(db, config).0
    }

    pub fn assemble(db: PgPool, config: Config, integrations: Integrations) -> Self {
        let tokens = Arc::new(TokenKeys::new(config.jwt_secret.as_bytes()));
        let secrets = Arc::new(SecretBox::new(&config.token_encryption_key));
        Self {
            db,
            config: Arc::new(config),
            tokens,
            secrets,
            mailer: integrations.mailer,
            meta: integrations.meta,
            payments: integrations.payments,
            storage: integrations.storage,
        }
    }
}

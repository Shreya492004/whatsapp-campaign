//! Outgoing email. `MAIL_MODE=fake` keeps messages in memory (tests and
//! offline development); `MAIL_MODE=live` sends over SMTP with lettre
//! (Mailpit on 127.0.0.1:1025 in development).

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use lettre::message::{header::ContentType, Mailbox};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Email {
    pub to: String,
    pub subject: String,
    pub text: String,
}

#[async_trait]
pub trait Mailer: Send + Sync {
    async fn send(&self, email: Email) -> anyhow::Result<()>;
}

/// Records every message; nothing leaves the process.
#[derive(Default, Clone)]
pub struct FakeMailer {
    sent: Arc<Mutex<Vec<Email>>>,
}

impl FakeMailer {
    pub fn sent(&self) -> Vec<Email> {
        self.sent.lock().expect("mailer lock").clone()
    }
}

#[async_trait]
impl Mailer for FakeMailer {
    async fn send(&self, email: Email) -> anyhow::Result<()> {
        tracing::info!(to = %email.to, subject = %email.subject, "fake mailer: message recorded");
        self.sent.lock().expect("mailer lock").push(email);
        Ok(())
    }
}

#[derive(Debug, Clone)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    /// STARTTLS is required when true (production); plain SMTP otherwise (Mailpit).
    pub tls: bool,
    pub username: Option<String>,
    pub password: Option<String>,
    pub from: String,
}

pub struct SmtpMailer {
    transport: AsyncSmtpTransport<Tokio1Executor>,
    from: Mailbox,
}

impl SmtpMailer {
    pub fn new(s: &SmtpSettings) -> anyhow::Result<Self> {
        let mut builder = if s.tls {
            AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&s.host)?.port(s.port)
        } else {
            AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&s.host).port(s.port)
        };
        if let (Some(u), Some(p)) = (&s.username, &s.password) {
            builder = builder.credentials(Credentials::new(u.clone(), p.clone()));
        }
        Ok(Self {
            transport: builder.build(),
            from: s.from.parse()?,
        })
    }
}

#[async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, email: Email) -> anyhow::Result<()> {
        let message = Message::builder()
            .from(self.from.clone())
            .to(email.to.parse()?)
            .subject(email.subject)
            .header(ContentType::TEXT_PLAIN)
            .body(email.text)?;
        self.transport.send(message).await?;
        Ok(())
    }
}

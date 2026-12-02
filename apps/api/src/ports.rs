//! Outbound application ports.
//!
//! Application services depend on these traits. Concrete implementations live
//! in [`crate::integrations`] and are selected by [`crate::state::AppState`].

pub use crate::integrations::mail::{Email, Mailer};
pub use crate::integrations::meta::{
    ConnectedNumber, MetaClient, MetaError, OutboundMessage, SentMessage, TemplateReview,
    TemplateSubmission,
};
pub use crate::integrations::payments::{
    CheckoutRequest, CheckoutSession, PaymentEvent, PaymentProvider,
};
pub use crate::integrations::storage::Storage;

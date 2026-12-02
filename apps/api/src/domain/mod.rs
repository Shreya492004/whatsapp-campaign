//! The domain layer.
//!
//! This layer contains the core identities and policies. It must not depend on
//! Axum, SQLx or any external provider.

pub use crate::entitlements::{Entitlements, PlanDefinition, SubscriptionStatus};
pub use crate::permissions::{Permission, Role};
pub use crate::rules;
pub use crate::tenancy::{Actor, OrgCtx, OrgId};

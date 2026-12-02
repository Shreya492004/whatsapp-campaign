//! Hexagonal adapters.
//!
//! Inbound adapters translate HTTP requests into application use-cases.
//! Outbound adapters implement infrastructure and provider ports.

pub mod inbound {
    pub use crate::app::build_router;
    pub use crate::routes;
}

pub mod outbound {
    pub use crate::integrations;
    pub use crate::state::{AppState, Fakes, Integrations};
}

pub mod persistence {
    pub use crate::auth::repo as auth_repository;
    pub use crate::campaigns::repo as campaigns_repository;
    pub use crate::contacts::repo as contacts_repository;
    pub use crate::inbox::repo as inbox_repository;
    pub use crate::team::repo as team_repository;
    pub use crate::templates::repo as templates_repository;
    pub use crate::whatsapp::repo as whatsapp_repository;
}

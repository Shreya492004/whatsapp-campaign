//! The application (use-case) layer.
//!
//! HTTP-independent orchestration lives here. Feature modules expose application
//! services, while the adapters implement the infrastructure ports they consume.

pub mod auth {
    pub use crate::auth::dto;
    pub use crate::auth::extract;
    pub use crate::auth::password;
    pub use crate::auth::service;
    pub use crate::auth::throttle;
    pub use crate::auth::tokens;
}

pub mod automation {
    pub use crate::automation::service;
}

pub mod billing {
    pub use crate::billing::service;
}

pub mod campaigns {
    pub use crate::campaigns::service;
}

pub mod contacts {
    pub use crate::contacts::service;
}

pub mod inbox {
    pub use crate::inbox::service;
}

pub mod routing {
    pub use crate::routing::service;
}

pub mod sequences {
    pub use crate::sequences::service;
}

pub mod settings {
    pub use crate::settings::*;
}

pub mod team {
    pub use crate::team::dto;
    pub use crate::team::service;
}

pub mod templates {
    pub use crate::templates::service;
}

pub mod whatsapp {
    pub use crate::whatsapp::service;
}

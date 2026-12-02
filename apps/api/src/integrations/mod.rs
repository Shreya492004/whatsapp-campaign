//! Outside services behind traits, each with a fake and a live version chosen
//! by environment variables (`MAIL_MODE`, `META_MODE`, `PAYMENTS_MODE`,
//! `STORAGE_MODE`). Tests always use the fakes.

pub mod mail;
pub mod meta;
pub mod meta_live;
pub mod payments;
pub mod payments_live;
pub mod storage;

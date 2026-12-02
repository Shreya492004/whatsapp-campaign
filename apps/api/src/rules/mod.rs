//! Business rules ported from the web app's pure logic. Each file names its
//! TypeScript source. Behaviour is pinned by golden fixtures in
//! `shared/fixtures/*.json`, which run in both `cargo test` and Vitest, so the
//! two implementations cannot drift.

pub mod audience;
pub mod automation;
pub mod chatbot;
pub mod csv;
pub mod inbox;
pub mod phone;
pub mod segments;
pub mod sequences;
pub mod templates;

#[cfg(test)]
pub(crate) mod golden;

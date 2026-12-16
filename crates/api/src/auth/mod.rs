//! Authentication (D6): one user, Argon2id, server-side sessions, one-time recovery phrase.

pub mod account;
pub mod handlers;
pub mod limit;
pub mod password;
pub mod phrase;
pub mod session;
pub mod token;

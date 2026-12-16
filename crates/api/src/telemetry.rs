//! Structured logging: one JSON object per line on stdout.
//!
//! Rules (CLAUDE.md "Never"): no request or response bodies are logged, no headers are logged,
//! and no password, recovery phrase, session token or cookie value is ever passed to a log macro.
//! Log only identifiers, counts and outcomes.

use tracing::Level;

/// Installs the global JSON subscriber at `level`. A second call in the same process is a no-op
/// that leaves the first subscriber in place.
pub fn init(level: Level) {
    let _already_installed = tracing_subscriber::fmt()
        .json()
        .with_max_level(level)
        .with_current_span(false)
        .with_span_list(false)
        .with_target(true)
        .try_init()
        .is_err();
}

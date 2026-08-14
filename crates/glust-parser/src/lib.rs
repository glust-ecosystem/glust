//! Glust Parser
//!
//! Thin wrapper over the upstream Gleam compiler's parser and (later) type
//! analyser, exposing a stable API for the rest of Glust.

pub use gleam_core::ast::UntypedModule;
pub use gleam_core::parse::Parsed;

use anyhow::{bail, Result};
use camino::Utf8PathBuf;
use gleam_core::parse::parse_module as gleam_parse_module;
use gleam_core::warning::WarningEmitter;

/// Parse a `.gleam` file into the upstream untyped AST.
///
/// Wraps `gleam_core::parse::parse_module`. Upstream parse errors are not
/// `std::error::Error`, so they are surfaced as `anyhow` messages for now
/// (rich diagnostics land in a later milestone).
pub fn parse_file(path: &Utf8PathBuf) -> Result<Parsed> {
    let src = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("failed to read {}: {e}", path))?;
    match gleam_parse_module(path.clone(), &src, &WarningEmitter::null()) {
        Ok(parsed) => Ok(parsed),
        Err(error) => bail!(
            "failed to parse {} at byte {}: {:?}",
            path,
            error.location.start,
            error.error
        ),
    }
}

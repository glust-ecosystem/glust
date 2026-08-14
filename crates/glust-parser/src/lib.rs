//! Glust Parser
//!
//! Thin wrapper over the upstream Gleam compiler's parser and type analyser,
//! exposing a stable API for the rest of Glust.

pub use gleam_core::ast::{TypedModule, UntypedModule};
pub use gleam_core::parse::Parsed;

use anyhow::{bail, Result};
use camino::Utf8PathBuf;
use gleam_core::analyse::ModuleAnalyzerConstructor;
use gleam_core::build::{Origin, Target};
use gleam_core::config::PackageConfig;
use gleam_core::parse::parse_module as gleam_parse_module;
use gleam_core::uid::UniqueIdGenerator;
use gleam_core::warning::{TypeWarningEmitter, WarningEmitter};
use src_span::LineNumbers;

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

/// Parse and type-check a `.gleam` file, returning the typed AST.
///
/// Uses `ModuleAnalyzerConstructor::infer_module` with `Target::Erlang` for
/// inference (gleam-core has no Rust target). `importable_modules` is empty,
/// so this supports modules that only use the prelude; stdlib imports require
/// the stdlib bridge (Milestone 2+).
pub fn parse_and_infer(path: &Utf8PathBuf) -> Result<TypedModule> {
    let src = std::fs::read_to_string(path)
        .map_err(|e| anyhow::anyhow!("failed to read {}: {e}", path))?;
    let mut module = parse_file(path)?.module;
    module.name = path
        .file_stem()
        .map(|stem| stem.to_string())
        .unwrap_or_else(|| "module".to_string())
        .into();

    let ids = UniqueIdGenerator::new();
    let config = PackageConfig {
        name: "glust".into(),
        ..PackageConfig::default()
    };

    // `infer_module` requires the prelude (`gleam` module) to be importable.
    let mut importable_modules = im::HashMap::new();
    let _ = importable_modules.insert(
        gleam_core::type_::PRELUDE_MODULE_NAME.into(),
        gleam_core::type_::build_prelude(&ids),
    );

    let analysed = ModuleAnalyzerConstructor::<()> {
        target: Target::Erlang,
        ids: &ids,
        origin: Origin::Src,
        importable_modules: &importable_modules,
        warnings: &TypeWarningEmitter::null(),
        direct_dependencies: &Default::default(),
        dev_dependencies: &Default::default(),
        target_support: gleam_core::analyse::TargetSupport::Enforced,
        package_config: &config,
    }
    .infer_module(module, LineNumbers::new(&src), path.clone())
    .into_result()
    .map_err(|errors| {
        anyhow::anyhow!(
            "type analysis failed for {}:\n{}",
            path,
            errors
                .into_iter()
                .map(|e| format!("  - {e:?}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    })?;

    Ok(analysed)
}

#[cfg(test)]
mod tests {
    use camino::Utf8PathBuf;

    #[test]
    fn infers_module_without_imports() {
        let path = Utf8PathBuf::from("/tmp/opencode/glust-pkg/src/util.gleam");
        let module = super::parse_and_infer(&path).unwrap();
        assert_eq!(module.definitions.functions.len(), 2);
    }
}

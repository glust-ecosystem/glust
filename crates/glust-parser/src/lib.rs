//! Glust Parser
//!
//! Thin wrapper over the upstream Gleam compiler's parser and type analyser,
//! exposing a stable API for the rest of Glust.

pub use gleam_core::ast::{TypedModule, UntypedModule};
pub use gleam_core::parse::Parsed;

use anyhow::{bail, Result};
use camino::Utf8PathBuf;
use ecow::EcoString;
use gleam_core::analyse::ModuleAnalyzerConstructor;
use gleam_core::build::{Origin, Target};
use gleam_core::config::PackageConfig;
use gleam_core::parse::parse_module as gleam_parse_module;
use gleam_core::type_::{build_prelude, ModuleInterface, PRELUDE_MODULE_NAME};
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

/// The Gleam module name for a file, e.g. `src/my/mod.gleam` → `my/mod`.
///
/// This is the path relative to the package root's `src/` directory, which is
/// also how imports refer to modules (`import my/mod`).
pub fn gleam_module_name(path: &Utf8PathBuf, root: &Utf8PathBuf) -> String {
    let relative = path
        .strip_prefix(root)
        .expect("path is under root")
        .as_str();
    relative
        .strip_prefix("src/")
        .unwrap_or(relative)
        .strip_suffix(".gleam")
        .unwrap_or(relative)
        .to_string()
}

/// The directory holding Glust's hand-written stdlib declarations
/// (`crates/glust-stdlib/src`), resolved relative to this crate at build time.
const GLUST_STDLIB_SRC: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../glust-stdlib/src");

/// Parse and type-check an entire package, resolving imports between modules.
///
/// Modules are inferred in dependency order (Kahn's algorithm); each inferred
/// module's `ModuleInterface` is fed into `importable_modules` so downstream
/// modules can import it. Returns `(module name, typed module)` pairs.
pub fn infer_package(
    sources: &[Utf8PathBuf],
    root: &Utf8PathBuf,
) -> Result<Vec<(String, TypedModule)>> {
    infer_package_with(sources, root, &im::HashMap::new())
}

/// Like [`infer_package`], but with pre-built module interfaces (e.g. the
/// stdlib) made importable alongside the prelude.
pub fn infer_package_with(
    sources: &[Utf8PathBuf],
    root: &Utf8PathBuf,
    extra: &im::HashMap<EcoString, ModuleInterface>,
) -> Result<Vec<(String, TypedModule)>> {
    let ids = UniqueIdGenerator::new();
    let config = PackageConfig {
        name: "glust".into(),
        ..PackageConfig::default()
    };

    // `infer_module` requires the prelude (`gleam` module) to be importable.
    let mut importable_modules: im::HashMap<_, ModuleInterface> = im::HashMap::new();
    let _ = importable_modules.insert(PRELUDE_MODULE_NAME.into(), build_prelude(&ids));
    for (name, interface) in extra {
        let _ = importable_modules.insert(name.clone(), interface.clone());
    }

    // Parse every module, naming it by its package-relative path.
    let mut remaining = Vec::new();
    for path in sources {
        let mut module = parse_file(path)?.module;
        let name = gleam_module_name(path, root);
        module.name = name.clone().into();
        let src = std::fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("failed to read {}: {e}", path))?;
        remaining.push((name, module, src));
    }

    // Repeatedly infer modules whose imports have all been resolved; a module
    // with a missing or cyclic dependency is reported at the end.
    let mut inferred = Vec::new();
    while !remaining.is_empty() {
        let mut progress = false;
        let mut next = Vec::new();

        for (name, module, src) in remaining {
            let imports = module_imports(&module);
            if imports
                .iter()
                .all(|import| importable_modules.contains_key(import.as_str()))
            {
                let typed = infer_module(&ids, &config, &importable_modules, module, &src)?;
                let interface = typed.type_info.clone();
                let _ = importable_modules.insert(name.clone().into(), interface);
                inferred.push((name, typed));
                progress = true;
            } else {
                next.push((name, module, src));
            }
        }

        if !progress {
            let stuck = next
                .iter()
                .map(|(name, _, _)| name.clone())
                .collect::<Vec<_>>()
                .join(", ");
            bail!(
                "cannot resolve imports for module(s): {stuck} \
                 (missing import or cyclic dependency)"
            );
        }
        remaining = next;
    }

    Ok(inferred)
}

/// Infer the `ModuleInterface`s of Glust's stdlib (`gleam/list`, ...).
///
/// The stdlib is declared as real Gleam source under
/// `crates/glust-stdlib/src/gleam/`; the declarations are only type-checked
/// (never code-generated) to obtain accurate interfaces for user-code
/// inference.
pub fn infer_stdlib() -> Result<Vec<(String, TypedModule)>> {
    let root = Utf8PathBuf::from(GLUST_STDLIB_SRC);
    let mut sources = Vec::new();
    for entry in std::fs::read_dir(root.join("gleam"))
        .map_err(|e| anyhow::anyhow!("failed to read stdlib dir: {e}"))?
    {
        let entry = entry?;
        let path = Utf8PathBuf::from_path_buf(entry.path())
            .map_err(|_| anyhow::anyhow!("non-UTF-8 stdlib path"))?;
        if path.extension().is_some_and(|ext| ext == "gleam") {
            sources.push(path);
        }
    }
    sources.sort();

    infer_package(&sources, &root)
}

/// The stdlib interfaces keyed by module name, ready to pass to
/// [`infer_package_with`].
pub fn infer_stdlib_interfaces() -> Result<im::HashMap<EcoString, ModuleInterface>> {
    let mut interfaces = im::HashMap::new();
    for (name, module) in infer_stdlib()? {
        let _ = interfaces.insert(name.clone().into(), module.type_info.clone());
    }
    Ok(interfaces)
}

/// The module paths a module imports (`Definition::Import.module`).
fn module_imports(module: &UntypedModule) -> Vec<String> {
    use gleam_core::ast::Definition;
    module
        .iter_definitions(Target::Erlang)
        .filter_map(|definition| match definition {
            Definition::Import(import) => Some(import.module.to_string()),
            _ => None,
        })
        .collect()
}

/// Run inference for a single module against an importable-module map.
fn infer_module(
    ids: &UniqueIdGenerator,
    config: &PackageConfig,
    importable_modules: &im::HashMap<EcoString, ModuleInterface>,
    module: UntypedModule,
    src: &str,
) -> Result<TypedModule> {
    ModuleAnalyzerConstructor::<()> {
        target: Target::Erlang,
        ids,
        origin: Origin::Src,
        importable_modules,
        warnings: &TypeWarningEmitter::null(),
        direct_dependencies: &Default::default(),
        dev_dependencies: &Default::default(),
        target_support: gleam_core::analyse::TargetSupport::Enforced,
        package_config: config,
    }
    .infer_module(
        module,
        LineNumbers::new(src),
        camino::Utf8PathBuf::from("module.gleam"),
    )
    .into_result()
    .map_err(|errors| {
        anyhow::anyhow!(
            "type analysis failed:\n{}",
            errors
                .into_iter()
                .map(|e| format!("  - {e:?}"))
                .collect::<Vec<_>>()
                .join("\n")
        )
    })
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

    let mut importable_modules = im::HashMap::new();
    let _ = importable_modules.insert(PRELUDE_MODULE_NAME.into(), build_prelude(&ids));

    infer_module(&ids, &config, &importable_modules, module, &src)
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

    #[test]
    fn infers_package_with_imports() {
        let root = Utf8PathBuf::from("/tmp/opencode/glust-pkg");
        let sources = vec![
            Utf8PathBuf::from("/tmp/opencode/glust-pkg/src/util.gleam"),
            Utf8PathBuf::from("/tmp/opencode/glust-pkg/src/main_module.gleam"),
        ];
        let modules = super::infer_package(&sources, &root).unwrap();
        assert_eq!(modules.len(), 2);
        let (name, _) = &modules[0];
        assert_eq!(name, "util");
        let (name, module) = &modules[1];
        assert_eq!(name, "main_module");
        assert_eq!(module.definitions.functions.len(), 1);
    }

    #[test]
    fn probe_cross_module_shapes() {
        let root = Utf8PathBuf::from("/tmp/opencode/glust-xmod");
        let sources = vec![
            Utf8PathBuf::from("/tmp/opencode/glust-xmod/src/point.gleam"),
            Utf8PathBuf::from("/tmp/opencode/glust-xmod/src/runner.gleam"),
        ];
        let modules = super::infer_package(&sources, &root).unwrap();
        let runner = &modules[1].1;
        println!("=== runner {:#?}", runner);
    }

    #[test]
    fn infers_stdlib() {
        let modules = super::infer_stdlib().unwrap();
        assert!(!modules.is_empty());
        for (name, module) in &modules {
            assert!(
                name.starts_with("gleam/"),
                "unexpected stdlib module {name}"
            );
            assert!(
                !module.definitions.functions.is_empty(),
                "stdlib module {name} has no functions"
            );
        }
    }

    #[test]
    fn infers_package_against_stdlib() {
        let root = Utf8PathBuf::from(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../glust-codegen/tests/fixtures_stdlib"
        ));
        let sources = vec![root.join("src/lib.gleam")];
        let extra = super::infer_stdlib_interfaces().unwrap();
        let modules = super::infer_package_with(&sources, &root, &extra).unwrap();
        assert_eq!(modules.len(), 1);
        assert_eq!(modules[0].0, "lib");
        assert!(!modules[0].1.definitions.functions.is_empty());
    }
}

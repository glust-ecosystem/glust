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
        // Render the error as `gleam build` does: the file, line and column,
        // the source line and a hint.
        Err(error) => bail!(
            "{}",
            gleam_core::Error::Parse {
                path: path.clone(),
                src: src.into(),
                error: Box::new(error),
            }
            .pretty_string()
        ),
    }
}

/// The Gleam module name for a file, e.g. `src/my/mod.gleam` → `my/mod`.
///
/// This is the path relative to the package root's `src/` (or, for tests,
/// `test/`) directory, which is also how imports refer to modules
/// (`import my/mod`).
pub fn gleam_module_name(path: &Utf8PathBuf, root: &Utf8PathBuf) -> String {
    let relative = path
        .strip_prefix(root)
        .expect("path is under root")
        .as_str();
    relative
        .strip_prefix("src/")
        .or_else(|| relative.strip_prefix("test/"))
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
    let sources = sources
        .iter()
        .map(|path| (path.clone(), root.clone()))
        .collect::<Vec<_>>();
    infer_packages_with(&sources, extra)
}

/// Like [`infer_package_with`], but each source names the root of the package
/// it belongs to, so a package and its path dependencies are checked together.
/// Each module is named relative to its own package (`<root>/src/x.gleam` →
/// `x`). Two files with the same module name are an error.
pub fn infer_packages_with(
    sources: &[(Utf8PathBuf, Utf8PathBuf)],
    extra: &im::HashMap<EcoString, ModuleInterface>,
) -> Result<Vec<(String, TypedModule)>> {
    infer_packages_with_warnings(sources, extra).map(|(modules, _)| modules)
}

/// Like [`infer_packages_with`], but also returns Gleam's own warnings
/// (unused imports, variables and values, deprecated calls, ...), each
/// rendered the way `gleam build` prints it. Callers decide whether to show
/// them; [`infer_packages_with`] drops them.
pub fn infer_packages_with_warnings(
    sources: &[(Utf8PathBuf, Utf8PathBuf)],
    extra: &im::HashMap<EcoString, ModuleInterface>,
) -> Result<(Vec<(String, TypedModule)>, Vec<String>)> {
    let (emitter, collected) = WarningEmitter::vector();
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
    let mut seen: std::collections::HashMap<String, &Utf8PathBuf> = Default::default();
    for (path, root) in sources {
        let name = gleam_module_name(path, root);
        if let Some(other) = seen.insert(name.clone(), path) {
            bail!("two files define the module `{name}`: {other} and {path}");
        }
        if extra.contains_key(name.as_str()) {
            bail!("{path} defines `{name}`, which is a Glust stdlib module");
        }
        let mut module = parse_file(path)?.module;
        module.name = name.clone().into();
        let src = std::fs::read_to_string(path)
            .map_err(|e| anyhow::anyhow!("failed to read {}: {e}", path))?;
        remaining.push((name, module, src, path.clone()));
    }

    // Repeatedly infer modules whose imports have all been resolved; a module
    // with a missing or cyclic dependency is reported at the end.
    let mut inferred = Vec::new();
    while !remaining.is_empty() {
        let mut progress = false;
        let mut next = Vec::new();

        for (name, module, src, path) in remaining {
            let imports = module_imports(&module);
            if imports
                .iter()
                .all(|import| importable_modules.contains_key(import.as_str()))
            {
                let warnings = TypeWarningEmitter::new(path.clone(), src.as_str().into(), emitter.clone());
                let typed =
                    infer_module(&ids, &config, &importable_modules, module, &src, &path, &warnings)?;
                let interface = typed.type_info.clone();
                let _ = importable_modules.insert(name.clone().into(), interface);
                inferred.push((name, typed));
                progress = true;
            } else {
                next.push((name, module, src, path));
            }
        }

        if !progress {
            // Name each stuck module with the imports it is waiting for, so a
            // missing dependency is easy to tell apart from a cycle.
            let stuck = next
                .iter()
                .map(|(name, module, _, _)| {
                    let waiting = module_imports(module)
                        .into_iter()
                        .filter(|import| !importable_modules.contains_key(import.as_str()))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("{name} (waits for {waiting})")
                })
                .collect::<Vec<_>>()
                .join("; ");
            bail!(
                "cannot resolve imports: {stuck}. A module that is not in this \
                 package or a path dependency is missing; one inside them is part of a cycle"
            );
        }
        remaining = next;
    }

    let warnings = collected
        .take()
        .iter()
        .map(|warning| warning.to_pretty_string())
        .collect();
    Ok((inferred, warnings))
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
    path: &Utf8PathBuf,
    warnings: &TypeWarningEmitter,
) -> Result<TypedModule> {
    let outcome = ModuleAnalyzerConstructor::<()> {
        target: Target::Erlang,
        ids,
        origin: Origin::Src,
        importable_modules,
        warnings,
        direct_dependencies: &Default::default(),
        dev_dependencies: &Default::default(),
        target_support: gleam_core::analyse::TargetSupport::Enforced,
        package_config: config,
    }
    .infer_module(module, LineNumbers::new(src), path.clone());
    let (names, errors) = match outcome {
        gleam_core::build::Outcome::Ok(module) => return Ok(module),
        gleam_core::build::Outcome::PartialFailure(module, errors) => (module.names, errors),
        gleam_core::build::Outcome::TotalFailure(errors) => (Default::default(), errors),
    };
    // Render the errors as `gleam build` does (file, line, column, source
    // and hint), not as Rust debug output with byte offsets.
    let mut failed_modules = std::collections::HashMap::new();
    let _ = failed_modules.insert(
        EcoString::from(path.as_str()),
        gleam_core::error::FailedModule {
            path: path.clone(),
            src: src.into(),
            errors,
            names: Box::new(names),
        },
    );
    let error = gleam_core::Error::Type {
        skipped_modules: Vec::new(),
        failed_modules,
    };
    bail!("type analysis failed:\n{}", error.pretty_string())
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

    infer_module(&ids, &config, &importable_modules, module, &src, path, &TypeWarningEmitter::null())
}

/// FFI Detection and Resolution
pub mod ffi {

    use gleam_core::ast::{TypedFunction, TypedModule};
    use serde::{Deserialize, Serialize};
    use std::collections::HashMap;

    /// Represents an external function binding found in the AST.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct ExternalBinding {
        pub module: String,
        pub function: String,
        pub gleam_name: String,
        pub gleam_signature: String,
        pub erlang_module: String,
        pub erlang_function: String,
        pub category: BindingCategory,
        pub port_annotation: Option<PortAnnotation>,
    }

    /// Category of an external binding.
    #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "snake_case")]
    pub enum BindingCategory {
        /// Part of gleam_stdlib (pre-built in glust-stdlib)
        GleamStdlib,
        /// Has @glust.port annotation
        GlustPort,
        /// Community-verified mapping in glust-ports
        HexMapping,
        /// Unknown Erlang module, needs LLM assistance
        ErlangUnknown,
    }

    /// @glust.port annotation parameters.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct PortAnnotation {
        pub crate_name: String,
        pub crate_version: Option<String>,
        pub module: Option<String>,
        pub function: Option<String>,
        pub requires: Vec<String>,
        pub unsafe_code: bool,
        pub validator: Option<String>,
    }

    /// FFI Resolution Plan for a package.
    #[derive(Debug, Serialize, Deserialize)]
    pub struct ResolutionPlan {
        pub package: String,
        pub total_bindings: usize,
        pub categorized: CategoryCounts,
        pub bindings: Vec<ExternalBinding>,
    }

    #[derive(Debug, Default, Serialize, Deserialize)]
    pub struct CategoryCounts {
        pub gleam_stdlib: usize,
        pub glust_port: usize,
        pub hex_mapping: usize,
        pub erlang_unknown: usize,
    }

    /// Detect all @external bindings in a typed module.
    pub fn detect_external_bindings(module: &TypedModule) -> Vec<ExternalBinding> {
        let mut bindings = Vec::new();

        for func in &module.definitions.functions {
            if let Some(erlang_ext) = &func.external_erlang {
                let (erlang_module, erlang_function, _) = erlang_ext;
                let category = categorize_binding(erlang_module, func);
                let port_annotation = extract_port_annotation(func);

                bindings.push(ExternalBinding {
                    module: module.name.to_string(),
                    function: func
                        .name
                        .as_ref()
                        .map(|(_, n)| n.to_string())
                        .unwrap_or_default(),
                    gleam_name: func
                        .name
                        .as_ref()
                        .map(|(_, n)| n.to_string())
                        .unwrap_or_default(),
                    gleam_signature: format_function_signature(func),
                    erlang_module: erlang_module.to_string(),
                    erlang_function: erlang_function.to_string(),
                    category,
                    port_annotation,
                });
            }
        }

        bindings
    }

    fn categorize_binding(erlang_module: &str, func: &TypedFunction) -> BindingCategory {
        // Check for @glust.port annotation first
        if has_port_annotation(func) {
            return BindingCategory::GlustPort;
        }

        // Check if it's a known gleam_stdlib function
        if is_gleam_stdlib_function(erlang_module) {
            return BindingCategory::GleamStdlib;
        }

        // Check if it's in the community registry (simplified check)
        if is_hex_mapping(erlang_module) {
            return BindingCategory::HexMapping;
        }

        BindingCategory::ErlangUnknown
    }

    fn is_gleam_stdlib_function(erlang_module: &str) -> bool {
        matches!(
            erlang_module,
            "list"
                | "option"
                | "result"
                | "string"
                | "int"
                | "float"
                | "bool"
                | "io"
                | "bit_array"
                | "order"
                | "map"
                | "set"
                | "dict"
                | "queue"
        )
    }

    fn is_hex_mapping(erlang_module: &str) -> bool {
        // Placeholder: in reality, check against glust-ports registry
        matches!(
            erlang_module,
            "crypto" | "httpc" | "ssl" | "xmerl" | "ejson" | "jsx"
        )
    }

    fn has_port_annotation(func: &TypedFunction) -> bool {
        // In the AST, external_javascript is used for @glust.port
        // This is a simplified check - in reality, we'd parse the attribute
        func.external_javascript.is_some()
    }

    fn extract_port_annotation(_func: &TypedFunction) -> Option<PortAnnotation> {
        // Placeholder: parse @glust.port from attributes
        None
    }

    fn format_function_signature(func: &TypedFunction) -> String {
        let args = func
            .arguments
            .iter()
            .map(|a| {
                let label = a.names.get_label().map_or("_", |v| v);
                format!("{}: {:?}", label, a.type_)
            })
            .collect::<Vec<_>>()
            .join(", ");
        format!("fn({}) -> {:?}", args, func.return_type)
    }

    /// Generate a full FFI resolution plan for a package.
    pub fn generate_resolution_plan(
        modules: &[(String, TypedModule)],
        package_name: &str,
    ) -> ResolutionPlan {
        let mut all_bindings = Vec::new();
        for (_, module) in modules {
            all_bindings.extend(detect_external_bindings(module));
        }

        let mut counts = CategoryCounts::default();
        for binding in &all_bindings {
            match binding.category {
                BindingCategory::GleamStdlib => counts.gleam_stdlib += 1,
                BindingCategory::GlustPort => counts.glust_port += 1,
                BindingCategory::HexMapping => counts.hex_mapping += 1,
                BindingCategory::ErlangUnknown => counts.erlang_unknown += 1,
            }
        }

        ResolutionPlan {
            package: package_name.to_string(),
            total_bindings: all_bindings.len(),
            categorized: counts,
            bindings: all_bindings,
        }
    }

    /// The Rust crates a package's `@external` bindings pull in.
    ///
    /// Glust's convention is that an `@external(erlang, MODULE, FN)` binding's
    /// `MODULE` names the Rust path to call. Paths that are `std::...` or
    /// `ports_...` (hand-written port modules shipped with the package) are not
    /// crates.io dependencies; any other top-level path segment is a crate that
    /// must be added to the generated `Cargo.toml`.
    pub fn collect_rust_deps(modules: &[(String, TypedModule)]) -> Vec<String> {
        let mut deps = Vec::new();
        for (_, module) in modules {
            for binding in detect_external_bindings(module) {
                let top = binding
                    .erlang_module
                    .split("::")
                    .next()
                    .unwrap_or(&binding.erlang_module)
                    .to_string();
                if top == "std" || top.starts_with("ports_") {
                    continue;
                }
                if !deps.contains(&top) {
                    deps.push(top);
                }
            }
        }
        deps.sort();
        deps
    }

    /// Represents a function signature for FFI purposes.
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct FunctionSignature {
        pub name: String,
        pub args: Vec<(String, String)>, // (name, type)
        pub return_type: String,
    }

    /// FFI configuration from glust.toml
    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct FfiConfig {
        pub mappings: HashMap<String, MappingConfig>,
        pub llm: Option<LlmConfig>,
        pub fallback_crate: Option<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct MappingConfig {
        pub crate_name: String,
        pub version: Option<String>,
        pub module: Option<String>,
    }

    #[derive(Debug, Clone, Serialize, Deserialize)]
    pub struct LlmConfig {
        pub provider: String,
        pub model: String,
        pub max_retries: u32,
        pub timeout_seconds: u64,
    }
}

#[cfg(test)]
mod tests {
    use camino::Utf8PathBuf;

    /// Parse and type errors read as `gleam build` prints them: file, line,
    /// column and source, not Rust debug output with byte offsets (0039).
    #[test]
    fn errors_read_like_gleam() {
        let root = Utf8PathBuf::from_path_buf(
            std::env::temp_dir().join(format!("glust-errors-{}", std::process::id())),
        )
        .unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        let typed = root.join("src/typed.gleam");
        std::fs::write(&typed, "pub fn main() {\n  ids.x\n}\n").unwrap();
        let parse = root.join("src/broken.gleam");
        std::fs::write(&parse, "pub fn main( {\n  1\n}\n").unwrap();
        let type_error = super::infer_package(&[typed.clone()], &root).unwrap_err().to_string();
        let parse_error = super::parse_file(&parse).unwrap_err().to_string();
        std::fs::remove_dir_all(&root).unwrap();
        assert!(type_error.contains("error: Unknown module"), "{type_error}");
        assert!(type_error.contains("typed.gleam:2:3"), "{type_error}");
        assert!(!type_error.contains("SrcSpan"), "{type_error}");
        assert!(parse_error.contains("error: Syntax error"), "{parse_error}");
        assert!(parse_error.contains("broken.gleam:1:14"), "{parse_error}");
    }

    /// Gleam's own warnings come back from inference, with the real file
    /// path; they used to be dropped (local patch 0038).
    #[test]
    fn returns_gleam_warnings() {
        let root = Utf8PathBuf::from_path_buf(
            std::env::temp_dir().join(format!("glust-warnings-{}", std::process::id())),
        )
        .unwrap();
        std::fs::create_dir_all(root.join("src")).unwrap();
        let path = root.join("src/noisy.gleam");
        std::fs::write(
            &path,
            "import gleam/list\n\npub fn main() {\n  let unused = 1\n  Nil\n}\n",
        )
        .unwrap();
        let extra = super::infer_stdlib_interfaces().unwrap();
        let (modules, warnings) =
            super::infer_packages_with_warnings(&[(path.clone(), root.clone())], &extra).unwrap();
        std::fs::remove_dir_all(&root).unwrap();
        assert_eq!(modules.len(), 1);
        assert_eq!(warnings.len(), 2, "{warnings:?}");
        assert!(warnings[0].contains("Unused imported module"), "{}", warnings[0]);
        assert!(warnings[0].contains("noisy.gleam:1:1"), "{}", warnings[0]);
        assert!(warnings[1].contains("Unused variable"), "{}", warnings[1]);
        // The plain function still drops them.
        assert!(super::infer_packages_with(&[], &extra).unwrap().is_empty());
    }

    /// The fixtures used to live in `/tmp/opencode/` on the author's
    /// machine, so these tests failed everywhere else (local patch 0109).
    fn fixture(path: &str) -> Utf8PathBuf {
        Utf8PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/")).join(path)
    }

    #[test]
    fn infers_module_without_imports() {
        let path = fixture("pkg/src/util.gleam");
        let module = super::parse_and_infer(&path).unwrap();
        assert_eq!(module.definitions.functions.len(), 2);
    }

    #[test]
    fn infers_package_with_imports() {
        let root = fixture("pkg");
        let sources = vec![
            fixture("pkg/src/util.gleam"),
            fixture("pkg/src/main_module.gleam"),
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
    fn infers_a_record_type_used_across_modules() {
        let root = fixture("xmod");
        let sources = vec![
            fixture("xmod/src/point.gleam"),
            fixture("xmod/src/runner.gleam"),
        ];
        let modules = super::infer_package(&sources, &root).unwrap();
        assert_eq!(modules.len(), 2);
        assert_eq!(modules[0].0, "point");
        assert_eq!(modules[1].0, "runner");
        assert_eq!(modules[1].1.definitions.functions.len(), 2);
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

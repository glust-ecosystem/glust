//! Glust — compile Gleam to native Rust binaries.

use std::fs;
use std::path::{Path, PathBuf};

use crate::config::GlustConfig;
use anyhow::{bail, Context, Result};
use camino::Utf8PathBuf;
use clap::{Parser, Subcommand};
use glust_parser::TypedModule;
use tracing::info;

#[derive(Parser)]
#[command(name = "glust")]
#[command(about = "Gleam transpiler to native targets")]
#[command(version = env!("GLUST_VERSION"))]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Parse a Gleam file and print the generated Rust to stdout
    Parse {
        /// Path to the .gleam file
        path: PathBuf,
    },
    /// Compile the Gleam package to Rust and check it; with --release,
    /// build a native binary
    Build {
        /// Path to the project directory (default: current directory)
        #[arg(long)]
        path: Option<PathBuf>,
        /// Build a release binary (without it, `cargo check` only)
        #[arg(long)]
        release: bool,
    },
    /// Build the package with its tests and run every public, zero-argument
    /// `*_test` function under `test/`; exits non-zero if any test fails
    Test {
        /// Path to the project directory (default: current directory)
        #[arg(long)]
        path: Option<PathBuf>,
    },
    /// FFI helpers
    Ffi {
        #[command(subcommand)]
        command: FfiCommands,
    },
}

#[derive(Subcommand)]
enum FfiCommands {
    /// Resolve unresolved `@external(erlang, ...)` bindings by generating Rust
    /// port modules with the LLM configured under `[ffi.llm]` (BYOK)
    Resolve {
        /// Path to the project directory (default: current directory)
        #[arg(long)]
        path: Option<PathBuf>,
        /// Show what would be generated without writing any files
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() -> std::process::ExitCode {
    match run() {
        Ok(()) => std::process::ExitCode::SUCCESS,
        Err(err) => {
            // A parse or type error is the user's mistake, not a crash in
            // Glust: print the message and its causes, never a Rust
            // backtrace (returning the error from `main` prints one when
            // RUST_BACKTRACE is set).
            eprintln!("Error: {err}");
            let causes: Vec<String> = err.chain().skip(1).map(|c| c.to_string()).collect();
            if !causes.is_empty() {
                eprintln!("\nCaused by:");
                for (i, cause) in causes.iter().enumerate() {
                    eprintln!("    {i}: {cause}");
                }
            }
            std::process::ExitCode::FAILURE
        }
    }
}

fn run() -> Result<()> {
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::INFO)
        .with_target(false)
        .init();

    let cli = Cli::parse();

    match cli.command {
        Commands::Parse { path } => {
            let non_utf8 = path.clone();
            let path = Utf8PathBuf::from_path_buf(path)
                .map_err(|_| anyhow::anyhow!("path is not valid UTF-8: {non_utf8:?}"))?;
            let parsed = glust_parser::parse_file(&path)?;
            let rust = glust_codegen::generate_module(&parsed.module)?;
            print!("{rust}");
            Ok(())
        }
        Commands::Build { path, release } => {
            let root = path.unwrap_or_else(|| PathBuf::from("."));
            build_package(&root, Mode::Build { release })
        }
        Commands::Test { path } => {
            let root = path.unwrap_or_else(|| PathBuf::from("."));
            build_package(&root, Mode::Test)
        }
        Commands::Ffi { command } => match command {
            FfiCommands::Resolve { path, dry_run } => {
                let root = path.unwrap_or_else(|| PathBuf::from("."));
                ffi_resolve(&root, dry_run)
            }
        },
    }
}

/// What `build_package` does once the Cargo project is generated.
#[derive(Clone, Copy)]
enum Mode {
    /// Check (debug) or build (release) the package.
    Build { release: bool },
    /// Generate a test-runner entrypoint, build it and run it; the process
    /// exits with the runner's status.
    Test,
}

/// Transpile every `.gleam` file under `root` into a Cargo project and build it.
fn build_package(root: &Path, mode: Mode) -> Result<()> {
    let release = matches!(mode, Mode::Build { release: true });
    let root = Utf8PathBuf::from_path_buf(root.to_path_buf())
        .map_err(|_| anyhow::anyhow!("project path is not valid UTF-8"))?;
    if !root.is_dir() {
        bail!("project path is not a directory: {root}");
    }

    let sources = package_files(&root)?;
    if sources.is_empty() {
        bail!("no `.gleam` files found under {root}");
    }
    let packages = path_dependencies(&root)?;
    let all_sources = package_sources(&root, &sources, &packages)?;
    info!(
        "found {} module(s), {} in {} path dependencies",
        all_sources.len(),
        all_sources.len() - sources.len(),
        packages.len()
    );

    let build_dir = build_dir_for(&root, std::env::var("GLUST_BUILD_DIR").ok());
    if build_dir.exists() {
        retry_io(CLEAN_ATTEMPTS, || fs::remove_dir_all(&build_dir))
            .with_context(|| format!("clean previous build output at {build_dir}"))?;
    }
    let src_dir = build_dir.join("src");
    fs::create_dir_all(&src_dir).context("create build src directory")?;

    // Cargo.toml
    // `--path .` has no file name; use the folder's real name.
    let name = root
        .canonicalize_utf8()
        .ok()
        .and_then(|path| path.file_name().map(|n| n.to_string()))
        .unwrap_or_else(|| "glust_package".to_string())
        .replace(['-', ' '], "_");

    // One Rust module per Gleam module, plus a `lib.rs` declaring them all.
    // Stdlib modules are copied in as hand-written Rust implementations.
    // `crate::GLUST_VERSION` says which Glust made the program, so a port
    // can report it (Nabokov's `version` does).
    let mut lib = format!(
        "/// The Glust that generated this crate.\npub const GLUST_VERSION: &str = {:?};\n",
        env!("GLUST_VERSION")
    );
    let config = merged_config(&root, &packages)?;
    // `[ffi.mappings.<ext>] module = "ports_x"` routes wrappers that call
    // `ext::*` to the local port module instead (`crate::ports_x::*`).
    let external_routing: std::collections::HashMap<String, String> = config
        .ffi
        .as_ref()
        .map(|ffi| {
            ffi.mappings
                .iter()
                .filter_map(|(ext, mapping)| {
                    mapping.module.clone().map(|module| (ext.clone(), module))
                })
                .collect()
        })
        .unwrap_or_default();
    let (transpiled, typed) = transpile_package(&all_sources, &external_routing)?;
    for (module, rust) in &transpiled {
        // Gleam has already warned about each unused variable; its own
        // Erlang output turns the Erlang warning off (`nowarn_unused_vars`).
        // rustc's would repeat it, pointing into the generated file.
        lib.push_str(&format!("#[allow(unused_variables)]\npub mod {module};\n"));
        fs::write(src_dir.join(format!("{module}.rs")), rust)
            .with_context(|| format!("write module {module}"))?;
    }
    for (name, code) in glust_stdlib_sources()? {
        if src_dir.join(format!("{name}.rs")).exists() {
            continue;
        }
        lib.push_str(&format!("pub mod {name};\n"));
        fs::write(src_dir.join(format!("{name}.rs")), code)
            .with_context(|| format!("write stdlib module {name}"))?;
    }

    // FFI: `@external` functions can point at hand-written Rust port modules
    // (`ports_*`) and at crates.io dependencies. Ports live in the project's
    // `ports/` directory and are copied in as sibling modules; external crates
    // become Cargo dependencies. Every `[ffi.mappings]` entry is linked under
    // its `crate_name` (the table key may be an Erlang module alias), and
    // `@external` bindings that name a crate directly are added too (version
    // from the mapping).
    let mut deps: Vec<(String, String)> = Vec::new();
    // The hand-written stdlib bridge depends on `base64` and `hex`; those are
    // always required.
    for (name, version) in [("base64", "\"0.22\""), ("hex", "\"0.4\"")] {
        deps.push((name.to_string(), version.to_string()));
    }
    if let Some(typed) = &typed {
        for dep in glust_parser::ffi::collect_rust_deps(typed) {
            if !deps.iter().any(|(name, _)| name == &dep) {
                deps.push((dep.clone(), "\"*\"".to_string()));
            }
        }
    }
    if let Some(ffi) = &config.ffi {
        for mapping in ffi.mappings.values() {
            if mapping.crate_name.is_empty() {
                continue;
            }
            if deps.iter().any(|(name, _)| name == &mapping.crate_name) {
                continue;
            }
            let version = mapping
                .version
                .clone()
                .unwrap_or_else(|| mapping.crate_name.clone());
            let spec = match &mapping.features {
                Some(features) if !features.is_empty() => {
                    let list = features
                        .iter()
                        .map(|f| format!("\"{f}\""))
                        .collect::<Vec<_>>()
                        .join(", ");
                    format!("{{ version = \"{version}\", features = [{list}] }}")
                }
                _ => format!("\"{version}\""),
            };
            deps.push((mapping.crate_name.clone(), spec));
        }
    }
    deps.sort();
    let dependencies = if deps.is_empty() {
        String::new()
    } else {
        let lines = deps
            .iter()
            .map(|(name, spec)| format!("{name} = {spec}"))
            .collect::<Vec<_>>()
            .join("\n");
        format!("\n[dependencies]\n{lines}\n")
    };
    // An empty `[workspace]` table opts the generated package out of any parent
    // workspace (e.g. when the project lives inside the glust repo itself), so
    // `cargo` doesn't complain that the package isn't a workspace member.
    // Gleam's Int never overflows; ours is an i64. Release builds keep the
    // overflow check that debug builds have, so a too-large number stops the
    // program instead of wrapping around to a wrong value.
    let manifest = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[lib]\npath = \"src/lib.rs\"\n\n[profile.release]\noverflow-checks = true\n\n[workspace]\n{dependencies}"
    );
    fs::write(build_dir.join("Cargo.toml"), manifest).context("write Cargo.toml")?;

    // Port modules (`ports_*.rs`) are hand-written Rust shipped with the
    // package; they live in the project's `ports/` directory and are copied in
    // as sibling modules so `@external` wrappers can call them.
    // Each path dependency ships its own ports; two packages may not ship the
    // same port file.
    let mut port_owner: std::collections::HashMap<String, Utf8PathBuf> = Default::default();
    for package in std::iter::once(&root).chain(packages.iter()) {
        let ports_dir = package.join("ports");
        if ports_dir.is_dir() {
            for entry in std::fs::read_dir(&ports_dir).context("read ports directory")? {
                let entry = entry?;
                let path = Utf8PathBuf::from_path_buf(entry.path())
                    .map_err(|_| anyhow::anyhow!("non-UTF-8 port path"))?;
                let Some(file_name) = path.file_name() else {
                    continue;
                };
                let file_name = file_name.to_string();
                if !file_name.starts_with("ports_") || !file_name.ends_with(".rs") {
                    continue;
                }
                if let Some(other) = port_owner.insert(file_name.clone(), package.clone()) {
                    bail!(
                        "both {other} and {package} ship the port `ports/{file_name}`; rename one"
                    );
                }
                let module = file_name.trim_end_matches(".rs").to_string();
                lib.push_str(&format!("pub mod {module};\n"));
                fs::copy(&path, src_dir.join(&file_name))
                    .with_context(|| format!("copy port {path}"))?;
            }
        }
    }
    fs::write(src_dir.join("lib.rs"), lib).context("write lib.rs")?;

    if let Mode::Test = mode {
        let Some(typed) = &typed else {
            bail!("`glust test` needs type analysis, which failed for this package");
        };
        let tests = collect_tests(typed, &sources, &root);
        if tests.is_empty() {
            bail!("no tests found: add `pub fn name_test()` functions to `.gleam` files under {root}/test");
        }
        info!("found {} test(s)", tests.len());
        fs::write(src_dir.join("main.rs"), test_runner(&name, &tests))
            .context("write test runner")?;
        let status = std::process::Command::new("cargo")
            .args(["run", "--quiet"])
            .current_dir(build_dir.as_std_path())
            .status()
            .context("failed to run cargo")?;
        std::process::exit(status.code().unwrap_or(101));
    }

    // If the package defines a `main` function, emit a thin binary crate root
    // so the result is a runnable executable (`cargo run`).
    // Like `gleam run`, the module named after the package also counts
    // (`src/nabokov.gleam` in package `nabokov`).
    let main_module = transpiled
        .iter()
        .find(|(module, _)| matches!(module.as_str(), "crate_main" | "crate_lib"))
        .or_else(|| {
            transpiled.iter().find(|(module, code)| {
                module.as_str() == name.as_str() && code.contains("pub fn main()")
            })
        })
        .map(|(module, _)| module.clone());
    if let Some(main_module) = main_module {
        // Gleam loops by recursion, and the generated Rust has no tail-call
        // elimination, so `main` runs on a thread with a large stack (address
        // space is reserved, not committed, until used). Gleam ignores what
        // `main` returns, so the value is dropped with `let _` (a `Result`
        // would otherwise give rustc's unused-result warning).
        // A Gleam crash (`panic`, `todo`, a failed `assert`) is reported as
        // `gleam run` reports it, and exits with status 1 as it does.
        let entry = format!(
            "fn main() {{\n    {name}::gleam_inspect::report_crashes();\n    let child = std::thread::Builder::new()\n        .stack_size(1 << 30)\n        .spawn(|| {{ let _ = {name}::{main_module}::main(); }})\n        .expect(\"spawn main thread\");\n    if child.join().is_err() {{\n        std::process::exit(if {name}::gleam_inspect::crashed() {{ 1 }} else {{ 101 }});\n    }}\n}}\n"
        );
        fs::write(src_dir.join("main.rs"), entry).context("write binary entrypoint")?;
    }

    // Build. Without --release this only type-checks the generated Rust
    // (`cargo check`, fast) and makes no binary; the log says so, because
    // "debug" used to read as if a debug binary had been built.
    let profile = if release { "release" } else { "check" };
    info!(
        "running `cargo {}` in {}",
        if release { "build --release" } else { "check" },
        build_dir.as_str()
    );
    let status = std::process::Command::new("cargo")
        .arg(if release { "build" } else { "check" })
        .arg(if release { "--release" } else { "--quiet" })
        .current_dir(build_dir.as_std_path())
        .status()
        .context("failed to run cargo")?;

    if !status.success() {
        bail!("cargo {profile} failed");
    }
    if release {
        info!("build succeeded (release); project generated at {}", build_dir.as_str());
    } else {
        info!(
            "check succeeded; no binary was built (use --release, or run `cargo build` in {})",
            build_dir.as_str()
        );
    }
    Ok(())
}

/// Transpiled package: `(rust module name, source)` pairs plus the typed
/// modules (present on the typed path) used to collect `@external` FFI
/// dependencies.
type Transpiled = (Vec<(String, String)>, Option<Vec<(String, TypedModule)>>);

/// Resolve unresolved `@external(erlang, ...)` bindings with the configured
/// LLM: generate one Rust port module per external module, verify it compiles
/// against the exact signatures codegen will call, and record the routing in
/// `glust.toml`. Never touches `.gleam` sources.
///
/// LLM settings come from the global `glust/llm.json` (XDG config dir) and
/// the project's `[ffi.llm]`; per-field, the project wins. At least one of
/// the two must be present.
fn ffi_resolve(root: &Path, dry_run: bool) -> Result<()> {
    use glust_llm::config as llm_config;
    use glust_llm::{BindingRequest, GenAiResponder, Responder, Skill};
    use std::collections::HashMap;

    let root = Utf8PathBuf::from_path_buf(root.to_path_buf())
        .map_err(|_| anyhow::anyhow!("project path is not valid UTF-8"))?;
    if !root.is_dir() {
        bail!("project path is not a directory: {root}");
    }

    let config = GlustConfig::load(&root)?;
    let llm_config = config.ffi.as_ref().and_then(|ffi| ffi.llm.clone());
    let global = glust_llm::config::load_global().context("load global LLM config")?;
    if llm_config.is_none() && global.is_none() {
        bail!(
            "no LLM configuration found; either add `[ffi.llm]` to {}/glust.toml:\n\
             \x20 [ffi.llm]\n\
             \x20 provider = \"minimax\"\n\
             \x20 model = \"MiniMax-M3\"\n\
             or create a global config (e.g. {}):\n\
             \x20 {{ \"model\": \"minimax/MiniMax-M3\" }}\n\
             then export the API key (MINIMAX_API_KEY)",
            root.as_str(),
            glust_llm::config::find_global_config()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| "$XDG_CONFIG_HOME/glust/llm.json".to_string()),
        );
    }
    if let Some(g) = &global {
        info!(
            "using global LLM config from {}",
            g.dir.join("llm.json").display()
        );
    }

    let sources = package_files(&root)?;
    if sources.is_empty() {
        bail!("no `.gleam` files found under {root}");
    }
    let extra = glust_parser::infer_stdlib_interfaces()?;
    let packages = path_dependencies(&root)?;
    let all_sources = package_sources(&root, &sources, &packages)?;
    let modules = glust_parser::infer_packages_with(&all_sources, &extra)
        .context("type analysis failed; `glust ffi resolve` requires the typed pipeline")?;

    // Bindings already covered by `[ffi.mappings]` — routed to a port module
    // or bound directly to a crate — are left alone.
    let mapped: std::collections::HashSet<String> = config
        .ffi
        .as_ref()
        .map(|ffi| ffi.mappings.keys().cloned().collect())
        .unwrap_or_default();

    // Group unresolved bindings by external module across all Gleam modules.
    let mut groups: HashMap<String, Vec<glust_codegen::FfiSignature>> = HashMap::new();
    for (_, module) in &modules {
        for sig in glust_codegen::external_ffi_signatures(module)? {
            let target = &sig.external_module;
            let is_std = target == "std" || target.starts_with("std::");
            let is_local_port = target.starts_with("ports_");
            if is_std || is_local_port || mapped.contains(target) {
                continue;
            }
            groups.entry(target.clone()).or_default().push(sig);
        }
    }
    if groups.is_empty() {
        info!("all `@external` bindings are already resolved; nothing to do");
        return Ok(());
    }

    // Skills: global `instructions` first, then project inline fragments and
    // files relative to the project root.
    let selection = llm_config::Selection {
        provider: llm_config.as_ref().map(|l| l.provider.clone()),
        model: llm_config.as_ref().map(|l| l.model.clone()),
        base_url: llm_config.as_ref().and_then(|l| l.base_url.clone()),
        api_key_env: llm_config.as_ref().and_then(|l| l.api_key_env.clone()),
        timeout_seconds: llm_config.as_ref().and_then(|l| l.timeout_seconds),
    };
    let (options, mut skills) = llm_config::resolve_options(global.as_ref(), &selection)?;
    if let Some(llm) = &llm_config {
        skills.extend(llm.skills.iter().flatten().map(|(name, content)| Skill {
            name: name.clone(),
            content: content.clone(),
        }));
        for file in llm.skill_files.iter().flatten() {
            let path = root.join(file);
            let content =
                fs::read_to_string(&path).with_context(|| format!("read skill file {path}"))?;
            skills.push(Skill {
                name: file.clone(),
                content,
            });
        }
    }

    let responder = GenAiResponder::new(&options)?;
    let max_repair = llm_config
        .as_ref()
        .and_then(|l| l.max_retries)
        .unwrap_or(glust_llm::DEFAULT_MAX_REPAIR_ATTEMPTS);

    for (external_module, signatures) in &groups {
        let request = BindingRequest {
            external_module: external_module.clone(),
            signatures: signatures.clone(),
        };
        info!(
            "resolving `{external_module}` ({} function(s))...",
            signatures.len()
        );
        let resolution =
            glust_llm::resolve_group(&responder as &dyn Responder, &request, &skills, max_repair)
                .with_context(|| format!("resolve external module `{external_module}`"))?;
        let crates = resolution
            .spec
            .crates
            .iter()
            .map(|d| d.name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        info!(
            "resolved `{}` -> port module `{}` (crates: {})",
            external_module, resolution.port_module, crates
        );
        if dry_run {
            println!("{}", resolution.code);
            continue;
        }
        let port_path = glust_llm::write_port_file(root.as_std_path(), &resolution)?;
        glust_llm::update_glust_toml(root.as_std_path(), &resolution)?;
        info!("wrote {}", port_path.display());
    }

    if dry_run {
        info!("dry run complete; no files were written");
    } else {
        info!("done; run `glust build` to compile the package");
    }
    Ok(())
}

/// Transpile a package to Rust, returning `(rust module name, source)` pairs.
///
/// Milestone 2 uses the type-checked pipeline (`infer_package` + typed
/// codegen), resolving imports across modules and against Glust's hand-written
/// stdlib. When type analysis fails, the build fails with Gleam's error, as
/// `gleam build` does. The untyped Milestone 1 pipeline is still there, one
/// module at a time, but only when `GLUST_UNTYPED_FALLBACK=1` asks for it:
/// it does not type-check, so it built programs Gleam rejects (an unknown
/// label, for one) and hid the real error in a log line.
fn transpile_package(
    sources: &[(Utf8PathBuf, Utf8PathBuf)],
    external_routing: &std::collections::HashMap<String, String>,
) -> Result<Transpiled> {
    // Type-check the stdlib once; its interfaces make `gleam/list` etc.
    // importable by user code.
    let extra = glust_parser::infer_stdlib_interfaces()?;

    match glust_parser::infer_packages_with_warnings(sources, &extra) {
        Ok((modules, warnings)) => {
            // Show Gleam's own warnings, as `gleam build` does. Without this
            // an unused import was never reported, and an unused variable
            // only showed up later as a rustc warning on generated code.
            for warning in &warnings {
                eprint!("{warning}");
            }
            let extra: std::collections::HashMap<_, _> = extra
                .into_iter()
                .map(|(name, interface)| (name.to_string(), interface))
                .collect();
            let rust = glust_codegen::generate_typed_package_with_routing(
                &modules,
                &extra,
                external_routing,
            )
            .map_err(|err| at_source_line(err, sources))?;
            Ok((rust, Some(modules)))
        }
        Err(infer_error) if std::env::var("GLUST_UNTYPED_FALLBACK").as_deref() != Ok("1") => {
            Err(infer_error)
        }
        Err(infer_error) => {
            let rust = sources
                .iter()
                .map(|(path, root)| {
                    let parsed = glust_parser::parse_file(path)
                        .with_context(|| format!("parse {}", path.as_str()))?;
                    let rust = glust_codegen::generate_module(&parsed.module)
                        .with_context(|| format!("codegen {}", path.as_str()))?;
                    let module = rust_module_name(&module_name(path, root));
                    Ok((module, rust))
                })
                .collect::<Result<_>>();
            // When the fallback fails too, the type error is the one to show:
            // the fallback's message (often a missing annotation) is about
            // something else, so it comes last, as a note.
            // A syntax error stops both in the same way: show it once.
            match rust {
                Ok(rust) => {
                    info!(
                        "type analysis unavailable ({}); used untyped Milestone 1 codegen",
                        infer_error.to_string()
                    );
                    Ok((rust, None))
                }
                Err(fallback_error)
                    if format!("{fallback_error:#}").contains(&infer_error.to_string()) =>
                {
                    Err(infer_error)
                }
                Err(fallback_error) => Err(anyhow::anyhow!(
                    "{infer_error:#}\n\n\
                     (the untyped fallback could not build it either: {fallback_error:#})"
                )),
            }
        }
    }
}

/// The hand-written stdlib Rust sources as `(module name, code)` pairs
/// (`gleam/list` → `("gleam_list", ...)`).
fn glust_stdlib_sources() -> Result<Vec<(String, String)>> {
    let dir = Utf8PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../crates/glust-stdlib/src"
    ));
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).context("read stdlib Rust directory")? {
        let entry = entry?;
        let path = Utf8PathBuf::from_path_buf(entry.path())
            .map_err(|_| anyhow::anyhow!("non-UTF-8 stdlib path"))?;
        let Some(name) = path.file_name() else {
            continue;
        };
        let name = name.to_string();
        if !name.starts_with("gleam_") || !name.ends_with(".rs") {
            continue;
        }
        let code =
            fs::read_to_string(&path).with_context(|| format!("read stdlib Rust file {path}"))?;
        out.push((name.trim_end_matches(".rs").to_string(), code));
    }
    out.sort();
    Ok(out)
}

/// `(rust module, gleam module, function, generic return)` for every public,
/// zero-argument function whose name ends in `_test`, in modules under
/// `root/test/`. A test whose return type is a bare type variable (e.g. it
/// only panics) is called with that type fixed to `()`.
fn collect_tests(
    typed: &[(String, TypedModule)],
    sources: &[Utf8PathBuf],
    root: &Utf8PathBuf,
) -> Vec<(String, String, String, bool)> {
    let test_dir = root.join("test");
    let test_modules: Vec<String> = sources
        .iter()
        .filter(|path| path.starts_with(&test_dir))
        .map(|path| glust_parser::gleam_module_name(path, root))
        .collect();
    let mut tests = Vec::new();
    for (module, typed_module) in typed {
        if !test_modules.contains(module) {
            continue;
        }
        for function in &typed_module.definitions.functions {
            let Some((_, name)) = &function.name else {
                continue;
            };
            let public = matches!(function.publicity, gleam_core::ast::Publicity::Public);
            if public && function.arguments.is_empty() && name.ends_with("_test") {
                tests.push((
                    rust_module_name(module),
                    module.clone(),
                    name.to_string(),
                    is_type_variable(&function.return_type),
                ));
            }
        }
    }
    tests.sort();
    tests
}

/// Whether a type is an unresolved type variable (`fn() -> a`).
fn is_type_variable(type_: &gleam_core::type_::Type) -> bool {
    use gleam_core::type_::{Type, TypeVar};
    match type_ {
        Type::Var { type_ } => match &*type_.borrow() {
            TypeVar::Link { type_ } => is_type_variable(type_),
            TypeVar::Generic { .. } | TypeVar::Unbound { .. } => true,
        },
        _ => false,
    }
}

/// A `main.rs` that runs each test, catching panics (failed `let assert`,
/// `panic`, `todo`), prints one line per test and a summary, and exits 1 when
/// any test failed.
fn test_runner(crate_name: &str, tests: &[(String, String, String, bool)]) -> String {
    let mut table = String::new();
    for (rust_module, gleam_module, function, generic) in tests {
        let binding = if *generic { "let _: ()" } else { "let _" };
        table.push_str(&format!(
            "        (\"{gleam_module}.{function}\", || {{ {binding} = {crate_name}::{rust_module}::{function}(); }}),\n"
        ));
    }
    format!(
        r#"fn main() {{
    // Same large stack as `glust build`: Gleam loops by recursion.
    let runner = std::thread::Builder::new()
        .stack_size(1 << 30)
        .spawn(run)
        .expect("spawn test thread");
    std::process::exit(runner.join().unwrap_or(101));
}}

fn run() -> i32 {{
    let tests: Vec<(&str, fn())> = vec![
{table}    ];
    // Report failures ourselves, one line each.
    std::panic::set_hook(Box::new(|_| {{}}));
    let mut failed = 0;
    for (name, test) in &tests {{
        let _ = {crate_name}::gleam_inspect::take_crash();
        match std::panic::catch_unwind(*test) {{
            Ok(()) => println!("ok   {{name}}"),
            Err(payload) => {{
                failed += 1;
                let message = payload
                    .downcast_ref::<String>()
                    .cloned()
                    .or_else(|| payload.downcast_ref::<&str>().map(|s| s.to_string()))
                    .unwrap_or_default();
                println!("FAIL {{name}}: {{message}}");
                // A Gleam crash (panic, todo, assert, let assert) also
                // says where, and what a `let assert` did not match.
                if let Some(crash) = {crate_name}::gleam_inspect::take_crash() {{
                    println!("  at {{}}:{{}}", crash.file, crash.line);
                    if let Some(value) = crash.value {{
                        println!("  unmatched value: {{value}}");
                    }}
                }}
            }}
        }}
    }}
    println!("{{}} passed, {{}} failed", tests.len() - failed, failed);
    if failed > 0 {{ 1 }} else {{ 0 }}
}}
"#
    )
}

/// Recursively collect `.gleam` files under `root`, skipping hidden/build dirs.
/// The package roots of every path dependency, direct or not, in the order
/// found. Read from `[dependencies]` in each `gleam.toml`, and from
/// `[dev-dependencies]` in the root package's only, as Gleam does: the root
/// package's `test/` and `dev/` modules are always compiled, so its dev
/// dependencies are too. Entries without a `path` (Hex packages) are not
/// supported by Glust and are skipped with a message.
fn path_dependencies(root: &Utf8PathBuf) -> Result<Vec<Utf8PathBuf>> {
    let root_real = root.canonicalize_utf8().context("resolve project path")?;
    let mut found: Vec<Utf8PathBuf> = Vec::new();
    let mut seen = vec![root_real.clone()];
    let mut stack = vec![root_real.clone()];
    while let Some(package) = stack.pop() {
        let manifest = package.join("gleam.toml");
        if !manifest.exists() {
            continue;
        }
        let text = fs::read_to_string(&manifest).with_context(|| format!("read {manifest}"))?;
        let value: toml::Value =
            toml::from_str(&text).with_context(|| format!("parse {manifest}"))?;
        let tables: &[&str] = if package == root_real {
            &["dependencies", "dev-dependencies"]
        } else {
            &["dependencies"]
        };
        let deps = tables
            .iter()
            .filter_map(|table| value.get(*table).and_then(|d| d.as_table()))
            .flatten();
        for (name, spec) in deps {
            let Some(path) = spec.get("path").and_then(|p| p.as_str()) else {
                info!("{manifest}: skipping `{name}`; Glust supports only path dependencies");
                continue;
            };
            let dep = package.join(path);
            let dep = dep.canonicalize_utf8().with_context(|| {
                format!("{manifest}: dependency `{name}` points to {dep}, which does not exist")
            })?;
            if !dep.join("src").is_dir() {
                bail!("{manifest}: dependency `{name}` at {dep} has no src/ directory");
            }
            if !seen.contains(&dep) {
                seen.push(dep.clone());
                found.push(dep.clone());
                stack.push(dep);
            }
        }
    }
    Ok(found)
}

/// Every source to compile, paired with the root of its package: the root
/// package's files, then each path dependency's `src/` (never its tests).
fn package_sources(
    root: &Utf8PathBuf,
    sources: &[Utf8PathBuf],
    packages: &[Utf8PathBuf],
) -> Result<Vec<(Utf8PathBuf, Utf8PathBuf)>> {
    let mut all: Vec<_> = sources
        .iter()
        .map(|path| (path.clone(), root.clone()))
        .collect();
    for package in packages {
        for path in find_gleam_files(&package.join("src"))? {
            all.push((path, package.clone()));
        }
    }
    Ok(all)
}

/// The root package's `glust.toml`, plus each path dependency's
/// `[ffi.mappings]` entries that the root does not set itself.
fn merged_config(root: &Utf8PathBuf, packages: &[Utf8PathBuf]) -> Result<GlustConfig> {
    let mut config = GlustConfig::load(root)?;
    for package in packages {
        let Some(dep_ffi) = GlustConfig::load(package)?.ffi else {
            continue;
        };
        let ffi = config.ffi.get_or_insert_with(Default::default);
        for (key, mapping) in dep_ffi.mappings {
            ffi.mappings.entry(key).or_insert(mapping);
        }
    }
    Ok(config)
}

/// The root package's own `.gleam` files. As with `gleam`, a package that
/// has a `src/` directory owns only `src/`, `test/` and `dev/`, so a nested
/// example project or a build directory beside them is not compiled with
/// it. A folder without `src/` is taken whole, as before.
fn package_files(root: &Utf8PathBuf) -> Result<Vec<Utf8PathBuf>> {
    if !root.join("src").is_dir() {
        return find_gleam_files(root);
    }
    let mut sources = Vec::new();
    for dir in ["src", "test", "dev"] {
        let dir = root.join(dir);
        if dir.is_dir() {
            sources.extend(find_gleam_files(&dir)?);
        }
    }
    sources.sort();
    Ok(sources)
}

fn find_gleam_files(root: &Utf8PathBuf) -> Result<Vec<Utf8PathBuf>> {
    let mut sources = Vec::new();
    let mut stack = vec![root.clone()];

    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).context("read directory")? {
            let entry = entry?;
            let path = Utf8PathBuf::from_path_buf(entry.path())
                .map_err(|_| anyhow::anyhow!("non-UTF-8 path: {}", entry.path().display()))?;
            let name = entry.file_name();
            let name_str = name.to_string_lossy();

            if path.is_dir() {
                // Skip hidden directories (e.g. `.development`, `.git`, `.glust`).
                if !name_str.starts_with('.') {
                    stack.push(path);
                }
            } else if path.extension().is_some_and(|ext| ext == "gleam") {
                sources.push(path);
            }
        }
    }

    sources.sort();
    Ok(sources)
}

/// Convert a Gleam module path (`src/my/mod.gleam`) into a Rust module name.
///
/// Gleam imports use the path relative to `src/` (`my/mod`); dropping the
/// `src` prefix keeps `mod` names aligned with `import my/mod` resolution.
/// Point a code generation error at its Gleam source: the generator names
/// the definition and its byte offset (`SourceItem`); this finds the file and
/// turns the offset into `path:line:column`, as Gleam's own errors show.
fn at_source_line(err: anyhow::Error, sources: &[(Utf8PathBuf, Utf8PathBuf)]) -> anyhow::Error {
    let Some(item) = err.downcast_ref::<glust_codegen::SourceItem>().cloned() else {
        return err;
    };
    let file = sources
        .iter()
        .find(|(path, root)| gleam_module_path(path, root) == item.module)
        .map(|(path, _)| path);
    let Some(path) = file else { return err };
    let Ok(code) = std::fs::read_to_string(path) else { return err };
    // The exact expression when the generator knows it, else the definition.
    let offset = err
        .downcast_ref::<glust_codegen::SourceSpan>()
        .map_or(item.offset, |span| span.offset);
    let (line, column) = line_and_column(&code, offset as usize);
    // One line, as Gleam writes it: place, definition, then the reason. The
    // span adds no words of its own, so empty parts are left out.
    let message = err
        .chain()
        .map(|part| part.to_string())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(": ");
    anyhow::anyhow!("{path}:{line}:{column}: {message}")
}

/// The 1-based line and column of a byte offset into `code`.
fn line_and_column(code: &str, offset: usize) -> (usize, usize) {
    let before = &code[..offset.min(code.len())];
    let line = before.matches('\n').count() + 1;
    let column = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, column)
}

/// The Gleam module path (`shapes/box`) of a source file.
fn gleam_module_path(path: &Utf8PathBuf, root: &Utf8PathBuf) -> String {
    let relative = path.strip_prefix(root).map(|p| p.as_str()).unwrap_or(path.as_str());
    let relative = relative
        .strip_prefix("src/")
        .or_else(|| relative.strip_prefix("test/"))
        .unwrap_or(relative);
    relative.strip_suffix(".gleam").unwrap_or(relative).to_string()
}

fn module_name(path: &Utf8PathBuf, root: &Utf8PathBuf) -> String {
    let relative = path
        .strip_prefix(root)
        .expect("path is under root")
        .as_str();
    // A project's source lives under `src/`; the module name is relative to it.
    let relative = relative
        .strip_prefix("src/")
        .or_else(|| relative.strip_prefix("test/"))
        .unwrap_or(relative)
        .strip_suffix(".gleam")
        .unwrap_or(relative);
    relative.replace('/', "_")
}

/// The Rust module name for a Gleam module path: the codegen's own rule
/// (`lib`, `main` and Rust keywords are renamed), so the two never differ.
fn rust_module_name(module: &str) -> String {
    glust_codegen::rust_module_name(module)
}

/// Configuration module for glust.toml
mod config {
    use super::*;
    use serde::{Deserialize, Serialize};
    use std::collections::HashMap;

    /// Root configuration for glust.toml
    #[derive(Debug, Clone, Deserialize, Serialize, Default)]
    pub struct GlustConfig {
        pub package: Option<PackageConfig>,
        pub ffi: Option<FfiConfig>,
        pub target: Option<TargetConfig>,
    }

    #[derive(Debug, Clone, Deserialize, Serialize, Default)]
    pub struct PackageConfig {
        pub name: String,
        pub version: String,
        pub description: Option<String>,
        pub authors: Option<Vec<String>>,
        pub license: Option<String>,
        pub repository: Option<String>,
    }

    #[derive(Debug, Clone, Deserialize, Serialize, Default)]
    pub struct TargetConfig {
        pub default: Option<String>,
        pub supported: Option<Vec<String>>,
    }

    /// FFI configuration section
    #[derive(Debug, Clone, Deserialize, Serialize, Default)]
    pub struct FfiConfig {
        /// Erlang module to Rust crate mappings
        #[serde(default)]
        pub mappings: HashMap<String, MappingConfig>,

        /// LLM configuration for auto-mapping
        pub llm: Option<LlmConfig>,

        /// Fallback crate for unmapped bindings
        pub fallback_crate: Option<String>,
    }

    #[derive(Debug, Clone, Deserialize, Serialize)]
    pub struct MappingConfig {
        pub crate_name: String,
        pub version: Option<String>,
        pub module: Option<String>,
        pub features: Option<Vec<String>>,
    }

    #[derive(Debug, Clone, Deserialize, Serialize)]
    pub struct LlmConfig {
        pub provider: String, // "minimax", "openai", "anthropic", ...
        pub model: String,
        pub base_url: Option<String>,
        pub api_key_env: Option<String>,
        pub max_retries: Option<u32>,
        pub timeout_seconds: Option<u64>,
        /// Markdown/text files (relative to the project root) appended to the
        /// system prompt as project skills.
        pub skill_files: Option<Vec<String>>,
        /// Inline prompt fragments: name -> content.
        pub skills: Option<HashMap<String, String>>,
    }

    impl GlustConfig {
        /// Load configuration from glust.toml in the given directory
        pub fn load(project_dir: &Utf8PathBuf) -> Result<Self> {
            let config_path = project_dir.join("glust.toml");
            if !config_path.exists() {
                return Ok(Self::default());
            }

            let content = std::fs::read_to_string(&config_path)
                .with_context(|| format!("failed to read {}", config_path))?;

            toml::from_str(&content).with_context(|| format!("failed to parse {}", config_path))
        }
    }
}

/// How many times to try deleting the old build output.
const CLEAN_ATTEMPTS: u32 = 3;

/// Run a file-system step again when it fails, up to `attempts` times.
/// Network and FUSE file systems sometimes fail a large delete with a
/// passing I/O error (EIO) that does not happen on the next try.
fn retry_io<T>(attempts: u32, mut step: impl FnMut() -> std::io::Result<T>) -> std::io::Result<T> {
    let mut tried = 1;
    loop {
        match step() {
            Ok(value) => return Ok(value),
            Err(err) if tried >= attempts => return Err(err),
            Err(_) => {
                tried += 1;
                std::thread::sleep(std::time::Duration::from_millis(200));
            }
        }
    }
}

#[cfg(test)]
mod retry_tests {
    use super::retry_io;
    use std::io::{Error, ErrorKind};

    #[test]
    fn retry_io_succeeds_after_passing_errors() {
        let mut calls = 0;
        let result = retry_io(3, || {
            calls += 1;
            if calls < 3 { Err(Error::new(ErrorKind::Other, "EIO")) } else { Ok(calls) }
        });
        assert_eq!(result.unwrap(), 3);
    }

    #[test]
    fn retry_io_gives_up_after_the_last_attempt() {
        let mut calls = 0;
        let result: std::io::Result<()> = retry_io(3, || {
            calls += 1;
            Err(Error::new(ErrorKind::Other, "EIO"))
        });
        assert!(result.is_err());
        assert_eq!(calls, 3);
    }
}

/// Where the generated Cargo project goes: `$GLUST_BUILD_DIR` when it is
/// set and not empty, else `<package>/.glust`. Keeping build output off the
/// source tree helps when the tree sits on a slow or network file system,
/// the same way `CARGO_TARGET_DIR` does for Cargo.
fn build_dir_for(root: &camino::Utf8Path, from_env: Option<String>) -> Utf8PathBuf {
    match from_env {
        Some(dir) if !dir.trim().is_empty() => Utf8PathBuf::from(dir),
        _ => root.join(".glust"),
    }
}

#[cfg(test)]
mod build_dir_tests {
    use super::build_dir_for;
    use camino::Utf8Path;

    #[test]
    fn build_dir_defaults_to_dot_glust() {
        assert_eq!(build_dir_for(Utf8Path::new("/p/app"), None), "/p/app/.glust");
        assert_eq!(build_dir_for(Utf8Path::new("/p/app"), Some(" ".into())), "/p/app/.glust");
    }

    #[test]
    fn build_dir_follows_the_environment() {
        assert_eq!(build_dir_for(Utf8Path::new("/p/app"), Some("/tmp/b".into())), "/tmp/b");
    }
}

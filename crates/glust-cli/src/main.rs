//! Glust — compile Gleam to native Rust binaries.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use camino::Utf8PathBuf;
use clap::{Parser, Subcommand};
use tracing::info;

#[derive(Parser)]
#[command(name = "glust")]
#[command(about = "Gleam transpiler to native targets")]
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
    /// Build the Gleam package to native code
    Build {
        /// Path to the project directory (default: current directory)
        #[arg(long)]
        path: Option<PathBuf>,
        /// Build in release mode
        #[arg(long)]
        release: bool,
    },
}

fn main() -> Result<()> {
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
            build_package(&root, release)
        }
    }
}

/// Transpile every `.gleam` file under `root` into a Cargo project and build it.
fn build_package(root: &Path, release: bool) -> Result<()> {
    let root = Utf8PathBuf::from_path_buf(root.to_path_buf())
        .map_err(|_| anyhow::anyhow!("project path is not valid UTF-8"))?;
    if !root.is_dir() {
        bail!("project path is not a directory: {root}");
    }

    let sources = find_gleam_files(&root)?;
    if sources.is_empty() {
        bail!("no `.gleam` files found under {root}");
    }
    info!("found {} module(s)", sources.len());

    let build_dir = root.join(".glust");
    if build_dir.exists() {
        fs::remove_dir_all(&build_dir)
            .with_context(|| format!("clean previous build output at {build_dir}"))?;
    }
    let src_dir = build_dir.join("src");
    fs::create_dir_all(&src_dir).context("create build src directory")?;

    // Cargo.toml
    let name = root
        .file_name()
        .map(|n| n.to_string())
        .unwrap_or_else(|| "glust_package".to_string())
        .replace(['-', ' '], "_");
    let manifest = format!(
        "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[lib]\npath = \"src/lib.rs\"\n"
    );
    fs::write(build_dir.join("Cargo.toml"), manifest).context("write Cargo.toml")?;

    // One Rust module per Gleam module, plus a `lib.rs` declaring them all.
    let mut lib = String::new();
    let transpiled = transpile_package(&sources, &root)?;
    for (module, rust) in &transpiled {
        lib.push_str(&format!("mod {module};\n"));
        fs::write(src_dir.join(format!("{module}.rs")), rust)
            .with_context(|| format!("write module {module}"))?;
    }
    fs::write(src_dir.join("lib.rs"), lib).context("write lib.rs")?;

    // Build.
    let profile = if release { "release" } else { "debug" };
    info!("running `cargo {profile}` in {}", build_dir.as_str());
    let status = std::process::Command::new("cargo")
        .arg(if release { "build" } else { "check" })
        .arg(if release { "--release" } else { "--quiet" })
        .current_dir(build_dir.as_std_path())
        .status()
        .context("failed to run cargo")?;

    if !status.success() {
        bail!("cargo {profile} failed");
    }
    info!(
        "build succeeded ({profile}); project generated at {}",
        build_dir.as_str()
    );
    Ok(())
}

/// Transpile a package to Rust, returning `(rust module name, source)` pairs.
///
/// Milestone 2 prefers the type-checked pipeline (`infer_package` + typed
/// codegen), which resolves imports across modules. When type analysis fails —
/// e.g. stdlib imports, which have no Rust bridge yet — fall back to the
/// untyped Milestone 1 pipeline, one module at a time.
fn transpile_package(sources: &[Utf8PathBuf], root: &Utf8PathBuf) -> Result<Vec<(String, String)>> {
    match glust_parser::infer_package(sources, root) {
        Ok(modules) => glust_codegen::generate_typed_package(&modules),
        Err(infer_error) => {
            info!(
                "type analysis unavailable ({}); using untyped Milestone 1 codegen",
                infer_error.to_string().lines().next().unwrap_or_default()
            );
            sources
                .iter()
                .map(|path| {
                    let parsed = glust_parser::parse_file(path)
                        .with_context(|| format!("parse {}", path.as_str()))?;
                    let rust = glust_codegen::generate_module(&parsed.module)
                        .with_context(|| format!("codegen {}", path.as_str()))?;
                    let module = module_name(path, root);
                    Ok((module, rust))
                })
                .collect()
        }
    }
}

/// Recursively collect `.gleam` files under `root`, skipping hidden/build dirs.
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
fn module_name(path: &Utf8PathBuf, root: &Utf8PathBuf) -> String {
    let relative = path
        .strip_prefix(root)
        .expect("path is under root")
        .as_str();
    // A project's source lives under `src/`; the module name is relative to it.
    let relative = relative
        .strip_prefix("src/")
        .unwrap_or(relative)
        .strip_suffix(".gleam")
        .unwrap_or(relative);
    relative.replace('/', "_")
}

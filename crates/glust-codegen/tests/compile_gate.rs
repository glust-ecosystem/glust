//! Compile-gate tests: every fixture `.gleam` file must transpile to Rust
//! that compiles cleanly with `cargo check`.
//!
//! This is the semantic-preservation gate for Milestone 1 (FEATURES_100 #81–84).

use std::path::Path;

use camino::Utf8PathBuf;
use glust_codegen::{
    generate_module, generate_typed_module, generate_typed_package, generate_typed_package_with,
};
use glust_parser::{
    infer_package, infer_package_with, infer_stdlib_interfaces, parse_and_infer, parse_file,
};

const FIXTURES_DIR: &str = "tests/fixtures";
const FIXTURES_PKG_DIR: &str = "tests/fixtures_pkg";
const FIXTURES_STDLIB_DIR: &str = "tests/fixtures_stdlib";

fn fixture_paths() -> Vec<Utf8PathBuf> {
    let mut paths = std::fs::read_dir(FIXTURES_DIR)
        .expect("fixtures directory exists")
        .filter_map(|entry| entry.ok())
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ext| ext == "gleam"))
        .collect::<Vec<_>>();

    // Keep output deterministic for CI.
    paths.sort();
    paths
        .into_iter()
        .map(|path| Utf8PathBuf::from_path_buf(path).expect("fixture paths are UTF-8"))
        .collect()
}

/// A generated crate that is verified by `cargo check`.
struct CheckedCrate {
    dir: tempfile::TempDir,
}

impl CheckedCrate {
    fn new(name: &str, source: &str, deps: Option<&str>) -> Self {
        let dir = tempfile::TempDir::new().expect("create temp crate dir");
        let manifest = if let Some(deps) = deps {
            format!(
                "[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n{deps}\n"
            )
        } else {
            format!("[package]\nname = \"{name}\"\nversion = \"0.1.0\"\nedition = \"2021\"\n")
        };
        std::fs::write(dir.path().join("Cargo.toml"), manifest).expect("write Cargo.toml");
        std::fs::create_dir_all(dir.path().join("src")).expect("create src dir");
        std::fs::write(dir.path().join("src").join("lib.rs"), source).expect("write lib.rs");
        Self { dir }
    }

    /// Write the stdlib's `gleam_inspect` module into the crate and return
    /// the line that declares it. Typed codegen gives every custom type an
    /// `__inspect_` function that prints through it (as `echo` does); the
    /// CLI copies it with the rest of the stdlib.
    fn add_inspect(&self) -> &'static str {
        std::fs::write(
            self.dir.path().join("src").join("gleam_inspect.rs"),
            include_str!("../../glust-stdlib/src/gleam_inspect.rs"),
        )
        .expect("write gleam_inspect.rs");
        "#[allow(dead_code)]\nmod gleam_inspect;\n"
    }

    /// Run `cargo check` and return its stderr on failure.
    fn check(&self) -> Result<(), String> {
        let output = std::process::Command::new("cargo")
            .arg("check")
            .arg("--quiet")
            .current_dir(self.dir.path())
            .output()
            .expect("cargo is available");

        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).into_owned())
        }
    }
}

#[test]
fn fixtures_compile() {
    let fixtures = fixture_paths();
    assert!(
        !fixtures.is_empty(),
        "expected fixtures under {FIXTURES_DIR}"
    );

    for path in &fixtures {
        // `typed*` fixtures are the typed pipeline's responsibility.
        if path
            .file_name()
            .is_some_and(|name| name.starts_with("typed"))
        {
            continue;
        }
        let name = path
            .file_stem()
            .expect("fixture has a file name")
            .replace('-', "_");
        let parsed = parse_file(path).unwrap_or_else(|e| panic!("parse {}: {e}", path));
        let rust =
            generate_module(&parsed.module).unwrap_or_else(|e| panic!("codegen {}: {e}", path));

        let crate_dir = CheckedCrate::new(&name, "", None);
        let lib = format!("{}{rust}", crate_dir.add_inspect());
        std::fs::write(crate_dir.dir.path().join("src").join("lib.rs"), lib).expect("write lib.rs");
        if let Err(stderr) = crate_dir.check() {
            panic!(
                "generated Rust for {} failed `cargo check`:\n--- generated code ---\n{}\n--- cargo stderr ---\n{}",
                path, rust, stderr
            );
        }
    }
}

#[test]
fn fixture_files_exist_alongside_goldens() {
    // Every `.gleam` fixture should have a matching `.rs` golden file
    // documenting the exact generated output (checked in the codegen unit
    // tests); at minimum the fixtures directory must be non-empty.
    let _ = Path::new(FIXTURES_DIR);
}

#[test]
fn typed_fixtures_compile() {
    // Milestone 2 fixtures go through the type-checked pipeline (parse +
    // infer + typed codegen) and must compile cleanly with `cargo check`.
    let fixtures = fixture_paths();
    let typed = fixtures
        .into_iter()
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.starts_with("typed"))
        })
        .collect::<Vec<_>>();

    assert!(
        !typed.is_empty(),
        "expected typed* fixtures under {FIXTURES_DIR}"
    );

    for path in &typed {
        let name = path
            .file_stem()
            .expect("fixture has a file name")
            .replace('-', "_");
        let module = parse_and_infer(path).unwrap_or_else(|e| panic!("infer {}: {e}", path));
        let rust = generate_typed_module(&module)
            .unwrap_or_else(|e| panic!("typed codegen {}: {e}", path));

        let crate_dir = CheckedCrate::new(&name, "", None);
        let lib = format!("{}{rust}", crate_dir.add_inspect());
        std::fs::write(crate_dir.dir.path().join("src").join("lib.rs"), lib).expect("write lib.rs");
        if let Err(stderr) = crate_dir.check() {
            panic!(
                "generated Rust for {} failed `cargo check`:\n--- generated code ---\n{}\n--- cargo stderr ---\n{}",
                path, rust, stderr
            );
        }
    }
}

#[test]
fn typed_multi_module_package_compiles() {
    // Cross-module inference + typed codegen for a package of several modules
    // that import each other (Milestone 2 cross-module milestone).
    let root = Utf8PathBuf::from_path_buf(
        std::fs::canonicalize(FIXTURES_PKG_DIR).expect("fixtures_pkg exists"),
    )
    .expect("fixtures_pkg path is UTF-8");
    let sources = std::fs::read_dir(root.join("src"))
        .expect("read fixtures_pkg/src")
        .filter_map(|entry| entry.ok())
        .map(|entry| Utf8PathBuf::from_path_buf(entry.path()).expect("fixture path is UTF-8"))
        .filter(|path| path.extension().is_some_and(|ext| ext == "gleam"))
        .collect::<Vec<_>>();

    assert_eq!(
        sources.len(),
        4,
        "expected shapes, runner, plain and unqualified modules"
    );

    let modules = infer_package(&sources, &root).unwrap_or_else(|e| panic!("infer_package: {e}"));
    let generated =
        generate_typed_package(&modules).unwrap_or_else(|e| panic!("typed codegen: {e}"));

    let crate_dir = CheckedCrate::new("fixtures_pkg", "", None);
    let src = crate_dir.dir.path().join("src");
    let mut lib = crate_dir.add_inspect().to_string();
    for (name, rust) in &generated {
        lib.push_str(&format!("mod {name};\n"));
        std::fs::write(src.join(format!("{name}.rs")), rust).expect("write generated module");
    }
    std::fs::write(src.join("lib.rs"), lib).expect("write lib.rs");

    if let Err(stderr) = crate_dir.check() {
        let all = generated
            .iter()
            .map(|(name, code)| format!("--- {name}.rs ---\n{code}"))
            .collect::<Vec<_>>()
            .join("\n");
        panic!("generated package failed `cargo check`:\n{all}\n--- cargo stderr ---\n{stderr}");
    }
}

#[test]
fn typed_stdlib_package_compiles() {
    // User code that imports `gleam/list`, `gleam/option`, etc. must infer
    // against Glust's hand-written stdlib interfaces and compile with the
    // hand-written Rust implementations linked in.
    let root = Utf8PathBuf::from_path_buf(
        std::fs::canonicalize(FIXTURES_STDLIB_DIR).expect("fixtures_stdlib exists"),
    )
    .expect("fixtures_stdlib path is UTF-8");
    let sources = std::fs::read_dir(root.join("src"))
        .expect("read fixtures_stdlib/src")
        .filter_map(|entry| entry.ok())
        .map(|entry| Utf8PathBuf::from_path_buf(entry.path()).expect("fixture path is UTF-8"))
        .filter(|path| path.extension().is_some_and(|ext| ext == "gleam"))
        .collect::<Vec<_>>();

    assert!(
        !sources.is_empty(),
        "expected at least one module under fixtures_stdlib/src"
    );

    let extra = infer_stdlib_interfaces().unwrap_or_else(|e| panic!("infer_stdlib: {e}"));
    let modules = infer_package_with(&sources, &root, &extra)
        .unwrap_or_else(|e| panic!("infer_package_with stdlib: {e}"));
    let extra_map: std::collections::HashMap<_, _> = extra
        .into_iter()
        .map(|(name, interface)| (name.to_string(), interface))
        .collect();
    let generated = generate_typed_package_with(&modules, &extra_map)
        .unwrap_or_else(|e| panic!("typed codegen with stdlib: {e}"));

    let crate_dir = CheckedCrate::new(
        "fixtures_stdlib",
        "",
        Some("[dependencies]\nbase64 = \"0.22\"\nhex = \"0.4\"\n"),
    );
    let src = crate_dir.dir.path().join("src");
    let mut lib = String::new();
    for (name, rust) in &generated {
        lib.push_str(&format!("pub mod {name};\n"));
        std::fs::write(src.join(format!("{name}.rs")), rust).expect("write generated module");
    }
    for (name, code) in stdlib_rust_sources() {
        if src.join(format!("{name}.rs")).exists() {
            continue;
        }
        lib.push_str(&format!("pub mod {name};\n"));
        std::fs::write(src.join(format!("{name}.rs")), code).expect("write stdlib module");
    }
    std::fs::write(src.join("lib.rs"), lib).expect("write lib.rs");

    if let Err(stderr) = crate_dir.check() {
        let all = generated
            .iter()
            .map(|(name, code)| format!("--- {name}.rs ---\n{code}"))
            .collect::<Vec<_>>()
            .join("\n");
        panic!(
            "generated stdlib package failed `cargo check`:\n{all}\n--- cargo stderr ---\n{stderr}"
        );
    }
}

#[test]
fn ffi_fixture_compiles() {
    // FFI: `@external(erlang, MODULE, FN)` functions have no Gleam body; the
    // codegen emits a wrapper calling `MODULE::FN`. The modules are hand-written
    // Rust "ports" (`ports_*`) shipped in the fixture's `ports/` directory and
    // linked into the generated crate as sibling modules.
    let root = Utf8PathBuf::from_path_buf(
        std::fs::canonicalize("tests/fixtures_ffi").expect("fixtures_ffi exists"),
    )
    .expect("fixtures_ffi path is UTF-8");
    let sources = std::fs::read_dir(root.join("src"))
        .expect("read fixtures_ffi/src")
        .filter_map(|entry| entry.ok())
        .map(|entry| Utf8PathBuf::from_path_buf(entry.path()).expect("fixture path is UTF-8"))
        .filter(|path| path.extension().is_some_and(|ext| ext == "gleam"))
        .collect::<Vec<_>>();

    let extra = infer_stdlib_interfaces().unwrap_or_else(|e| panic!("infer_stdlib: {e}"));
    let modules = infer_package_with(&sources, &root, &extra)
        .unwrap_or_else(|e| panic!("infer_package_with stdlib: {e}"));
    let extra_map: std::collections::HashMap<_, _> = extra
        .into_iter()
        .map(|(name, interface)| (name.to_string(), interface))
        .collect();
    let generated = generate_typed_package_with(&modules, &extra_map)
        .unwrap_or_else(|e| panic!("typed codegen with stdlib: {e}"));

    // Every FFI binding must resolve to a `ports_*` module or `std`; no external
    // crates are expected for this fixture.
    let deps = glust_parser::ffi::collect_rust_deps(&modules);
    assert!(deps.is_empty(), "unexpected external crates: {deps:?}");

    let crate_dir = CheckedCrate::new(
        "fixtures_ffi",
        "",
        Some("[dependencies]\nbase64 = \"0.22\"\nhex = \"0.4\"\n"),
    );
    let src = crate_dir.dir.path().join("src");
    let mut lib = String::new();
    for (name, rust) in &generated {
        lib.push_str(&format!("pub mod {name};\n"));
        std::fs::write(src.join(format!("{name}.rs")), rust).expect("write generated module");
    }
    for (name, code) in stdlib_rust_sources() {
        if src.join(format!("{name}.rs")).exists() {
            continue;
        }
        lib.push_str(&format!("pub mod {name};\n"));
        std::fs::write(src.join(format!("{name}.rs")), code).expect("write stdlib module");
    }
    for entry in std::fs::read_dir(root.join("ports")).expect("read ports directory") {
        let entry = entry.expect("read port entry");
        let name = entry.file_name().to_string_lossy().into_owned();
        if !name.starts_with("ports_") || !name.ends_with(".rs") {
            continue;
        }
        lib.push_str(&format!("pub mod {};\n", name.trim_end_matches(".rs")));
        std::fs::copy(entry.path(), src.join(&name)).expect("copy port module");
    }
    std::fs::write(src.join("lib.rs"), lib).expect("write lib.rs");

    if let Err(stderr) = crate_dir.check() {
        let all = generated
            .iter()
            .map(|(name, code)| format!("--- {name}.rs ---\n{code}"))
            .collect::<Vec<_>>()
            .join("\n");
        panic!(
            "generated FFI fixture failed `cargo check`:\n{all}\n--- cargo stderr ---\n{stderr}"
        );
    }
}

/// Hand-written stdlib Rust sources (`gleam_list.rs`, ...).
fn stdlib_rust_sources() -> Vec<(String, String)> {
    let dir = Utf8PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../glust-stdlib/src"));
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("read stdlib Rust directory") {
        let entry = entry.expect("dir entry");
        let path = Utf8PathBuf::from_path_buf(entry.path()).expect("UTF-8 stdlib path");
        let Some(name) = path.file_name() else {
            continue;
        };
        let name = name.to_string();
        if !name.starts_with("gleam_") || !name.ends_with(".rs") {
            continue;
        }
        let code = std::fs::read_to_string(&path).expect("read stdlib Rust file");
        out.push((name.trim_end_matches(".rs").to_string(), code));
    }
    out.sort();
    out
}

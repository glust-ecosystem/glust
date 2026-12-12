//! Keeps each `src/gleam/<m>.gleam` declaration and `src/gleam_<m>.rs` in step.
//!
//! - A Gleam function whose body is `todo` is implemented in Rust, so the Rust
//!   module must have a free `pub fn` of the same name. Otherwise user code
//!   type-checks and then fails in `cargo build` with E0425.
//! - A free Rust `pub fn` that no Gleam declaration exposes is unreachable from
//!   Gleam. It must be declared, or listed in `RUST_ONLY` with a reason.

use std::collections::BTreeSet;
use std::path::Path;

/// Rust functions intentionally not exposed to Gleam (`module::name`).
/// Their Rust signatures differ from Gleam's stdlib, so exposing them would
/// mislead. Fix the signature before removing an entry.
const RUST_ONLY: &[&str] = &[
    "int::random",    // Gleam: random(max: Int) -> Int
    "int::to_base",   // helper; Gleam has to_base_string(Int, base: Int) -> Result(String, Nil)
    "int::byte_size", // not in Gleam's gleam/int
    "int::bit_size",  // not in Gleam's gleam/int
];

/// Names of free `pub fn` items in a Rust module (not methods in `impl` blocks).
fn rust_free_fns(src: &str) -> BTreeSet<String> {
    src.lines()
        .filter_map(|line| line.strip_prefix("pub fn "))
        .map(|rest| {
            let name: String = rest
                .chars()
                .take_while(|c| c.is_alphanumeric() || *c == '_' || *c == '#')
                .collect();
            name.trim_start_matches("r#").to_string()
        })
        .collect()
}

/// Gleam `pub fn` names, split into (body is `todo`, body is Gleam code).
fn gleam_fns(src: &str) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut todo = BTreeSet::new();
    let mut gleam = BTreeSet::new();
    let mut rest = src;
    while let Some(start) = rest.find("pub fn ") {
        let after = &rest[start + "pub fn ".len()..];
        let name: String = after
            .chars()
            .take_while(|c| c.is_alphanumeric() || *c == '_')
            .collect();
        // Function types use `fn(..) -> x`, so the first `{` opens the body.
        let body_start = after.find('{').expect("function has a body");
        let body = after[body_start + 1..].trim_start();
        if body.starts_with("todo") {
            todo.insert(name);
        } else {
            gleam.insert(name);
        }
        rest = &after[body_start..];
    }
    (todo, gleam)
}

#[test]
fn gleam_declarations_and_rust_implementations_match() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut problems = Vec::new();
    let mut modules = 0;
    for entry in std::fs::read_dir(root.join("gleam")).unwrap() {
        let path = entry.unwrap().path();
        let module = path.file_stem().unwrap().to_str().unwrap().to_string();
        let gleam_src = std::fs::read_to_string(&path).unwrap();
        let rust_path = root.join(format!("gleam_{module}.rs"));
        let rust_src = std::fs::read_to_string(&rust_path)
            .unwrap_or_else(|_| panic!("missing {}", rust_path.display()));
        modules += 1;

        let (todo, gleam_bodied) = gleam_fns(&gleam_src);
        let rust = rust_free_fns(&rust_src);
        for name in &todo {
            if !rust.contains(name) {
                problems.push(format!(
                    "{module}.{name}: declared with `todo` but gleam_{module}.rs has no `pub fn {name}`"
                ));
            }
        }
        for name in &rust {
            let key = format!("{module}::{name}");
            let declared = todo.contains(name) || gleam_bodied.contains(name);
            if declared && RUST_ONLY.contains(&key.as_str()) {
                problems.push(format!(
                    "{key}: listed in RUST_ONLY but gleam/{module}.gleam declares it; take it off the list"
                ));
            }
            if !declared && !RUST_ONLY.contains(&key.as_str()) {
                problems.push(format!(
                    "{module}.{name}: gleam_{module}.rs has it but gleam/{module}.gleam does not declare it"
                ));
            }
        }
    }
    assert!(modules > 10, "expected the stdlib modules, found {modules}");
    assert!(
        problems.is_empty(),
        "stdlib out of step:\n{}",
        problems.join("\n")
    );
}

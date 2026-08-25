//! Compile-time verification of generated port modules.
//!
//! A generated module is only accepted if a scratch crate that calls every
//! requested function with its exact signature passes `cargo check`. This is
//! the gate that turns "model output" into "code we can ship".

use std::path::Path;
use std::process::Command;

use anyhow::Result;
use glust_codegen::FfiSignature;

use crate::parse::PortSpec;

/// Render the final port-module source from a parsed spec.
pub fn render_module(spec: &PortSpec) -> String {
    let mut out = String::new();
    if !spec.module_doc.is_empty() {
        out.push_str(&format!("//! {}\n\n", spec.module_doc));
    }
    for function in &spec.functions {
        out.push_str(function.code.trim());
        out.push_str("\n\n");
    }
    out
}

/// Check that `module_source` compiles and exposes every signature.
///
/// Builds a scratch crate whose `lib.rs` declares the port module and defines
/// one harness function per requested signature that forwards to it. Returns
/// the compiler stderr on failure so it can be fed back to the model.
pub fn check_port_module(
    port_module: &str,
    module_source: &str,
    spec: &PortSpec,
    signatures: &[FfiSignature],
) -> Result<(), String> {
    let dir = tempfile::tempdir().map_err(|e| format!("failed to create scratch crate: {e}"))?;
    write_scratch_crate(dir.path(), port_module, module_source, spec, signatures)
        .map_err(|e| format!("failed to write scratch crate: {e}"))?;

    let output = Command::new("cargo")
        .args(["check", "--quiet"])
        .current_dir(dir.path())
        .output()
        .map_err(|e| format!("failed to run cargo check: {e}"))?;
    if output.status.success() {
        return Ok(());
    }
    Err(String::from_utf8_lossy(&output.stderr).into_owned())
}

fn write_scratch_crate(
    dir: &Path,
    port_module: &str,
    module_source: &str,
    spec: &PortSpec,
    signatures: &[FfiSignature],
) -> Result<()> {
    let mut manifest = String::from(
        "[package]\nname = \"port_harness\"\nversion = \"0.0.0\"\nedition = \"2021\"\npublish = false\n\n[dependencies]\n",
    );
    for dep in &spec.crates {
        let version = if dep.version.is_empty() {
            "*"
        } else {
            &dep.version
        };
        if dep.features.is_empty() {
            manifest.push_str(&format!("{} = \"{}\"\n", dep.name, version));
        } else {
            manifest.push_str(&format!(
                "{} = {{ version = \"{}\", features = [{}] }}\n",
                dep.name,
                version,
                dep.features
                    .iter()
                    .map(|f| format!("\"{f}\""))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    std::fs::write(dir.join("Cargo.toml"), manifest)?;

    let mut lib = format!("#![allow(dead_code)]\n\npub mod {port_module};\n\n");
    for sig in signatures {
        let params: Vec<(String, &str)> = sig
            .args
            .iter()
            .enumerate()
            .map(|(i, (name, ty))| (sanitize_param_name(name, i), ty.as_str()))
            .collect();
        let args = params
            .iter()
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect::<Vec<_>>()
            .join(", ");
        let call_args = params
            .iter()
            .map(|(name, _)| name.as_str())
            .collect::<Vec<_>>()
            .join(", ");
        lib.push_str(&format!(
            "fn __check_{}({args}) -> {} {{\n    {port_module}::{}({call_args})\n}}\n\n",
            sig.gleam_name, sig.return_type, sig.gleam_name
        ));
    }
    std::fs::create_dir_all(dir.join("src"))?;
    std::fs::write(dir.join("src").join("lib.rs"), lib)?;
    std::fs::write(
        dir.join("src").join(format!("{port_module}.rs")),
        module_source,
    )?;
    Ok(())
}

/// A parameter name usable in generated Rust: Gleam discards (`_`), empty
/// strings, Rust keywords, and non-identifier junk become `arg{index}`.
fn sanitize_param_name(name: &str, index: usize) -> String {
    const KEYWORDS: [&str; 54] = [
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum",
        "extern", "false", "fn", "for", "if", "impl", "in", "let", "loop", "match", "mod", "move",
        "mut", "pub", "ref", "return", "self", "static", "struct", "super", "trait", "true",
        "type", "unsafe", "use", "where", "while", "abstract", "become", "box", "do", "final",
        "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen", "raw",
        "safe", "union",
    ];
    let valid = !name.is_empty()
        && name != "_"
        && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        && name
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && !KEYWORDS.contains(&name);
    if valid {
        name.to_string()
    } else {
        format!("arg{index}")
    }
}

#[cfg(test)]
mod tests {
    use super::sanitize_param_name;

    #[test]
    fn keeps_valid_names() {
        assert_eq!(sanitize_param_name("data", 0), "data");
        assert_eq!(sanitize_param_name("_private", 1), "_private");
        assert_eq!(sanitize_param_name("a1_b2", 2), "a1_b2");
    }

    #[test]
    fn synthesizes_invalid_names() {
        assert_eq!(sanitize_param_name("_", 0), "arg0");
        assert_eq!(sanitize_param_name("", 3), "arg3");
        assert_eq!(sanitize_param_name("type", 0), "arg0");
        assert_eq!(sanitize_param_name("fn", 1), "arg1");
        assert_eq!(sanitize_param_name("1st", 2), "arg2");
        assert_eq!(sanitize_param_name("with space", 4), "arg4");
        assert_eq!(sanitize_param_name("with-dash", 5), "arg5");
    }
}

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
        let args = sig
            .args
            .iter()
            .map(|(name, ty)| format!("{name}: {ty}"))
            .collect::<Vec<_>>()
            .join(", ");
        let call_args = sig
            .args
            .iter()
            .map(|(name, _)| name.clone())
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

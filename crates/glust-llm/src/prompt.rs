//! Prompt construction for port-module generation.
//!
//! The system prompt fixes the JSON contract and Glust's Rust type mapping;
//! project skills ([`Skill`]) are appended as extra guidance. The user prompt
//! carries the concrete signatures to implement.

use glust_codegen::FfiSignature;

/// One reusable prompt fragment ("skill") injected into the system prompt.
#[derive(Debug, Clone)]
pub struct Skill {
    pub name: String,
    pub content: String,
}

/// Everything needed to generate one port module.
#[derive(Debug, Clone)]
pub struct BindingRequest {
    /// The external module string from `@external(erlang, MODULE, ...)`,
    /// e.g. `"crypto"`.
    pub external_module: String,
    /// The signatures that must be implemented.
    pub signatures: Vec<FfiSignature>,
}

/// Render the system prompt: role, type-mapping table, JSON contract, rules.
pub fn system_prompt() -> String {
    r#"You are an expert Rust engineer generating FFI "port" modules for Glust,
a Gleam-to-Rust transpiler. Glust code calls native functionality through typed
declarations; you implement those declarations in Rust.

Glust maps Gleam types to Rust types exactly like this:
  Int -> i64          Float -> f64        String -> String
  Bool -> bool        Nil -> ()           BitArray -> Vec<u8>
  List(a) -> Vec<a>   Option(a) -> Option<a>
  Result(a, e) -> Result<a, e>            #(a, b) -> (a, b)

Write ONE self-contained Rust module implementing EVERY requested function with
EXACTLY the requested names and signatures. Parameter names may differ; types
must match exactly.

Rules:
1. Reuse well-maintained crates.io crates; never hand-roll crypto, encoding,
   or parsing primitives.
2. Only stable, popular crates. Prefer the RustCrypto and serde ecosystems.
3. No unsafe code unless unavoidable. No #[cfg] target-specific code.
4. Map errors faithfully: return Err(String) with a helpful message instead of
   panicking or calling unwrap/expect on fallible operations.
5. Functions are pure unless their purpose is I/O.

Respond with ONLY a JSON object - no markdown fences, no commentary:
{
  "module_doc": "one-line description of the port module",
  "crates": [{"name": "<crate>", "version": "<cargo version requirement>", "features": ["..."]}],
  "functions": [{"name": "<function name>", "code": "pub fn ..."}]
}
Each "code" string holds ONE complete Rust item (usually a pub fn). Do not put
use statements at module top level. IMPORTANT: trait methods (e.g.
sha2::Digest::new/update/finalize, rand RngCore::fill_bytes, std::io Read/Write)
only resolve when their trait is in scope - fully qualified paths are NOT
enough. Import traits inside each function body:
  "code": "pub fn sha256(data: Vec<u8>) -> Vec<u8> { use sha2::Digest; let mut h = sha2::Sha256::new(); h.update(data); h.finalize().to_vec() }""#
        .to_string()
}

/// Render the user prompt for one binding group.
pub fn user_prompt(request: &BindingRequest) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "External module: \"{}\"\n\nImplement these functions:\n",
        request.external_module
    ));
    for sig in &request.signatures {
        out.push_str(&format!("- {}\n", sig.to_display_string()));
    }
    out
}

/// Render the repair prompt after a failed `cargo check`.
pub fn repair_prompt(request: &BindingRequest, previous_code: &str, cargo_errors: &str) -> String {
    format!(
        "{}\n\nYour previous module failed to compile:\n\n```rust\n{previous_code}\n```\n\nCompiler errors:\n\n{cargo_errors}\n\nFix the module. Respond again with ONLY the JSON object.",
        user_prompt(request)
    )
}

/// Append project skills to a base system prompt.
pub fn with_skills(base: &str, skills: &[Skill]) -> String {
    if skills.is_empty() {
        return base.to_string();
    }
    let mut out = base.to_string();
    out.push_str("\n\n## Project skills\n");
    for skill in skills {
        out.push_str(&format!("\n### {}\n{}\n", skill.name, skill.content));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> BindingRequest {
        BindingRequest {
            external_module: "crypto".to_string(),
            signatures: vec![FfiSignature {
                gleam_name: "sha256".to_string(),
                external_module: "crypto".to_string(),
                external_function: "sha256".to_string(),
                args: vec![("data".to_string(), "Vec<u8>".to_string())],
                return_type: "Vec<u8>".to_string(),
            }],
        }
    }

    #[test]
    fn user_prompt_lists_signatures() {
        let prompt = user_prompt(&request());
        assert!(prompt.contains("External module: \"crypto\""));
        assert!(prompt.contains("fn sha256(data: Vec<u8>) -> Vec<u8>"));
    }

    #[test]
    fn repair_prompt_includes_errors() {
        let prompt = repair_prompt(&request(), "old code", "error[E0308]");
        assert!(prompt.contains("old code"));
        assert!(prompt.contains("error[E0308]"));
    }

    #[test]
    fn skills_are_appended() {
        let base = system_prompt();
        let plain = with_skills(&base, &[]);
        assert_eq!(plain, base);
        let skilled = with_skills(
            &base,
            &[Skill {
                name: "style".to_string(),
                content: "Prefer thiserror.".to_string(),
            }],
        );
        assert!(skilled.contains("### style"));
        assert!(skilled.contains("Prefer thiserror."));
    }
}

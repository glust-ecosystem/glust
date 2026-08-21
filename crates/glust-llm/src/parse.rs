//! Response parsing: extract the port-module JSON contract from an LLM reply.
//!
//! Models differ in how they wrap payloads: markdown fences, prose before the
//! object, or MiniMax-style `<think>` blocks. Everything except a JSON object
//! is stripped before deserialization.

use anyhow::{bail, Context, Result};
use serde::Deserialize;

/// A crates.io dependency requested by the model.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct DepSpec {
    pub name: String,
    #[serde(default)]
    pub version: String,
    #[serde(default)]
    pub features: Vec<String>,
}

/// One generated function.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct GeneratedFn {
    pub name: String,
    pub code: String,
}

/// The JSON contract the model must return for a port module.
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct PortSpec {
    #[serde(default)]
    pub module_doc: String,
    #[serde(default)]
    pub crates: Vec<DepSpec>,
    pub functions: Vec<GeneratedFn>,
}

/// Strip `<think>...</think>` blocks (MiniMax M-series embeds reasoning in
/// content when `normalize_reasoning_content` is unavailable) and markdown
/// code fences, then return the outermost JSON object.
pub fn extract_json(raw: &str) -> Result<String> {
    // Reasoning blocks may appear anywhere; drop them repeatedly.
    let mut text = raw.trim().to_string();
    while let Some(start) = text.find("<think>") {
        let Some(end_rel) = text[start..].find("</think>") else {
            break;
        };
        let end = start + end_rel + "</think>".len();
        text = format!("{}{}", &text[..start], &text[end..])
            .trim()
            .to_string();
    }

    // Markdown fences.
    if let Some(rest) = text.strip_prefix("```") {
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_alphanumeric());
        let rest = rest.trim_start_matches(['\r', '\n']);
        text = rest.to_string();
    }
    if let Some(rest) = text.strip_suffix("```") {
        text = rest.trim_end().to_string();
    }

    // Outermost JSON object.
    let Some(start) = text.find('{') else {
        bail!("no JSON object found in model response:\n{text}")
    };
    let end = text
        .rfind('}')
        .context("unterminated JSON object in model response")?;
    if end < start {
        bail!("malformed JSON object in model response");
    }
    Ok(text[start..=end].to_string())
}

/// Parse and validate a port spec: every requested function must be present.
pub fn parse_port_spec(raw: &str, expected_functions: &[String]) -> Result<PortSpec> {
    let json = extract_json(raw)?;
    let spec: PortSpec =
        serde_json::from_str(&json).context("model response is not a valid port spec")?;
    for name in expected_functions {
        if !spec.functions.iter().any(|f| &f.name == name) {
            bail!("model response is missing function `{name}`");
        }
    }
    Ok(spec)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_json() {
        let raw =
            r#"{"module_doc":"d","crates":[],"functions":[{"name":"f","code":"pub fn f() {}"}]}"#;
        let spec = parse_port_spec(raw, &["f".to_string()]).unwrap();
        assert_eq!(spec.functions[0].name, "f");
    }

    #[test]
    fn parses_fenced_json_with_prose() {
        let raw = "Here you go!\n```json\n{\"crates\":[],\"functions\":[{\"name\":\"g\",\"code\":\"x\"}]}\n```\n";
        let spec = parse_port_spec(raw, &["g".to_string()]).unwrap();
        assert_eq!(spec.functions[0].name, "g");
    }

    #[test]
    fn strips_think_blocks() {
        let raw = "<think>I should use sha2</think>{\"crates\":[],\"functions\":[{\"name\":\"h\",\"code\":\"y\"}]}";
        let spec = parse_port_spec(raw, &["h".to_string()]).unwrap();
        assert_eq!(spec.functions[0].name, "h");
    }

    #[test]
    fn missing_function_is_an_error() {
        let raw = r#"{"crates":[],"functions":[]}"#;
        assert!(parse_port_spec(raw, &["nope".to_string()]).is_err());
    }

    #[test]
    fn non_json_is_an_error() {
        assert!(extract_json("sorry, I cannot help with that").is_err());
    }
}

//! LLM-assisted port generation for Glust.
//!
//! Glust code reaches native functionality through typed declarations
//! (`@external(erlang, MODULE, FN)`). When no hand-written port module backs
//! those declarations, this crate asks a BYOK (bring-your-own-key) LLM to
//! generate one, verifies it with a real `cargo check` harness, and repairs
//! it from compiler errors until it compiles.
//!
//! The LLM call itself is abstracted behind [`Responder`] so tests can script
//! responses; [`GenAiResponder`] is the production implementation on top of
//! the `genai` crate.

pub mod config;
mod harness;
mod parse;
mod prompt;

use std::cell::RefCell;
use std::collections::VecDeque;
use std::path::Path;

use anyhow::{anyhow, bail, Context as _, Result};
use genai::adapter::AdapterKind;
use genai::chat::{ChatMessage, ChatOptions, ChatRequest};
use genai::resolver::{AuthData, Endpoint, ServiceTargetResolver};
use genai::ServiceTarget;
use genai::{Client, WebConfig};

pub use glust_codegen::FfiSignature;
pub use parse::{parse_port_spec, DepSpec, GeneratedFn, PortSpec};
pub use prompt::{repair_prompt, system_prompt, user_prompt, with_skills, BindingRequest, Skill};

/// How many `cargo check`-driven repair rounds to allow per binding group.
pub const DEFAULT_MAX_REPAIR_ATTEMPTS: u32 = 2;

/// Connection settings for the production responder; assembled from the
/// global `llm.json` plus per-project `[ffi.llm]` overrides (see `config`).
#[derive(Debug, Clone)]
pub struct LlmOptions {
    /// A `genai` adapter name: `minimax`, `openai`, `anthropic`, `gemini`,
    /// `deepseek`, `groq`, `ollama`, ...
    pub provider: String,
    /// The model name as the provider knows it, e.g. `MiniMax-M3`.
    pub model: String,
    /// Override the API endpoint (e.g. MiniMax China: `https://api.minimaxi.com/anthropic/v1/`).
    pub base_url: Option<String>,
    /// Inline API key (file-based injection). Wins over `api_key_envs`.
    pub api_key: Option<String>,
    /// Environment variables holding the API key, tried in order. Empty =
    /// use the provider's own convention (`MINIMAX_API_KEY`, ...).
    pub api_key_envs: Vec<String>,
    /// Request timeout in seconds.
    pub timeout_seconds: Option<u64>,
}

impl Default for LlmOptions {
    fn default() -> Self {
        Self {
            provider: "minimax".to_string(),
            model: "MiniMax-M3".to_string(),
            base_url: None,
            api_key: None,
            api_key_envs: Vec::new(),
            timeout_seconds: None,
        }
    }
}

/// A chat-completion backend. One call = one system + user turn.
pub trait Responder {
    fn complete(&self, system: &str, user: &str) -> Result<String>;
}

/// Production [`Responder`] backed by `genai`. Synchronous by design: it owns
/// a private tokio runtime so callers never see async.
pub struct GenAiResponder {
    runtime: tokio::runtime::Runtime,
    client: Client,
    model: String,
}

impl GenAiResponder {
    pub fn new(options: &LlmOptions) -> Result<Self> {
        let adapter = AdapterKind::from_lower_str(&options.provider).ok_or_else(|| {
            anyhow!(
                "unknown LLM provider '{}' (genai adapters include: openai, anthropic, \
                 gemini, minimax, deepseek, groq, xai, moonshot, ollama)",
                options.provider
            )
        })?;

        // Fail fast on a configured env chain with no key present, so the
        // user sees which variables we tried instead of a provider 401.
        if options.api_key.is_none()
            && !options.api_key_envs.is_empty()
            && options
                .api_key_envs
                .iter()
                .all(|env| std::env::var(env).is_err())
        {
            bail!(
                "none of the API key environment variables are set (tried: {})",
                options.api_key_envs.join(", ")
            );
        }

        let mut builder = Client::builder();
        let needs_resolver = options.base_url.is_some()
            || options.api_key.is_some()
            || !options.api_key_envs.is_empty();
        if needs_resolver {
            let base_url = options.base_url.clone();
            let api_key = options.api_key.clone();
            let api_key_envs = options.api_key_envs.clone();
            let resolver =
                ServiceTargetResolver::from_resolver_fn(move |mut target: ServiceTarget| {
                    if let Some(url) = &base_url {
                        target.endpoint = Endpoint::from_owned(url.clone());
                    }
                    // Inline key wins; otherwise the first env var that is set.
                    if let Some(key) = &api_key {
                        target.auth = AuthData::from_single(key.clone());
                    } else if let Some(env) = api_key_envs.iter().find(|e| std::env::var(e).is_ok())
                    {
                        target.auth = AuthData::from_single(std::env::var(env).unwrap_or_default());
                    }
                    // Force the adapter even when the model name's prefix
                    // heuristic would pick a different one.
                    target.model.adapter_kind = adapter;
                    Ok(target)
                });
            builder = builder.with_service_target_resolver(resolver);
        }
        if let Some(seconds) = options.timeout_seconds {
            builder = builder.with_web_config(WebConfig {
                timeout: Some(std::time::Duration::from_secs(seconds)),
                ..Default::default()
            });
        }

        Ok(Self {
            runtime: tokio::runtime::Runtime::new()?,
            client: builder.build(),
            model: options.model.clone(),
        })
    }
}

impl Responder for GenAiResponder {
    fn complete(&self, system: &str, user: &str) -> Result<String> {
        let request = ChatRequest::new(vec![ChatMessage::system(system), ChatMessage::user(user)]);
        let chat_options = ChatOptions::default().with_normalize_reasoning_content(true);
        let response = self.runtime.block_on(self.client.exec_chat(
            &self.model,
            request,
            Some(&chat_options),
        ))?;
        response
            .first_text()
            .map(str::to_string)
            .ok_or_else(|| anyhow!("model returned an empty response"))
    }
}

/// Scripted [`Responder`] for tests: returns queued responses in order.
pub struct MockResponder {
    responses: RefCell<VecDeque<String>>,
}

impl MockResponder {
    pub fn new(responses: Vec<String>) -> Self {
        Self {
            responses: RefCell::new(responses.into()),
        }
    }
}

impl Responder for MockResponder {
    fn complete(&self, _system: &str, _user: &str) -> Result<String> {
        self.responses
            .borrow_mut()
            .pop_front()
            .ok_or_else(|| anyhow!("no scripted response left"))
    }
}

/// The outcome of resolving one external-module group.
#[derive(Debug, Clone)]
pub struct Resolution {
    /// The `@external(erlang, ...)` module string, e.g. `"crypto"`.
    pub external_module: String,
    /// The generated port module name, e.g. `"ports_crypto"`.
    pub port_module: String,
    /// Full Rust source of the port module.
    pub code: String,
    /// The parsed spec (crates to link, function list).
    pub spec: PortSpec,
}

/// Generate and verify the port module for one binding group.
///
/// Attempts generation, checks it with a scratch-crate `cargo check` harness,
/// and feeds compiler errors back to the model up to
/// `max_repair_attempts` times before giving up.
pub fn resolve_group(
    responder: &dyn Responder,
    request: &BindingRequest,
    skills: &[Skill],
    max_repair_attempts: u32,
) -> Result<Resolution> {
    let port_module = port_module_name(&request.external_module);
    let system = with_skills(&system_prompt(), skills);
    let expected: Vec<String> = request
        .signatures
        .iter()
        .map(|s| s.gleam_name.clone())
        .collect();

    let mut last_errors = String::new();
    let mut last_code = String::new();
    for attempt in 0..=max_repair_attempts {
        let user = if attempt == 0 {
            user_prompt(request)
        } else {
            repair_prompt(request, &last_code, &last_errors)
        };
        let raw = responder.complete(&system, &user)?;
        let spec = match parse_port_spec(&raw, &expected) {
            Ok(spec) => spec,
            Err(error) => {
                last_code = raw;
                last_errors = format!("{error:#}");
                continue;
            }
        };
        let code = harness::render_module(&spec);
        match harness::check_port_module(&port_module, &code, &spec, &request.signatures) {
            Ok(()) => {
                return Ok(Resolution {
                    external_module: request.external_module.clone(),
                    port_module,
                    code,
                    spec,
                })
            }
            Err(errors) => {
                last_code = code;
                last_errors = errors;
            }
        }
    }
    bail!(
        "port module `{port_module}` did not compile after {} attempt(s):\n{last_errors}",
        max_repair_attempts + 1
    )
}

/// `crypto` -> `ports_crypto`; non-alphanumeric characters become `_`.
pub fn port_module_name(external_module: &str) -> String {
    let sanitized: String = external_module
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("ports_{sanitized}")
}

/// Write the generated module to `<root>/ports/<port_module>.rs`.
pub fn write_port_file(root: &Path, resolution: &Resolution) -> Result<std::path::PathBuf> {
    let ports_dir = root.join("ports");
    std::fs::create_dir_all(&ports_dir)?;
    let path = ports_dir.join(format!("{}.rs", resolution.port_module));
    std::fs::write(&path, &resolution.code)?;
    Ok(path)
}

/// Record the resolution in `<root>/glust.toml`: the routed mapping entry for
/// the external module plus plain dependency entries for any extra crates.
///
/// Note: the file is rewritten through a TOML round-trip, which drops
/// comments; keep `glust.toml` free of them or re-add after resolution.
pub fn update_glust_toml(root: &Path, resolution: &Resolution) -> Result<()> {
    let path = root.join("glust.toml");
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    let mut table: toml::Table = if raw.is_empty() {
        toml::Table::new()
    } else {
        raw.parse().context("glust.toml is not valid TOML")?
    };

    let ffi = table
        .entry("ffi")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    let mappings = ffi
        .as_table_mut()
        .context("[ffi] is not a table")?
        .entry("mappings")
        .or_insert_with(|| toml::Value::Table(toml::Table::new()));
    let mappings = mappings
        .as_table_mut()
        .context("[ffi.mappings] is not a table")?;

    let primary = resolution.spec.crates.first();
    let mut entry = toml::Table::new();
    entry.insert(
        "crate_name".to_string(),
        toml::Value::String(
            primary
                .map(|d| d.name.clone())
                .unwrap_or_else(|| resolution.port_module.clone()),
        ),
    );
    if let Some(dep) = primary {
        if !dep.version.is_empty() {
            entry.insert(
                "version".to_string(),
                toml::Value::String(dep.version.clone()),
            );
        }
        if !dep.features.is_empty() {
            entry.insert(
                "features".to_string(),
                toml::Value::Array(
                    dep.features
                        .iter()
                        .cloned()
                        .map(toml::Value::String)
                        .collect(),
                ),
            );
        }
    }
    entry.insert(
        "module".to_string(),
        toml::Value::String(resolution.port_module.clone()),
    );
    mappings.insert(
        resolution.external_module.clone(),
        toml::Value::Table(entry),
    );

    for dep in resolution.spec.crates.iter().skip(1) {
        let mut dep_entry = toml::Table::new();
        dep_entry.insert(
            "crate_name".to_string(),
            toml::Value::String(dep.name.clone()),
        );
        if !dep.version.is_empty() {
            dep_entry.insert(
                "version".to_string(),
                toml::Value::String(dep.version.clone()),
            );
        }
        if !dep.features.is_empty() {
            dep_entry.insert(
                "features".to_string(),
                toml::Value::Array(
                    dep.features
                        .iter()
                        .cloned()
                        .map(toml::Value::String)
                        .collect(),
                ),
            );
        }
        mappings.insert(dep.name.clone(), toml::Value::Table(dep_entry));
    }

    std::fs::write(&path, toml::to_string_pretty(&table)?)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn request() -> BindingRequest {
        BindingRequest {
            external_module: "my-mod".to_string(),
            signatures: vec![FfiSignature {
                gleam_name: "identity".to_string(),
                external_module: "my-mod".to_string(),
                external_function: "identity".to_string(),
                args: vec![("x".to_string(), "i64".to_string())],
                return_type: "i64".to_string(),
            }],
        }
    }

    fn good_response() -> String {
        r#"{"module_doc":"identity helper","crates":[],"functions":[{"name":"identity","code":"pub fn identity(x: i64) -> i64 { x }"}]}"#.to_string()
    }

    #[test]
    fn port_module_names_are_sanitized() {
        assert_eq!(port_module_name("crypto"), "ports_crypto");
        assert_eq!(port_module_name("my-mod"), "ports_my_mod");
    }

    #[test]
    fn resolves_on_first_success() {
        let responder = MockResponder::new(vec![good_response()]);
        let resolution =
            resolve_group(&responder, &request(), &[], DEFAULT_MAX_REPAIR_ATTEMPTS).unwrap();
        assert_eq!(resolution.port_module, "ports_my_mod");
        assert!(resolution.code.contains("pub fn identity"));
    }

    #[test]
    fn repairs_from_compiler_errors() {
        let broken = good_response().replace("{ x }", "{ x.foo }");
        let responder = MockResponder::new(vec![broken, good_response()]);
        let resolution =
            resolve_group(&responder, &request(), &[], DEFAULT_MAX_REPAIR_ATTEMPTS).unwrap();
        assert!(resolution.code.contains("pub fn identity"));
    }

    #[test]
    fn gives_up_after_attempts() {
        let broken = good_response().replace("{ x }", "{ x.foo }");
        let responder = MockResponder::new(vec![broken; 5]);
        assert!(resolve_group(&responder, &request(), &[], 1).is_err());
    }
}

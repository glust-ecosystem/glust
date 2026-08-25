//! Global LLM configuration file (`glust/llm.json`), located through the
//! XDG Base Directory spec.
//!
//! The schema adopts the relevant subset of [opencode's config](https://opencode.ai/config.json)
//! — provider definitions, `provider/model` selection, enable/disable lists,
//! and `instructions` — so provider blocks can be copied over. Unknown
//! fields are ignored for forward compatibility; a dedicated opencode-config
//! crate may replace this module later.
//!
//! Precedence (highest wins): per-project `[ffi.llm]` > `llm.json` >
//! built-in defaults.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};
use genai::adapter::AdapterKind;
use serde::Deserialize;

use crate::prompt::Skill;

/// Top-level `llm.json` document.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct LlmFileConfig {
    /// Default model as `provider/model`, e.g. `"minimax/MiniMax-M3"`.
    pub model: Option<String>,
    /// Reserved for auxiliary tasks; accepted but unused.
    pub small_model: Option<String>,
    /// When non-empty, ONLY these providers may be used.
    pub enabled_providers: Option<Vec<String>>,
    /// Providers that must not be used.
    pub disabled_providers: Option<Vec<String>>,
    /// Files appended to the system prompt as skills; relative paths resolve
    /// against the directory containing this config file.
    pub instructions: Option<Vec<String>>,
    /// Provider definitions keyed by provider id (`"minimax"`, `"openai"`,
    /// or any custom id pointing at a known adapter via `api`).
    pub provider: Option<HashMap<String, ProviderFileConfig>>,
}

/// One entry of the `provider` map. opencode extras (`npm`, `models`,
/// `whitelist`, ...) are ignored.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderFileConfig {
    /// The `genai` adapter id (`minimax`, `openai`, ...). Defaults to the
    /// key this entry is filed under.
    pub api: Option<String>,
    /// Environment variables holding the API key, tried in order.
    pub env: Option<Vec<String>>,
    /// Endpoint/key/timeout overrides.
    pub options: Option<ProviderOptions>,
}

/// Provider connection overrides; field names match opencode's.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct ProviderOptions {
    /// Inline API key (file-based injection). Wins over `env`.
    pub api_key: Option<String>,
    /// API endpoint override (opencode uses `baseURL`).
    #[serde(rename = "baseURL")]
    pub base_url: Option<String>,
    /// Request timeout in milliseconds (opencode units).
    pub timeout: Option<u64>,
}

/// A loaded global config plus the directory it came from (for resolving
/// relative instruction paths).
#[derive(Debug, Clone)]
pub struct GlobalConfig {
    pub config: LlmFileConfig,
    pub dir: PathBuf,
}

/// Locate `glust/llm.json` following the XDG Base Directory spec:
/// `$XDG_CONFIG_HOME`, then the `$XDG_CONFIG_DIRS` chain, defaulting to
/// `~/.config`. Returns `None` when no file exists or the environment has
/// no usable home directory.
pub fn find_global_config() -> Option<PathBuf> {
    let dirs = xdg::BaseDirectories::with_prefix("glust");
    dirs.find_config_file("llm.json")
}

/// Load and parse the global config. Returns `Ok(None)` when absent; errors
/// when present but unreadable or malformed.
pub fn load_global() -> Result<Option<GlobalConfig>> {
    let Some(path) = find_global_config() else {
        return Ok(None);
    };
    let text =
        std::fs::read_to_string(&path).with_context(|| format!("read {}", path.display()))?;
    let config = parse(&text).with_context(|| format!("parse {}", path.display()))?;
    let dir = path.parent().map(Path::to_path_buf).unwrap_or_default();
    Ok(Some(GlobalConfig { config, dir }))
}

/// Parse an `llm.json` document.
pub fn parse(text: &str) -> Result<LlmFileConfig> {
    Ok(serde_json::from_str(text)?)
}

/// Per-project selection and overrides (from `[ffi.llm]` in glust.toml).
#[derive(Debug, Clone, Default)]
pub struct Selection {
    pub provider: Option<String>,
    pub model: Option<String>,
    pub base_url: Option<String>,
    pub api_key_env: Option<String>,
    pub timeout_seconds: Option<u64>,
}

/// Resolve the effective [`LlmOptions`] plus the skill list from the global
/// `instructions`. Precedence: selection > global > built-in defaults
/// (`minimax` / `MiniMax-M3`).
pub fn resolve_options(
    global: Option<&GlobalConfig>,
    selection: &Selection,
) -> Result<(crate::LlmOptions, Vec<Skill>)> {
    if selection.provider.is_some() != selection.model.is_some() {
        bail!("project config must set both `provider` and `model`, or neither");
    }

    // 1. Which provider + model? Project selection beats global `model`.
    let (provider, model) = if let (Some(p), Some(m)) = (&selection.provider, &selection.model) {
        (p.clone(), m.clone())
    } else if let Some(model_ref) = global.and_then(|g| g.config.model.as_deref()) {
        split_model_ref(model_ref)?
    } else {
        ("minimax".to_string(), "MiniMax-M3".to_string())
    };

    // 2. Honor enable/disable lists.
    let doc = global.map(|g| &g.config);
    if let Some(disabled) = doc.and_then(|c| c.disabled_providers.as_ref()) {
        if disabled.contains(&provider) {
            bail!("provider `{provider}` is listed in llm.json `disabledProviders`");
        }
    }
    if let Some(enabled) = doc.and_then(|c| c.enabled_providers.as_ref()) {
        if !enabled.is_empty() && !enabled.contains(&provider) {
            bail!(
                "provider `{provider}` is not in llm.json `enabledProviders` ({})",
                enabled.join(", ")
            );
        }
    }

    // 3. Provider entry: known adapter by id, or via its `api` override.
    let entry = doc
        .and_then(|c| c.provider.as_ref())
        .and_then(|m| m.get(&provider));
    let adapter_id = entry
        .and_then(|e| e.api.clone())
        .unwrap_or_else(|| provider.clone());
    if AdapterKind::from_lower_str(&adapter_id).is_none() {
        bail!(
            "unknown LLM provider `{adapter_id}` (genai adapters include: openai, \
             anthropic, gemini, minimax, deepseek, groq, xai, moonshot, ollama)"
        );
    }

    let opts = entry.and_then(|e| e.options.clone()).unwrap_or_default();
    let mut options = crate::LlmOptions {
        provider: adapter_id,
        model,
        base_url: opts.base_url.clone(),
        api_key: opts.api_key.clone(),
        api_key_envs: entry.and_then(|e| e.env.clone()).unwrap_or_default(),
        timeout_seconds: opts.timeout.map(|ms| ms.div_ceil(1000)),
    };

    // 4. Project-level overrides win per field.
    if selection.base_url.is_some() {
        options.base_url = selection.base_url.clone();
    }
    if let Some(env) = &selection.api_key_env {
        options.api_key_envs = vec![env.clone()];
    }
    if selection.timeout_seconds.is_some() {
        options.timeout_seconds = selection.timeout_seconds;
    }

    // 5. Global instructions become skills.
    let mut skills = Vec::new();
    if let Some(g) = global {
        for file in g.config.instructions.iter().flatten() {
            let path = g.dir.join(file);
            let content = std::fs::read_to_string(&path)
                .with_context(|| format!("read instruction file {}", path.display()))?;
            let name = Path::new(file)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or(file)
                .to_string();
            skills.push(Skill { name, content });
        }
    }

    Ok((options, skills))
}

/// Split `"minimax/MiniMax-M3"` into `("minimax", "MiniMax-M3")` on the
/// FIRST slash, so OpenRouter-style ids survive: `"openrouter/deepseek/r1"`
/// → `("openrouter", "deepseek/r1")`.
fn split_model_ref(model: &str) -> Result<(String, String)> {
    let Some((provider, rest)) = model.split_once('/') else {
        bail!("model must be `provider/model` (e.g. \"minimax/MiniMax-M3\"), got `{model}`")
    };
    Ok((provider.to_string(), rest.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_opencode_style_document() {
        let text = r#"{
            "$schema": "https://opencode.ai/config.json",
            "model": "minimax/MiniMax-M3",
            "small_model": "openai/gpt-5-mini",
            "enabled_providers": ["minimax", "openai"],
            "disabled_providers": [],
            "instructions": ["rules.md"],
            "provider": {
                "minimax": {
                    "api": "minimax",
                    "name": "MiniMax",
                    "npm": "@ai-sdk/minimax",
                    "env": ["MINIMAX_API_KEY"],
                    "options": { "baseURL": "https://api.minimax.io/v1", "timeout": 300000 },
                    "models": { "MiniMax-M3": { "reasoning": true } }
                }
            }
        }"#;
        let cfg = parse(text).expect("parses despite unknown fields");
        assert_eq!(cfg.model.as_deref(), Some("minimax/MiniMax-M3"));
        let minimax = &cfg.provider.unwrap()["minimax"];
        assert_eq!(
            minimax.env.as_deref(),
            Some(&["MINIMAX_API_KEY".to_string()][..])
        );
        assert_eq!(
            minimax.options.as_ref().unwrap().base_url.as_deref(),
            Some("https://api.minimax.io/v1")
        );
    }

    #[test]
    fn splits_model_on_first_slash() {
        assert_eq!(
            split_model_ref("minimax/MiniMax-M3").unwrap(),
            ("minimax".to_string(), "MiniMax-M3".to_string())
        );
        assert_eq!(
            split_model_ref("openrouter/deepseek/deepseek-r1").unwrap(),
            ("openrouter".to_string(), "deepseek/deepseek-r1".to_string())
        );
        assert!(split_model_ref("just-a-model").is_err());
    }

    #[test]
    fn project_selection_wins_over_global() {
        let global = GlobalConfig {
            config: parse(
                r#"{ "model": "minimax/MiniMax-M3",
                     "provider": { "minimax": { "env": ["A", "B"],
                       "options": { "baseURL": "https://global.example" } } } }"#,
            )
            .unwrap(),
            dir: PathBuf::from("/unused"),
        };
        let selection = Selection {
            provider: Some("minimax".to_string()),
            model: Some("MiniMax-M2".to_string()),
            base_url: Some("https://project.example".to_string()),
            ..Default::default()
        };
        let (options, _) = resolve_options(Some(&global), &selection).unwrap();
        assert_eq!(options.provider, "minimax");
        assert_eq!(options.model, "MiniMax-M2");
        assert_eq!(options.base_url.as_deref(), Some("https://project.example"));
        assert_eq!(options.api_key_envs, vec!["A".to_string(), "B".to_string()]);
    }

    #[test]
    fn global_fills_when_project_absent() {
        let global = GlobalConfig {
            config: parse(
                r#"{ "model": "deepseek/deepseek-chat",
                     "provider": { "deepseek": { "env": ["DEEPSEEK_API_KEY"] } } }"#,
            )
            .unwrap(),
            dir: PathBuf::from("/unused"),
        };
        let (options, _) = resolve_options(Some(&global), &Selection::default()).unwrap();
        assert_eq!(options.provider, "deepseek");
        assert_eq!(options.model, "deepseek-chat");
        assert_eq!(options.api_key_envs, vec!["DEEPSEEK_API_KEY".to_string()]);
    }

    #[test]
    fn defaults_without_any_config() {
        let (options, skills) = resolve_options(None, &Selection::default()).unwrap();
        assert_eq!(options.provider, "minimax");
        assert_eq!(options.model, "MiniMax-M3");
        assert!(skills.is_empty());
    }

    #[test]
    fn rejects_disabled_and_unlisted_providers() {
        let disabled = GlobalConfig {
            config: parse(r#"{ "disabledProviders": ["openai"] }"#).unwrap(),
            dir: PathBuf::from("/unused"),
        };
        let selection = Selection {
            provider: Some("openai".to_string()),
            model: Some("gpt-5".to_string()),
            ..Default::default()
        };
        assert!(resolve_options(Some(&disabled), &selection).is_err());

        let enabled = GlobalConfig {
            config: parse(r#"{ "enabledProviders": ["anthropic"] }"#).unwrap(),
            dir: PathBuf::from("/unused"),
        };
        assert!(resolve_options(Some(&enabled), &selection).is_err());
    }

    #[test]
    fn custom_provider_via_api_field() {
        let global = GlobalConfig {
            config: parse(
                r#"{ "provider": { "work-proxy": { "api": "openai",
                     "env": ["WORK_LLM_KEY"], "options": { "baseURL": "https://llm.corp/v1" } } },
                     "model": "work-proxy/gpt-5" }"#,
            )
            .unwrap(),
            dir: PathBuf::from("/unused"),
        };
        let (options, _) = resolve_options(Some(&global), &Selection::default()).unwrap();
        assert_eq!(options.provider, "openai");
        assert_eq!(options.model, "gpt-5");
        assert_eq!(options.base_url.as_deref(), Some("https://llm.corp/v1"));
    }

    #[test]
    fn unknown_provider_is_rejected() {
        let selection = Selection {
            provider: Some("not-a-provider".to_string()),
            model: Some("whatever".to_string()),
            ..Default::default()
        };
        assert!(resolve_options(None, &selection).is_err());
    }

    #[test]
    fn instructions_load_relative_to_config_dir() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("rules.md"), "Never use unwrap.").unwrap();
        let global = GlobalConfig {
            config: parse(r#"{ "instructions": ["rules.md"] }"#).unwrap(),
            dir: dir.path().to_path_buf(),
        };
        let (_, skills) = resolve_options(Some(&global), &Selection::default()).unwrap();
        assert_eq!(skills.len(), 1);
        assert_eq!(skills[0].name, "rules");
        assert_eq!(skills[0].content, "Never use unwrap.");
    }

    #[test]
    fn partial_project_selection_is_an_error() {
        let selection = Selection {
            provider: Some("minimax".to_string()),
            model: None,
            ..Default::default()
        };
        assert!(resolve_options(None, &selection).is_err());
    }
}

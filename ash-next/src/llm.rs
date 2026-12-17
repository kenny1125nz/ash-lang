use crate::ast::LlmDecl;
use serde_json::{json, Value as JsonValue};
use std::collections::HashMap;
use std::fs;
use std::path::Path;

#[derive(Debug, Clone, Default)]
pub struct DotEnv {
    values: HashMap<String, String>,
}

impl DotEnv {
    pub fn load(base: Option<&Path>) -> Self {
        let mut env = Self::default();
        if let Ok(cwd) = std::env::current_dir() {
            env.merge_file(&cwd.join(".env"));
        }
        if let Some(base) = base {
            env.merge_file(&base.join(".env"));
        }
        env
    }

    fn merge_file(&mut self, path: &Path) {
        let Ok(raw) = fs::read_to_string(path) else {
            return;
        };
        for line in raw.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let line = line.strip_prefix("export ").unwrap_or(line).trim();
            let Some((key, value)) = line.split_once('=') else {
                continue;
            };
            let key = key.trim();
            if key.is_empty() {
                continue;
            }
            self.values
                .insert(key.to_string(), parse_dotenv_value(value.trim()));
        }
    }

    pub fn lookup(&self, key: &str) -> Option<String> {
        if let Ok(value) = std::env::var(key) {
            return Some(value);
        }
        self.values.get(key).cloned()
    }
}

fn parse_dotenv_value(raw: &str) -> String {
    if raw.len() >= 2 && raw.starts_with('"') && raw.ends_with('"') {
        let inner = &raw[1..raw.len() - 1];
        let mut out = String::new();
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next() {
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => out.push('\\'),
                }
            } else {
                out.push(ch);
            }
        }
        out
    } else if raw.len() >= 2 && raw.starts_with('\'') && raw.ends_with('\'') {
        raw[1..raw.len() - 1].to_string()
    } else {
        raw.split_once(" #")
            .map(|(value, _)| value)
            .unwrap_or(raw)
            .trim_end()
            .to_string()
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedLlm {
    pub provider: String,
    pub api: String,
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
    pub think: Option<String>,
}

#[derive(Debug, Clone)]
pub struct LlmError {
    pub kind: &'static str,
    pub reason: String,
}

impl LlmError {
    pub fn failed(reason: impl Into<String>) -> Self {
        Self {
            kind: "failed",
            reason: reason.into(),
        }
    }

    pub fn invalid(reason: impl Into<String>) -> Self {
        Self {
            kind: "invalid",
            reason: reason.into(),
        }
    }
}

pub fn env_prefix(provider: &str) -> String {
    provider
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() {
                ch.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect()
}

fn lookup_non_empty(env: &DotEnv, key: &str) -> Option<String> {
    env.lookup(key).and_then(|value| {
        let trimmed = value.trim().to_string();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed)
        }
    })
}

pub fn resolve_llm(
    decl: &LlmDecl,
    model_override: Option<&str>,
    think_override: Option<&str>,
    env: &DotEnv,
) -> Result<ResolvedLlm, LlmError> {
    if decl.provider.trim().is_empty() {
        return Err(LlmError::invalid(format!(
            "llm `{}` has no provider",
            decl.name
        )));
    }
    let prefix = env_prefix(&decl.provider);
    let api = lookup_non_empty(env, &format!("{prefix}_API"))
        .map(|value| value.to_ascii_lowercase())
        .unwrap_or_else(|| "openai-compatible".to_string());
    let base_url = lookup_non_empty(env, &format!("{prefix}_BASE_URL"))
        .or_else(|| lookup_non_empty(env, &format!("{prefix}_URL")))
        .ok_or_else(|| {
            LlmError::failed(format!(
                "missing `{prefix}_BASE_URL` (or `{prefix}_URL`) for provider `{}`",
                decl.provider
            ))
        })?;
    let api_key = lookup_non_empty(env, &format!("{prefix}_API_KEY"));
    let model = model_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| {
            decl.model
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(str::to_string)
        })
        .or_else(|| lookup_non_empty(env, &format!("{prefix}_MODEL")))
        .ok_or_else(|| {
            LlmError::failed(format!(
                "missing model for llm `{}`: set `model` or `{prefix}_MODEL`",
                decl.name
            ))
        })?;
    let think = think_override
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
        .or_else(|| decl.think.clone())
        .filter(|value| !value.trim().is_empty());

    Ok(ResolvedLlm {
        provider: decl.provider.clone(),
        api,
        base_url,
        api_key,
        model,
        think,
    })
}

pub fn complete(config: &ResolvedLlm, prompt: &str) -> Result<String, LlmError> {
    match config.api.as_str() {
        "openai-compatible" | "openai" => complete_openai(config, prompt),
        "anthropic" => complete_anthropic(config, prompt),
        other => Err(LlmError::invalid(format!(
            "unsupported llm api `{other}` for provider `{}`",
            config.provider
        ))),
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn complete_openai(config: &ResolvedLlm, prompt: &str) -> Result<String, LlmError> {
    let base = config.base_url.trim_end_matches('/');
    let url = if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{base}/chat/completions")
    };
    let mut body = json!({
        "model": config.model,
        "messages": [{"role": "user", "content": prompt}],
    });
    if let Some(think) = &config.think {
        if let Some(obj) = body.as_object_mut() {
            obj.insert(
                "reasoning_effort".to_string(),
                JsonValue::String(think.clone()),
            );
        }
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|err| LlmError::failed(format!("failed to create http client: {err}")))?;
    let mut request = client
        .post(&url)
        .header("content-type", "application/json")
        .json(&body);
    if let Some(key) = &config.api_key {
        request = request.bearer_auth(key);
    }
    let response = request
        .send()
        .map_err(|err| LlmError::failed(format!("llm request failed: {err}")))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|err| LlmError::failed(format!("failed to read llm response: {err}")))?;
    if !status.is_success() {
        return Err(LlmError::failed(format!(
            "llm request failed with HTTP {}: {}",
            status.as_u16(),
            tail_text(&text, 400)
        )));
    }
    let value: JsonValue = serde_json::from_str(&text).map_err(|err| {
        LlmError::invalid(format!("invalid JSON from llm provider: {err}"))
    })?;
    if let Some(content) = value
        .pointer("/choices/0/message/content")
        .or_else(|| value.pointer("/choices/0/text"))
    {
        if let Some(text) = content.as_str() {
            return Ok(text.to_string());
        }
        if let Some(parts) = content.as_array() {
            let mut out = String::new();
            for part in parts {
                if let Some(text) = part.get("text").and_then(|v| v.as_str()) {
                    out.push_str(text);
                } else if let Some(text) = part.as_str() {
                    out.push_str(text);
                }
            }
            if !out.is_empty() {
                return Ok(out);
            }
        }
    }
    Err(LlmError::invalid(
        "llm response did not contain message content",
    ))
}

#[cfg(not(target_arch = "wasm32"))]
fn complete_anthropic(config: &ResolvedLlm, prompt: &str) -> Result<String, LlmError> {
    let base = config.base_url.trim_end_matches('/');
    let url = if base.ends_with("/messages") {
        base.to_string()
    } else if base.ends_with("/v1") {
        format!("{base}/messages")
    } else {
        format!("{base}/v1/messages")
    };
    let mut max_tokens = 4096u64;
    if let Some(think) = &config.think {
        if let Some(budget) = anthropic_budget(think) {
            max_tokens = budget + 4096;
        }
    }
    let mut body = json!({
        "model": config.model,
        "max_tokens": max_tokens,
        "messages": [{"role": "user", "content": prompt}],
    });
    if let Some(think) = &config.think {
        if let Some(budget) = anthropic_budget(think) {
            if let Some(obj) = body.as_object_mut() {
                obj.insert(
                    "thinking".to_string(),
                    json!({"type": "enabled", "budget_tokens": budget}),
                );
            }
        }
    }
    let key = config.api_key.as_ref().ok_or_else(|| {
        LlmError::failed(format!(
            "missing `{}_API_KEY` for provider `{}`",
            env_prefix(&config.provider),
            config.provider
        ))
    })?;
    let client = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(120))
        .build()
        .map_err(|err| LlmError::failed(format!("failed to create http client: {err}")))?;
    let response = client
        .post(&url)
        .header("content-type", "application/json")
        .header("x-api-key", key)
        .header("anthropic-version", "2023-06-01")
        .json(&body)
        .send()
        .map_err(|err| LlmError::failed(format!("llm request failed: {err}")))?;
    let status = response.status();
    let text = response
        .text()
        .map_err(|err| LlmError::failed(format!("failed to read llm response: {err}")))?;
    if !status.is_success() {
        return Err(LlmError::failed(format!(
            "llm request failed with HTTP {}: {}",
            status.as_u16(),
            tail_text(&text, 400)
        )));
    }
    let value: JsonValue = serde_json::from_str(&text).map_err(|err| {
        LlmError::invalid(format!("invalid JSON from llm provider: {err}"))
    })?;
    if let Some(parts) = value.get("content").and_then(|v| v.as_array()) {
        let mut out = String::new();
        for part in parts {
            if part.get("type").and_then(|v| v.as_str()) == Some("text") {
                if let Some(text) = part.get("text").and_then(|v| v.as_str()) {
                    out.push_str(text);
                }
            }
        }
        if !out.is_empty() {
            return Ok(out);
        }
    }
    Err(LlmError::invalid(
        "llm response did not contain message content",
    ))
}

#[cfg(target_arch = "wasm32")]
fn complete_openai(_config: &ResolvedLlm, _prompt: &str) -> Result<String, LlmError> {
    Err(LlmError::failed("llm requests are not supported in wasm builds"))
}

#[cfg(target_arch = "wasm32")]
fn complete_anthropic(_config: &ResolvedLlm, _prompt: &str) -> Result<String, LlmError> {
    Err(LlmError::failed("llm requests are not supported in wasm builds"))
}

fn anthropic_budget(think: &str) -> Option<u64> {
    match think.trim().to_ascii_lowercase().as_str() {
        "low" | "minimal" => Some(1024),
        "medium" | "med" => Some(4096),
        "high" => Some(8192),
        "max" | "xhigh" => Some(16384),
        other => other.parse::<u64>().ok(),
    }
}

fn tail_text(text: &str, max: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() <= max {
        return text.to_string();
    }
    let start = chars.len() - max;
    format!("...{}", chars[start..].iter().collect::<String>())
}

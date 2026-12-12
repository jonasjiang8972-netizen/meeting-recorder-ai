//! LLM gateway (architecture PRD 4.5 / 7.4). The only outbound path for
//! meeting content. OpenAI-compatible chat completions with
//! `response_format = json_object` plus local validation, per-provider
//! concurrency limit, exponential backoff on 429/5xx, 120 s timeout,
//! and token / cost accounting.

use anyhow::{anyhow, bail, Result};
use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProviderCaps {
    /// Whether `response_format: {type: json_object}` is accepted.
    #[serde(default = "yes")]
    pub json_object: bool,
    /// Extra JSON merged into the request body to switch thinking off for refine
    /// (provider-specific, delivered via remote config).
    #[serde(default)]
    pub no_thinking_params: serde_json::Value,
    #[serde(default = "default_max_out")]
    pub max_output_tokens: u32,
    #[serde(default = "yes")]
    pub temperature_supported: bool,
    #[serde(default = "default_conc")]
    pub max_concurrency: usize,
    /// USD per 1M tokens, by model name: (input, output).
    #[serde(default)]
    pub prices: std::collections::HashMap<String, (f64, f64)>,
}

fn yes() -> bool {
    true
}
fn default_max_out() -> u32 {
    8192
}
fn default_conc() -> usize {
    4
}

impl Default for ProviderCaps {
    fn default() -> Self {
        Self {
            json_object: true,
            no_thinking_params: serde_json::Value::Null,
            max_output_tokens: default_max_out(),
            temperature_supported: true,
            max_concurrency: default_conc(),
            prices: Default::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ProviderConfig {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub refine_model: String,
    pub summary_model: String,
    #[serde(default)]
    pub caps: ProviderCaps,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Usage {
    pub tokens_in: u64,
    pub tokens_out: u64,
    pub cost_usd: f64,
}

impl std::ops::AddAssign for Usage {
    fn add_assign(&mut self, o: Self) {
        self.tokens_in += o.tokens_in;
        self.tokens_out += o.tokens_out;
        self.cost_usd += o.cost_usd;
    }
}

#[derive(Debug, Clone)]
pub struct ChatRequest {
    pub model: String,
    pub system: String,
    pub user: String,
    pub temperature: f32,
    pub disable_thinking: bool,
}

#[async_trait]
pub trait LlmClient: Send + Sync {
    /// Returns the raw JSON text produced by the model and usage.
    async fn chat_json(&self, req: &ChatRequest) -> Result<(String, Usage)>;
    fn provider_name(&self) -> String;
}

pub struct OpenAiCompatClient {
    pub cfg: ProviderConfig,
    api_key: String,
    http: reqwest::Client,
    sem: Arc<Semaphore>,
}

impl OpenAiCompatClient {
    pub fn new(cfg: ProviderConfig, api_key: String) -> Result<Self> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .https_only(!cfg.base_url.starts_with("http://localhost") && !cfg.base_url.starts_with("http://127.0.0.1"))
            .build()?;
        let sem = Arc::new(Semaphore::new(cfg.caps.max_concurrency.max(1)));
        Ok(Self { cfg, api_key, http, sem })
    }

    fn url(&self, path: &str) -> String {
        format!("{}/{}", self.cfg.base_url.trim_end_matches('/'), path.trim_start_matches('/'))
    }

    fn price(&self, model: &str, u: &mut Usage) {
        if let Some((pi, po)) = self.cfg.caps.prices.get(model) {
            u.cost_usd = (u.tokens_in as f64 * pi + u.tokens_out as f64 * po) / 1_000_000.0;
        }
    }

    /// F-30: connection test. Lists models when supported, otherwise sends a
    /// 1-token chat. Returns a human-readable result.
    pub async fn test_connection(&self) -> Result<String> {
        let r = self
            .http
            .get(self.url("models"))
            .bearer_auth(&self.api_key)
            .timeout(Duration::from_secs(5))
            .send()
            .await;
        match r {
            Ok(resp) if resp.status().is_success() => {
                let v: serde_json::Value = resp.json().await.unwrap_or_default();
                let n = v["data"].as_array().map(|a| a.len()).unwrap_or(0);
                Ok(format!("OK · {n} models"))
            }
            Ok(resp) => {
                let code = resp.status();
                let body = resp.text().await.unwrap_or_default();
                bail!("{}", explain_http_error(code.as_u16(), &body))
            }
            Err(e) if e.is_timeout() => bail!("timeout after 5 s: check base URL / network / proxy"),
            Err(e) => bail!("network error: {e}"),
        }
    }
}

pub fn explain_http_error(code: u16, body: &str) -> String {
    let hint = match code {
        401 | 403 => "API key invalid or lacks permission",
        404 => "base URL or model name is wrong",
        402 => "insufficient balance",
        429 => "rate limited or quota exceeded",
        500..=599 => "provider server error",
        _ => "request failed",
    };
    let snippet: String = body.chars().take(300).collect();
    format!("HTTP {code}: {hint}. {snippet}")
}

#[derive(Deserialize)]
struct ChatResp {
    choices: Vec<Choice>,
    #[serde(default)]
    usage: Option<RespUsage>,
}
#[derive(Deserialize)]
struct Choice {
    message: Msg,
}
#[derive(Deserialize)]
struct Msg {
    #[serde(default)]
    content: Option<String>,
}
#[derive(Deserialize)]
struct RespUsage {
    #[serde(default)]
    prompt_tokens: u64,
    #[serde(default)]
    completion_tokens: u64,
}

#[async_trait]
impl LlmClient for OpenAiCompatClient {
    async fn chat_json(&self, req: &ChatRequest) -> Result<(String, Usage)> {
        let _permit = self.sem.acquire().await?;
        let mut body = serde_json::json!({
            "model": req.model,
            "messages": [
                {"role": "system", "content": req.system},
                {"role": "user", "content": req.user},
            ],
            "max_tokens": self.cfg.caps.max_output_tokens,
        });
        if self.cfg.caps.json_object {
            body["response_format"] = serde_json::json!({"type": "json_object"});
        }
        if self.cfg.caps.temperature_supported {
            body["temperature"] = serde_json::json!(req.temperature);
        }
        if req.disable_thinking {
            if let serde_json::Value::Object(extra) = &self.cfg.caps.no_thinking_params {
                for (k, v) in extra {
                    body[k] = v.clone();
                }
            }
        }

        let mut delay = Duration::from_millis(1000);
        let mut last_err = anyhow!("no attempt");
        for attempt in 0..4 {
            if attempt > 0 {
                let jitter = rand::random::<u64>() % 300;
                tokio::time::sleep(delay + Duration::from_millis(jitter)).await;
                delay *= 2;
            }
            let resp = self
                .http
                .post(self.url("chat/completions"))
                .bearer_auth(&self.api_key)
                .json(&body)
                .send()
                .await;
            let resp = match resp {
                Ok(r) => r,
                Err(e) => {
                    last_err = anyhow!("network: {e}");
                    continue;
                }
            };
            let status = resp.status();
            if status.as_u16() == 429 || status.is_server_error() {
                last_err = anyhow!(explain_http_error(status.as_u16(), &resp.text().await.unwrap_or_default()));
                continue;
            }
            if !status.is_success() {
                bail!(explain_http_error(status.as_u16(), &resp.text().await.unwrap_or_default()));
            }
            let parsed: ChatResp = resp.json().await?;
            let content = parsed
                .choices
                .into_iter()
                .next()
                .and_then(|c| c.message.content)
                .ok_or_else(|| anyhow!("empty response"))?;
            let mut usage = Usage::default();
            if let Some(u) = parsed.usage {
                usage.tokens_in = u.prompt_tokens;
                usage.tokens_out = u.completion_tokens;
            }
            self.price(&req.model, &mut usage);
            return Ok((strip_code_fence(&content).to_string(), usage));
        }
        Err(last_err)
    }

    fn provider_name(&self) -> String {
        self.cfg.name.clone()
    }
}

/// Some models wrap JSON in ```json fences even in JSON mode.
pub fn strip_code_fence(s: &str) -> &str {
    let t = s.trim();
    if let Some(rest) = t.strip_prefix("```") {
        let rest = rest.trim_start_matches(|c: char| c.is_alphanumeric());
        return rest.trim_end().trim_end_matches("```").trim();
    }
    t
}

/// Calls the model and parses the result with `parse`. On a parse/schema
/// failure the error is sent back to the model once (PRD 4.5).
pub async fn chat_validated<T, F>(client: &dyn LlmClient, req: &ChatRequest, parse: F) -> Result<(T, Usage)>
where
    F: Fn(&str) -> Result<T>,
{
    let (raw, mut usage) = client.chat_json(req).await?;
    match parse(&raw) {
        Ok(v) => Ok((v, usage)),
        Err(e) => {
            let mut retry = req.clone();
            retry.user = format!(
                "{}\n\nYour previous answer was invalid: {e}. Previous answer:\n{raw}\nReturn corrected JSON only.",
                req.user
            );
            let (raw2, u2) = client.chat_json(&retry).await?;
            usage += u2;
            Ok((parse(&raw2)?, usage))
        }
    }
}

/// Built-in provider presets by region (product PRD 7). Remote config may override.
pub fn region_presets(region: &str) -> Vec<ProviderConfig> {
    let deepseek = ProviderConfig {
        id: "deepseek".into(),
        name: "DeepSeek".into(),
        base_url: "https://api.deepseek.com".into(),
        // Model names and prices per architecture PRD 7.4 / 9 (DeepSeek peak price);
        // overridable through remote config.
        refine_model: "deepseek-flash".into(),
        summary_model: "deepseek-v4-pro".into(),
        caps: ProviderCaps {
            max_concurrency: 4,
            no_thinking_params: serde_json::json!({"thinking": {"type": "disabled"}}),
            prices: [
                ("deepseek-flash".to_string(), (0.30, 1.20)),
                ("deepseek-v4-pro".to_string(), (1.32, 3.96)),
            ]
            .into_iter()
            .collect(),
            ..Default::default()
        },
    };
    let gemini = ProviderConfig {
        id: "gemini".into(),
        name: "Gemini".into(),
        base_url: "https://generativelanguage.googleapis.com/v1beta/openai".into(),
        refine_model: "gemini-2.5-flash".into(),
        summary_model: "gemini-2.5-pro".into(),
        caps: ProviderCaps {
            no_thinking_params: serde_json::json!({"reasoning_effort": "low"}),
            ..Default::default()
        },
    };
    let custom = ProviderConfig {
        id: "openai_compat".into(),
        name: "OpenAI-compatible".into(),
        base_url: "https://api.openai.com/v1".into(),
        refine_model: "".into(),
        summary_model: "".into(),
        caps: ProviderCaps::default(),
    };
    match region {
        "jp" => vec![gemini, custom, deepseek],
        _ => vec![deepseek, custom, gemini],
    }
}

#[cfg(test)]
pub mod mock {
    use super::*;
    use std::sync::Mutex;

    /// Returns canned responses in order; records requests.
    pub struct MockLlm {
        pub responses: Mutex<Vec<String>>,
        pub requests: Mutex<Vec<ChatRequest>>,
    }

    impl MockLlm {
        pub fn new(responses: Vec<&str>) -> Self {
            Self {
                responses: Mutex::new(responses.into_iter().rev().map(String::from).collect()),
                requests: Mutex::new(vec![]),
            }
        }
    }

    #[async_trait]
    impl LlmClient for MockLlm {
        async fn chat_json(&self, req: &ChatRequest) -> Result<(String, Usage)> {
            self.requests.lock().unwrap().push(req.clone());
            let r = self.responses.lock().unwrap().pop().ok_or_else(|| anyhow!("no more responses"))?;
            Ok((r, Usage { tokens_in: 100, tokens_out: 10, cost_usd: 0.0001 }))
        }
        fn provider_name(&self) -> String {
            "mock".into()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fences() {
        assert_eq!(strip_code_fence("```json\n{\"a\":1}\n```"), "{\"a\":1}");
        assert_eq!(strip_code_fence("{\"a\":1}"), "{\"a\":1}");
    }

    #[tokio::test]
    async fn retries_once_on_invalid_json() {
        let m = mock::MockLlm::new(vec!["not json", r#"{"ok":true}"#]);
        let req = ChatRequest { model: "x".into(), system: "s".into(), user: "u".into(), temperature: 0.0, disable_thinking: true };
        let (v, usage) = chat_validated(&m, &req, |s| Ok(serde_json::from_str::<serde_json::Value>(s)?)).await.unwrap();
        assert_eq!(v["ok"], true);
        assert_eq!(usage.tokens_in, 200);
        assert!(m.requests.lock().unwrap()[1].user.contains("invalid"));
    }
}

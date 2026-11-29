//! K2：把 ewfuse 的 LLM Providers 设置（api_url / model / key）映射成 octos 的 `LlmProvider`。
//!
//! 设计要点：
//! * 这里只接受**纯数据**（`ProviderSpec`），不依赖 gpui/settings —— 由 ewfuse 侧读取
//!   `LanguageModelSettings` + `CredentialsProvider` 后填充，再传进来；
//! * deepseek / openai / openrouter / 自定义端点 / 本地模型都走 OpenAI 兼容协议
//!   （octos 的 `OpenAIProvider` + `with_base_url`），这是 octos-llm 支持的统一入口；
//! * 没有 key / 未配置时退回 `StubProvider`（离线可用，便于测试与首次启动）。

use std::sync::Arc;

use async_trait::async_trait;
use eyre::Result;
use octos_core::Message;
use octos_llm::{ChatConfig, ChatResponse, LlmProvider, StopReason, TokenUsage, ToolSpec};

/// ewfuse 侧 provider 设置的纯数据投影。
#[derive(Clone, Debug, Default)]
pub struct ProviderSpec {
    /// ewfuse 的 provider id（`deepseek` / `openai` / `ollama` / `lmstudio` / `custom` …）。
    pub provider: String,
    /// 用户配置的 base URL（例如 `https://api.deepseek.com/v1`）。
    pub api_url: Option<String>,
    /// API key（keychain 或环境变量读出来的明文）；本地 provider 可为空。
    pub api_key: Option<String>,
    /// 选中的模型名（例如 `deepseek-chat`）。
    pub model: String,
    /// 可切换的模型清单（用于 ACP `session config options` 的模型下拉）。
    pub available_models: Vec<String>,
}

impl ProviderSpec {
    pub fn is_local(&self) -> bool {
        if matches!(
            self.provider.to_ascii_lowercase().as_str(),
            "ollama" | "lmstudio" | "llama.cpp" | "local"
        ) {
            return true;
        }
        // 自定义 openai_compatible provider 指向本机时，也视为本地模型（无需 API key）。
        let url = self.effective_api_url();
        is_loopback_url(&url)
    }

    /// base URL 缺省值（须与 ewfuse 设置页默认值一致，且必须是 OpenAI 兼容入口）。
    pub fn effective_api_url(&self) -> String {
        let provider = self.provider.to_ascii_lowercase();
        if let Some(url) = self.api_url.as_ref().filter(|url| !url.is_empty()) {
            return normalize_openai_base_url(&provider, url);
        }
        let url = match provider.as_str() {
            "deepseek" => "https://api.deepseek.com/v1",
            "openai" => "https://api.openai.com/v1",
            "open_router" => "https://openrouter.ai/api/v1",
            "ollama" => "http://127.0.0.1:11434/v1",
            "lmstudio" => "http://127.0.0.1:1234/v1",
            "llama.cpp" => "http://127.0.0.1:8080/v1",
            _ => "",
        };
        url.to_string()
    }
}

/// 把 ewfuse 里 provider 的原生 base URL 归一成 OpenAI 兼容入口。
///
/// ewfuse 的 Ollama / llama.cpp / LM Studio provider 用的是各自的原生 API：
/// * Ollama / llama.cpp：`http://host:port`（OpenAI 兼容入口在 `/v1`）
/// * LM Studio：`http://host:port/api/v0`（OpenAI 兼容入口在 `/v1`）
///
/// octos 走的是 `{base_url}/chat/completions`，所以必须归一。
pub fn normalize_openai_base_url(provider: &str, url: &str) -> String {
    let trimmed = url.trim_end_matches('/');
    match provider {
        "ollama" | "llama.cpp" => {
            if trimmed.ends_with("/v1") {
                trimmed.to_string()
            } else {
                format!("{trimmed}/v1")
            }
        }
        "lmstudio" => {
            if let Some(base) = trimmed.strip_suffix("/api/v0") {
                format!("{base}/v1")
            } else if trimmed.ends_with("/v1") {
                trimmed.to_string()
            } else {
                format!("{trimmed}/v1")
            }
        }
        _ => trimmed.to_string(),
    }
}

fn is_loopback_url(url: &str) -> bool {
    let rest = url.split_once("://").map(|(_, rest)| rest).unwrap_or(url);
    let host = rest.split(['/', ':']).next().unwrap_or("");
    matches!(host, "localhost" | "127.0.0.1" | "[::1]" | "0.0.0.0")
}

/// 离线/未配置时使用的 provider：固定返回一段文本，便于在没有网络与 key 的环境里跑通链路。
pub struct StubProvider {
    reply: String,
    model: String,
    delay: Option<std::time::Duration>,
}

impl StubProvider {
    pub fn new(reply: impl Into<String>) -> Self {
        Self {
            reply: reply.into(),
            model: "stub".to_string(),
            delay: None,
        }
    }

    /// 延迟回复（测试取消/超时用）。
    pub fn with_delay(mut self, delay: std::time::Duration) -> Self {
        self.delay = Some(delay);
        self
    }
}

#[async_trait]
impl LlmProvider for StubProvider {
    async fn chat(
        &self,
        _messages: &[Message],
        _tools: &[ToolSpec],
        _config: &ChatConfig,
    ) -> Result<ChatResponse> {
        if let Some(delay) = self.delay {
            tokio::time::sleep(delay).await;
        }
        Ok(ChatResponse {
            content: Some(self.reply.clone()),
            reasoning_content: None,
            tool_calls: Vec::new(),
            stop_reason: StopReason::EndTurn,
            usage: TokenUsage::default(),
            provider_index: None,
        })
    }

    fn model_id(&self) -> &str {
        &self.model
    }

    fn provider_name(&self) -> &str {
        "stub"
    }
}

/// 构造 octos 可用的 provider。返回值实现 `Send + Sync`，可直接注入 `Agent`。
pub fn build_provider(spec: &ProviderSpec) -> Arc<dyn LlmProvider> {
    if spec.model.is_empty() {
        return Arc::new(StubProvider::new(
            "（未配置模型：请在 ewfuse 设置 → AI → LLM Providers 里选择模型）",
        ));
    }

    let api_url = spec.effective_api_url();
    let api_key = spec.api_key.clone().unwrap_or_default();

    if api_key.is_empty() && !spec.is_local() {
        return Arc::new(StubProvider::new(format!(
            "（未配置 {} 的 API key：请在 ewfuse 设置 → AI → LLM Providers 里填写）",
            spec.provider
        )));
    }

    let provider = octos_llm::openai::OpenAIProvider::new(api_key, spec.model.clone());
    let provider = if api_url.is_empty() {
        provider
    } else {
        provider.with_base_url(api_url)
    };
    Arc::new(provider)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_default_deepseek_base_url() {
        let spec = ProviderSpec {
            provider: "deepseek".into(),
            api_url: None,
            api_key: Some("sk-test".into()),
            model: "deepseek-chat".into(),
            available_models: vec!["deepseek-chat".into()],
        };
        assert_eq!(spec.effective_api_url(), "https://api.deepseek.com/v1");
    }

    #[test]
    fn should_fall_back_to_stub_without_model() {
        let spec = ProviderSpec::default();
        let provider = build_provider(&spec);
        assert_eq!(provider.provider_name(), "stub");
        assert!(provider.model_id() == "stub");
    }

    #[test]
    fn should_use_stub_when_key_missing_for_cloud_provider() {
        let spec = ProviderSpec {
            provider: "deepseek".into(),
            api_url: None,
            api_key: None,
            model: "deepseek-chat".into(),
            available_models: vec!["deepseek-chat".into()],
        };
        let provider = build_provider(&spec);
        assert_eq!(provider.provider_name(), "stub");
    }

    #[test]
    fn should_build_openai_compatible_provider_for_deepseek() {
        let spec = ProviderSpec {
            provider: "deepseek".into(),
            api_url: None,
            api_key: Some("sk-test".into()),
            model: "deepseek-chat".into(),
            available_models: vec!["deepseek-chat".into()],
        };
        let provider = build_provider(&spec);
        assert!(provider.provider_name().starts_with("openai"));
        assert_eq!(provider.model_id(), "deepseek-chat");
    }
}

/// 测试用 provider：第一次 chat 返回一个 `echo` 工具调用，第二次返回 `done`。
pub struct ToolCallingStubProvider {
    called: std::sync::atomic::AtomicBool,
}

impl ToolCallingStubProvider {
    pub fn new() -> Self {
        Self {
            called: std::sync::atomic::AtomicBool::new(false),
        }
    }
}

impl Default for ToolCallingStubProvider {
    fn default() -> Self {
        Self::new()
    }
}

#[async_trait]
impl LlmProvider for ToolCallingStubProvider {
    async fn chat(
        &self,
        _messages: &[Message],
        _tools: &[ToolSpec],
        _config: &ChatConfig,
    ) -> Result<ChatResponse> {
        use std::sync::atomic::Ordering;
        if !self.called.swap(true, Ordering::SeqCst) {
            Ok(ChatResponse {
                content: None,
                reasoning_content: None,
                tool_calls: vec![octos_core::ToolCall {
                    id: "call-1".to_string(),
                    name: "echo".to_string(),
                    arguments: serde_json::json!({ "text": "hi" }),
                    metadata: None,
                }],
                stop_reason: StopReason::ToolUse,
                usage: TokenUsage::default(),
                provider_index: None,
            })
        } else {
            Ok(ChatResponse {
                content: Some("done".to_string()),
                reasoning_content: None,
                tool_calls: Vec::new(),
                stop_reason: StopReason::EndTurn,
                usage: TokenUsage::default(),
                provider_index: None,
            })
        }
    }

    fn model_id(&self) -> &str {
        "tool-stub"
    }

    fn provider_name(&self) -> &str {
        "tool-stub"
    }
}
/// 测试用 provider：直接返回错误（验证错误能显示到面板）。
pub struct FailingStubProvider;

#[async_trait]
impl LlmProvider for FailingStubProvider {
    async fn chat(
        &self,
        _messages: &[Message],
        _tools: &[ToolSpec],
        _config: &ChatConfig,
    ) -> Result<ChatResponse> {
        Err(eyre::eyre!("boom: no credentials"))
    }

    fn model_id(&self) -> &str {
        "failing-stub"
    }

    fn provider_name(&self) -> &str {
        "failing-stub"
    }
}

#[cfg(test)]
mod url_normalization_tests {
    use super::*;

    #[test]
    fn should_append_v1_for_ollama_and_llama_cpp() {
        assert_eq!(
            normalize_openai_base_url("ollama", "http://localhost:11434"),
            "http://localhost:11434/v1"
        );
        assert_eq!(
            normalize_openai_base_url("llama.cpp", "http://localhost:8080"),
            "http://localhost:8080/v1"
        );
        assert_eq!(
            normalize_openai_base_url("ollama", "http://localhost:11434/v1"),
            "http://localhost:11434/v1"
        );
    }

    #[test]
    fn should_map_lmstudio_native_api_to_openai_path() {
        assert_eq!(
            normalize_openai_base_url("lmstudio", "http://localhost:1234/api/v0"),
            "http://localhost:1234/v1"
        );
        assert_eq!(
            normalize_openai_base_url("lmstudio", "http://localhost:1234"),
            "http://localhost:1234/v1"
        );
    }

    #[test]
    fn should_treat_custom_loopback_provider_as_local() {
        let spec = ProviderSpec {
            provider: "my-local".into(),
            api_url: Some("http://127.0.0.1:8000/v1".into()),
            api_key: None,
            ..ProviderSpec::default()
        };
        assert!(spec.is_local());
    }
}

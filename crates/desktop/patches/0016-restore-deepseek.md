# 0016：恢复 DeepSeek provider（用户反馈"Agent 里设置不了 DeepSeek"）

## 现象

用户在 ewfuse 的 Agent 面板里找不到/选不到 DeepSeek。

## 根因（两个叠加）

1. **注册被我们自己的裁剪关掉了**：补丁 0007 把 `register_language_model_providers()` 里的云 provider 全注释了，
   DeepSeek 也在其中 → provider 根本不存在，模型选择器自然不会列出它。
2. **即使注册，也没有可用模型**：`assets/settings/default.json` 的 `language_models.deepseek` 只有 `api_url`，
   没有 `available_models`；而 `DeepSeekLanguageModelProvider::provided_models()` 直接遍历
   `settings.available_models` → 空列表 → 下拉里没有任何 DeepSeek 模型。

3. 附带问题：设置页搜索找不到 —— "LLM Providers" 子页的 `search_aliases` 里没有 `deepseek`，搜 "deepseek" 显示 No Results。

## 改动

| 文件 | 改动 |
| --- | --- |
| `crates/language_models/src/language_models.rs` | 解除 DeepSeek 注册块的注释（其余云 provider 仍保持注释）；`register_language_model_providers()` 末尾加 `EWFUSE_DUMP_PROVIDERS=1` 时的 provider 列表落盘（日志是缓冲的，强杀会丢） |
| `assets/settings/default.json` | `language_models.deepseek.available_models` 默认给 `deepseek-chat`、`deepseek-reasoner`（max_tokens 131072） |
| `crates/settings_ui/src/page_data.rs` | "LLM Providers" 的 `search_aliases` 增加 `deepseek`、`deepseek-r1` |

## 验证

- `cargo build -p ewfuse` 通过；
- 以 `EWFUSE_DUMP_PROVIDERS=1` 启动，`%TEMP%\ewfuse-providers.txt` 内容为
  `copilot_chat` / `deepseek` / `llama.cpp` / `lmstudio` / `ollama` —— **deepseek 已在注册表里**；
- 设置窗口搜索 "deepseek" 现在命中 `AI → LLM Providers`（截图 `docs/p4-10-deepseek-settings.png`）；
- `default.json` 含新增模型且应用能正常启动（解析通过，无 panic）。

## 用户侧配置方式

1. **API key**（二选一）：
   - 环境变量 `DEEPSEEK_API_KEY`（启动前设置）；
   - 或 Settings → AI → LLM Providers → DeepSeek → 粘贴 key（存进系统凭据存储）。
2. 然后在 **Agent 面板的模型选择器**里选 `DeepSeek Chat` / `DeepSeek Reasoner`。
3. 自定义模型可写进 `settings.json`：
   ```json
   { "language_models": { "deepseek": { "available_models": [ { "name": "deepseek-chat", "max_tokens": 131072 } ] } } }
   ```

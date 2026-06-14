/**
 * SuperTranslator - 翻译引擎模块
 *
 * 使用 OpenAI-compatible 聊天补全接口调用国内模型。
 * 自动检测中英方向并构建相应 prompt。
 */
use crate::settings::{load_settings, ModelConfig, DEFAULT_MODEL_ID};
use serde::{Deserialize, Serialize};

// ===== 数据结构 =====

/// 翻译结果：返回给前端的统一结构
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TranslateResult {
    pub text: String,
    pub source: String,
    pub success: bool,
    pub error: Option<String>,
}

// ===== OpenAI-compatible API 相关数据结构 =====

#[derive(Debug, Serialize)]
struct ChatMessage {
    role: String,
    content: String,
}

#[derive(Debug, Serialize)]
struct ChatCompletionRequest {
    model: String,
    messages: Vec<ChatMessage>,
    temperature: f64,
    max_tokens: u32,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionChoice {
    message: ChatMessageContent,
}

#[derive(Debug, Deserialize)]
struct ChatMessageContent {
    content: String,
}

#[derive(Debug, Deserialize)]
struct ChatCompletionResponse {
    choices: Vec<ChatCompletionChoice>,
}

// ===== 翻译 Prompt 构建 =====

/// 根据源语言构建自然语言翻译指令
fn build_prompt(text: &str) -> String {
    let is_chinese = text.chars().any(|c| c as u32 > 0x4E00);
    if is_chinese {
        format!("请将以下中文翻译成地道的英文：{}", text)
    } else {
        format!("请将以下英文翻译成地道的中文：{}", text)
    }
}

// ===== API Key 与 URL 处理 =====

fn load_deepseek_fallback_key() -> String {
    std::env::var("DEEPSEEK_API_KEY").unwrap_or_else(|_| {
        let exe_dir = std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.to_path_buf()));
        let mut paths = vec![
            "../.env".to_string(),
            "../../.env".to_string(),
            "../../../.env".to_string(),
        ];
        if let Some(ref dir) = exe_dir {
            paths.push(dir.join(".env").to_string_lossy().to_string());
            paths.push(dir.join("../.env").to_string_lossy().to_string());
            paths.push(dir.join("../../.env").to_string_lossy().to_string());
            paths.push(dir.join("../../../.env").to_string_lossy().to_string());
        }
        for p in &paths {
            if let Ok(c) = std::fs::read_to_string(p) {
                if let Some(l) = c.lines().find(|l| l.starts_with("deepseek_api_key=")) {
                    let k = l
                        .trim_start_matches("deepseek_api_key=")
                        .trim_matches('"')
                        .to_string();
                    if !k.is_empty() {
                        return k;
                    }
                }
            }
        }
        String::new()
    })
}

fn resolve_api_key(model: &ModelConfig) -> Result<String, String> {
    if !model.api_key.trim().is_empty() {
        return Ok(model.api_key.trim().to_string());
    }

    if model.id == DEFAULT_MODEL_ID {
        let fallback_key = load_deepseek_fallback_key();
        if !fallback_key.is_empty() {
            return Ok(fallback_key);
        }
        return Err("DeepSeek API Key 未配置，请在设置中填写或配置 DEEPSEEK_API_KEY".to_string());
    }

    Err(format!("{} API Key 未配置，请在设置中填写", model.name))
}

fn chat_completions_url(base_url: &str) -> String {
    let base = base_url.trim().trim_end_matches('/');
    if base.ends_with("/chat/completions") {
        base.to_string()
    } else {
        format!("{}/chat/completions", base)
    }
}

// ===== Tauri 命令 =====

/// 使用当前选中的 OpenAI-compatible 模型翻译
#[tauri::command]
pub async fn translate_cloud(
    app: tauri::AppHandle,
    text: String,
    model_id: Option<String>,
) -> Result<TranslateResult, String> {
    let settings = load_settings(&app);
    let selected_model_id = model_id
        .filter(|id| !id.trim().is_empty())
        .unwrap_or_else(|| settings.selected_model_id.clone());

    let model = settings
        .models
        .iter()
        .find(|m| m.id == selected_model_id)
        .or_else(|| settings.models.iter().find(|m| m.id == DEFAULT_MODEL_ID))
        .cloned()
        .ok_or_else(|| "未找到可用模型配置".to_string())?;

    let api_key = resolve_api_key(&model)?;
    let prompt = build_prompt(&text);

    let client = reqwest::Client::new();
    let request_body = ChatCompletionRequest {
        model: model.model.clone(),
        messages: vec![
            ChatMessage {
                role: "system".to_string(),
                content: "你是一个专业的中英翻译助手。请直接输出翻译结果，不要添加任何解释、注释。翻译要准确、地道、自然。".to_string(),
            },
            ChatMessage {
                role: "user".to_string(),
                content: prompt,
            },
        ],
        temperature: 0.3,
        max_tokens: 4096,
    };

    let response = client
        .post(chat_completions_url(&model.base_url))
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&request_body)
        .timeout(std::time::Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| format!("云端翻译请求失败: {}", e))?;

    if !response.status().is_success() {
        let status = response.status();
        let body = response.text().await.unwrap_or_default();
        let message = if body.trim().is_empty() {
            format!("{} 请求失败: HTTP {}", model.name, status)
        } else {
            format!("{} 请求失败: HTTP {} - {}", model.name, status, body)
        };
        return Err(message);
    }

    let data = response
        .json::<ChatCompletionResponse>()
        .await
        .map_err(|e| format!("{} 响应解析失败: {}", model.name, e))?;

    if let Some(choice) = data.choices.first() {
        Ok(TranslateResult {
            text: choice.message.content.trim().to_string(),
            source: model.name,
            success: true,
            error: None,
        })
    } else {
        Err(format!("{} 返回了空结果", model.name))
    }
}

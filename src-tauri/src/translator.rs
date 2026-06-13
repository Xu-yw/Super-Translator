/**
 * SuperTranslator - 翻译引擎模块
 *
 * 实现本地 Ollama 翻译（HY-MT1.5）和云端 DeepSeek API 翻译，
 * 以及混合调度逻辑：本地优先，本地不可用时自动兜底到云端。
 */
use serde::{Deserialize, Serialize};

// ===== 数据结构 =====

/// 翻译结果：返回给前端的统一结构
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct TranslateResult {
    /// 翻译后的文本
    pub text: String,
    /// 翻译来源："local" 或 "cloud"
    pub source: String,
    /// 是否成功
    pub success: bool,
    /// 错误信息（仅在失败时）
    pub error: Option<String>,
}

// ===== Ollama API 相关数据结构 =====

#[derive(Debug, Serialize)]
struct OllamaRequest {
    model: String,
    prompt: String,
    stream: bool,
}

#[derive(Debug, Deserialize)]
struct OllamaResponse {
    response: String,
}

/// 检查 Ollama 服务状态
#[derive(Debug, Serialize, Deserialize)]
pub struct OllamaStatus {
    pub available: bool,
    pub model_ready: bool,
}

// ===== DeepSeek API 相关数据结构 =====

#[derive(Debug, Serialize)]
struct DeepSeekMessage {
    role: String,
    content: String,
}

#[derive(Debug, Serialize)]
struct DeepSeekRequest {
    model: String,
    messages: Vec<DeepSeekMessage>,
    temperature: f64,
    max_tokens: u32,
}

#[derive(Debug, Deserialize)]
struct DeepSeekChoice {
    message: DeepSeekMessageContent,
}

#[derive(Debug, Deserialize)]
struct DeepSeekMessageContent {
    content: String,
}

#[derive(Debug, Deserialize)]
struct DeepSeekResponse {
    choices: Vec<DeepSeekChoice>,
}

// ===== 翻译逻辑 =====

/// 构建翻译 prompt：根据源语言自动选择翻译方向
fn build_translation_prompt(text: &str) -> String {
    let is_chinese = text.chars().any(|c| c as u32 > 0x4E00);
    let line_count = text.lines().count();

    if is_chinese {
        // 中文 → 英文
        if line_count > 1 {
            format!(
                "请将以下中文文本翻译成地道的英文，保留原文的段落结构和格式：\n\n{}",
                text
            )
        } else {
            format!("请将以下中文翻译成地道的英文：{}", text)
        }
    } else {
        // 英文 → 中文
        if line_count > 1 {
            format!(
                "请将以下英文文本翻译成地道的中文，保留原文的段落结构和格式：\n\n{}",
                text
            )
        } else {
            format!("请将以下英文翻译成地道的中文：{}", text)
        }
    }
}

/// 检测文本是否主要为中文
fn is_primarily_chinese(text: &str) -> bool {
    let total_chars: usize = text.chars().filter(|c| c.is_alphabetic() || (*c as u32) > 0x2000).count();
    if total_chars == 0 {
        return false;
    }
    let chinese_chars: usize = text.chars().filter(|c| (*c as u32) > 0x4E00).count();
    chinese_chars as f64 / total_chars as f64 > 0.3
}

// ===== Tauri 命令 =====

/// 使用本地 Ollama 模型翻译
#[tauri::command]
pub async fn translate_local(text: String) -> Result<TranslateResult, String> {
    let prompt = build_translation_prompt(&text);

    let client = reqwest::Client::new();
    let request_body = OllamaRequest {
        model: "ali6parmak/hy-mt1.5:1.8b".to_string(),
        prompt,
        stream: false,
    };

    match client
        .post("http://localhost:11434/api/generate")
        .json(&request_body)
        .timeout(std::time::Duration::from_secs(10))
        .send()
        .await
    {
        Ok(response) => {
            if let Ok(data) = response.json::<OllamaResponse>().await {
                Ok(TranslateResult {
                    text: data.response.trim().to_string(),
                    source: "local".to_string(),
                    success: true,
                    error: None,
                })
            } else {
                Err("Ollama 响应解析失败".to_string())
            }
        }
        Err(e) => {
            if e.is_timeout() {
                Err("本地模型响应超时".to_string())
            } else if e.is_connect() {
                Err("Ollama 服务未运行".to_string())
            } else {
                Err(format!("本地翻译失败: {}", e))
            }
        }
    }
}

/// 使用云端 DeepSeek API 翻译
#[tauri::command]
pub async fn translate_cloud(text: String) -> Result<TranslateResult, String> {
    // 从环境变量读取 API Key
    let api_key = std::env::var("DEEPSEEK_API_KEY")
        .unwrap_or_else(|_| {
            // 尝试从 .env 文件读取（开发模式）
            std::fs::read_to_string("../.env")
                .unwrap_or_default()
                .lines()
                .find(|line| line.starts_with("deepseek_api_key="))
                .map(|line| {
                    line.trim_start_matches("deepseek_api_key=")
                        .trim_matches('"')
                        .to_string()
                })
                .unwrap_or_default()
        });

    if api_key.is_empty() {
        return Err("DeepSeek API Key 未配置".to_string());
    }

    let prompt = build_translation_prompt(&text);

    let client = reqwest::Client::new();
    let request_body = DeepSeekRequest {
        model: "deepseek-chat".to_string(),
        messages: vec![
            DeepSeekMessage {
                role: "system".to_string(),
                content: "你是一个专业的中英翻译助手。请直接输出翻译结果，不要添加任何解释、注释或额外信息。翻译要准确、地道、自然。如果输入是中文，翻译成英文；如果输入是英文，翻译成中文。".to_string(),
            },
            DeepSeekMessage {
                role: "user".to_string(),
                content: prompt,
            },
        ],
        temperature: 0.3,
        max_tokens: 4096,
    };

    match client
        .post("https://api.deepseek.com/v1/chat/completions")
        .header("Authorization", format!("Bearer {}", api_key))
        .header("Content-Type", "application/json")
        .json(&request_body)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
    {
        Ok(response) => {
            if let Ok(data) = response.json::<DeepSeekResponse>().await {
                if let Some(choice) = data.choices.first() {
                    Ok(TranslateResult {
                        text: choice.message.content.trim().to_string(),
                        source: "cloud".to_string(),
                        success: true,
                        error: None,
                    })
                } else {
                    Err("DeepSeek 返回了空结果".to_string())
                }
            } else {
                Err("DeepSeek 响应解析失败".to_string())
            }
        }
        Err(e) => Err(format!("云端翻译请求失败: {}", e)),
    }
}

/// 检查 Ollama 服务状态
#[tauri::command]
pub async fn check_ollama_status() -> Result<OllamaStatus, String> {
    let client = reqwest::Client::new();

    // 检查 Ollama 服务是否在运行
    match client
        .get("http://localhost:11434/api/tags")
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await
    {
        Ok(response) => {
            let available = response.status().is_success();
            let model_ready = if available {
                // 检查模型是否已下载
                if let Ok(body) = response.text().await {
                    body.contains("hy-mt1.5") || body.contains("hy-mt")
                } else {
                    false
                }
            } else {
                false
            };
            Ok(OllamaStatus {
                available,
                model_ready,
            })
        }
        Err(_) => Ok(OllamaStatus {
            available: false,
            model_ready: false,
        }),
    }
}

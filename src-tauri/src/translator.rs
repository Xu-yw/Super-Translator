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
    pub text: String,
    pub source: String,
    pub success: bool,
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

/// Ollama 服务状态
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

// ===== 翻译 Prompt 构建 =====

/// 根据源语言和引擎类型构建翻译 prompt
fn build_prompt(text: &str, is_local: bool) -> String {
    let is_chinese = text.chars().any(|c| c as u32 > 0x4E00);

    if is_local {
        // HY-MT1.5 简洁格式：直接用语言标签
        if is_chinese {
            format!("Chinese: {}\nEnglish:", text)
        } else {
            format!("English: {}\nChinese:", text)
        }
    } else {
        // DeepSeek/云端：自然语言指令
        if is_chinese {
            format!("请将以下中文翻译成地道的英文：{}", text)
        } else {
            format!("请将以下英文翻译成地道的中文：{}", text)
        }
    }
}

// ===== Tauri 命令 =====

/// 使用本地 Ollama 模型翻译
#[tauri::command]
pub async fn translate_local(text: String) -> Result<TranslateResult, String> {
    let prompt = build_prompt(&text, true);

    let client = reqwest::Client::new();
    let request_body = OllamaRequest {
        model: "MedAIBase/Tencent-HY-MT1.5:1.8b".to_string(),
        prompt,
        stream: false,
    };

    match client
        .post("http://localhost:11434/api/generate")
        .json(&request_body)
        .timeout(std::time::Duration::from_secs(15))
        .send()
        .await
    {
        Ok(response) => match response.json::<OllamaResponse>().await {
            Ok(data) => {
                let translated = data.response.trim().to_string();
                if translated.is_empty() {
                    Err("本地模型返回了空结果".to_string())
                } else {
                    Ok(TranslateResult {
                        text: translated,
                        source: "local".to_string(),
                        success: true,
                        error: None,
                    })
                }
            }
            Err(e) => Err(format!("Ollama 响应解析失败: {}", e)),
        },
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
    let api_key = std::env::var("DEEPSEEK_API_KEY")
        .unwrap_or_else(|_| {
            let exe_dir = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()));
            let mut paths = vec!["../.env".to_string(), "../../.env".to_string(), "../../../.env".to_string()];
            if let Some(ref dir) = exe_dir {
                paths.push(dir.join(".env").to_string_lossy().to_string());
                paths.push(dir.join("../.env").to_string_lossy().to_string());
                paths.push(dir.join("../../.env").to_string_lossy().to_string());
                paths.push(dir.join("../../../.env").to_string_lossy().to_string());
            }
            for p in &paths {
                if let Ok(c) = std::fs::read_to_string(p) {
                    if let Some(l) = c.lines().find(|l| l.starts_with("deepseek_api_key=")) {
                        let k = l.trim_start_matches("deepseek_api_key=").trim_matches('"').to_string();
                        if !k.is_empty() { return k; }
                    }
                }
            }
            String::new()
        });

    if api_key.is_empty() {
        return Err("DeepSeek API Key 未配置".to_string());
    }

    let prompt = build_prompt(&text, false);

    let client = reqwest::Client::new();
    let request_body = DeepSeekRequest {
        model: "deepseek-chat".to_string(),
        messages: vec![
            DeepSeekMessage {
                role: "system".to_string(),
                content: "你是一个专业的中英翻译助手。请直接输出翻译结果，不要添加任何解释、注释。翻译要准确、地道、自然。".to_string(),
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
        Ok(response) => match response.json::<DeepSeekResponse>().await {
            Ok(data) => {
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
            }
            Err(e) => Err(format!("DeepSeek 响应解析失败: {}", e)),
        },
        Err(e) => Err(format!("云端翻译请求失败: {}", e)),
    }
}

/// 检查 Ollama 服务状态和模型就绪情况
#[tauri::command]
pub async fn check_ollama_status() -> Result<OllamaStatus, String> {
    let client = reqwest::Client::new();

    match client
        .get("http://localhost:11434/api/tags")
        .timeout(std::time::Duration::from_secs(3))
        .send()
        .await
    {
        Ok(response) => {
            let available = response.status().is_success();
            let model_ready = if available {
                response
                    .text()
                    .await
                    .map(|body| body.to_lowercase().contains("hy-mt1.5") || body.to_lowercase().contains("hy-mt"))
                    .unwrap_or(false)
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

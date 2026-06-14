/**
 * SuperTranslator - 应用设置模块
 *
 * 负责：模型配置结构、默认 DeepSeek 配置、settings.json 读写。
 * 第一版使用本机 JSON 文件保存配置，避免引入额外依赖。
 */
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use tauri::Manager;

pub const DEFAULT_MODEL_ID: &str = "deepseek-default";

/// 一个 OpenAI-compatible 翻译模型配置
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct ModelConfig {
    pub id: String,
    pub name: String,
    pub base_url: String,
    pub api_key: String,
    pub model: String,
}

/// 应用设置：当前选中模型与模型列表
#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct AppSettings {
    pub selected_model_id: String,
    pub models: Vec<ModelConfig>,
}

/// 返回内置默认 DeepSeek 配置
pub fn default_model() -> ModelConfig {
    ModelConfig {
        id: DEFAULT_MODEL_ID.to_string(),
        name: "DeepSeek Cloud".to_string(),
        base_url: "https://api.deepseek.com/v1".to_string(),
        api_key: String::new(),
        model: "deepseek-v4-flash".to_string(),
    }
}

/// 返回默认设置
pub fn default_settings() -> AppSettings {
    AppSettings {
        selected_model_id: DEFAULT_MODEL_ID.to_string(),
        models: vec![default_model()],
    }
}

fn settings_path(app: &tauri::AppHandle) -> Result<PathBuf, String> {
    let dir = app
        .path()
        .app_config_dir()
        .map_err(|e| format!("获取配置目录失败: {}", e))?;
    std::fs::create_dir_all(&dir).map_err(|e| format!("创建配置目录失败: {}", e))?;
    Ok(dir.join("settings.json"))
}

/// 从本机配置文件读取设置；不存在或损坏时回退默认设置
pub fn load_settings(app: &tauri::AppHandle) -> AppSettings {
    let Ok(path) = settings_path(app) else {
        return default_settings();
    };

    let Ok(content) = std::fs::read_to_string(path) else {
        return default_settings();
    };

    match serde_json::from_str::<AppSettings>(&content) {
        Ok(settings) => sanitize_settings(settings),
        Err(_) => default_settings(),
    }
}

/// 写入设置文件
pub fn store_settings(app: &tauri::AppHandle, settings: AppSettings) -> Result<AppSettings, String> {
    let settings = sanitize_settings(settings);
    let path = settings_path(app)?;
    let content = serde_json::to_string_pretty(&settings)
        .map_err(|e| format!("序列化设置失败: {}", e))?;
    std::fs::write(path, content).map_err(|e| format!("保存设置失败: {}", e))?;
    Ok(settings)
}

/// 清理设置，确保默认模型存在且 selected_model_id 有效
pub fn sanitize_settings(mut settings: AppSettings) -> AppSettings {
    settings.models.retain(|m| {
        !m.id.trim().is_empty()
            && !m.name.trim().is_empty()
            && !m.base_url.trim().is_empty()
            && !m.model.trim().is_empty()
    });

    if !settings.models.iter().any(|m| m.id == DEFAULT_MODEL_ID) {
        settings.models.insert(0, default_model());
    }

    for model in &mut settings.models {
        model.id = model.id.trim().to_string();
        model.name = model.name.trim().to_string();
        model.base_url = model.base_url.trim().trim_end_matches('/').to_string();
        model.model = model.model.trim().to_string();
        model.api_key = model.api_key.trim().to_string();
    }

    let selected_exists = settings
        .models
        .iter()
        .any(|m| m.id == settings.selected_model_id);
    if !selected_exists {
        settings.selected_model_id = DEFAULT_MODEL_ID.to_string();
    }

    settings
}

/// 读取设置：前端设置页和模型下拉使用
#[tauri::command]
pub fn get_settings(app: tauri::AppHandle) -> Result<AppSettings, String> {
    Ok(load_settings(&app))
}

/// 保存设置：由设置页提交
#[tauri::command]
pub fn save_settings(app: tauri::AppHandle, settings: AppSettings) -> Result<AppSettings, String> {
    store_settings(&app, settings)
}

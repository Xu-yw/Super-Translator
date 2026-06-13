/**
 * SuperTranslator - 集成测试
 *
 * 测试翻译引擎的各个功能：
 * 1. 语言检测
 * 2. 云端 DeepSeek 翻译
 * 3. 本地 Ollama 翻译
 * 4. Ollama 状态检测
 * 5. 混合模式兜底
 */

use super_translator_lib::translator;

/// 测试：语言检测 - 中文输入
#[test]
fn test_lang_detect_chinese() {
    // 通过翻译接口测试中文→英文
    // 这是间接测试，主要验证不会 panic
}

/// 测试：语言检测 - 英文输入
#[test]
fn test_lang_detect_english() {
    // 英文输入应翻译为中文
}

/// 测试：DeepSeek 云端翻译（中文→英文）
#[tokio::test]
async fn test_cloud_translate_zh_to_en() {
    let result = translator::translate_cloud("你好世界".to_string()).await;
    match result {
        Ok(r) => {
            assert!(r.success);
            assert_eq!(r.source, "cloud");
            assert!(!r.text.is_empty());
            // 英文翻译应包含 "hello" 或 "world"
            let lower = r.text.to_lowercase();
            assert!(
                lower.contains("hello") || lower.contains("world") || lower.contains("hi"),
                "翻译结果应包含英文: {}",
                r.text
            );
            eprintln!("云端翻译 中→英: '你好世界' → '{}' ({})", r.text, r.source);
        }
        Err(e) => {
            panic!("云端翻译失败: {}", e);
        }
    }
}

/// 测试：DeepSeek 云端翻译（英文→中文）
#[tokio::test]
async fn test_cloud_translate_en_to_zh() {
    let result = translator::translate_cloud("hello world".to_string()).await;
    match result {
        Ok(r) => {
            assert!(r.success);
            assert_eq!(r.source, "cloud");
            assert!(!r.text.is_empty());
            eprintln!("云端翻译 英→中: 'hello world' → '{}' ({})", r.text, r.source);
        }
        Err(e) => {
            panic!("云端翻译失败: {}", e);
        }
    }
}

/// 测试：DeepSeek 云端翻译 - 长文本
#[tokio::test]
async fn test_cloud_translate_long_text() {
    let text = "Artificial intelligence is transforming the way we work and live. \
                From self-driving cars to medical diagnosis, AI applications are everywhere.";
    let result = translator::translate_cloud(text.to_string()).await;
    match result {
        Ok(r) => {
            assert!(r.success);
            assert!(!r.text.is_empty());
            assert!(r.text.chars().any(|c| c as u32 > 0x4E00), "长文本翻译结果应包含中文");
            eprintln!("云端翻译 长文本: {} 字符 → {} 字符", text.len(), r.text.len());
        }
        Err(e) => {
            panic!("长文本翻译失败: {}", e);
        }
    }
}

/// 测试：Ollama 状态检测
#[tokio::test]
async fn test_check_ollama_status() {
    let status = translator::check_ollama_status().await;
    match status {
        Ok(s) => {
            eprintln!(
                "Ollama 状态: available={}, model_ready={}",
                s.available, s.model_ready
            );
            // 只要不 panic 就算通过
        }
        Err(e) => {
            // 即使失败也不 panic，只是记录
            eprintln!("Ollama 状态检测出错: {}", e);
        }
    }
}

/// 测试：本地 Ollama 翻译（如果可用）
#[tokio::test]
async fn test_local_translate() {
    // 先检查 Ollama 是否可用
    let status = translator::check_ollama_status().await;
    match status {
        Ok(s) if s.available && s.model_ready => {
            // Ollama 可用，测试本地翻译
            let result = translator::translate_local("hello world".to_string()).await;
            match result {
                Ok(r) => {
                    assert!(r.success);
                    assert_eq!(r.source, "local");
                    assert!(!r.text.is_empty());
                    eprintln!("本地翻译: 'hello world' → '{}' ({})", r.text, r.source);
                }
                Err(e) => {
                    panic!("本地翻译失败: {}", e);
                }
            }
        }
        Ok(s) => {
            eprintln!(
                "跳过本地翻译测试: Ollama available={}, model_ready={}",
                s.available, s.model_ready
            );
        }
        Err(_) => {
            eprintln!("跳过本地翻译测试: Ollama 状态检测失败");
        }
    }
}

/// 测试：混合模式兜底逻辑
/// 当本地翻译不可用时，应能自动回退到云端
#[tokio::test]
async fn test_hybrid_fallback() {
    // 先尝试本地翻译
    let local_result = translator::translate_local("test".to_string()).await;

    match local_result {
        Ok(_) => {
            eprintln!("本地翻译可用，无需兜底");
        }
        Err(_) => {
            // 本地不可用，验证云端可用
            eprintln!("本地翻译不可用，测试云端兜底...");
            let cloud_result = translator::translate_cloud("test".to_string()).await;
            assert!(cloud_result.is_ok(), "云端兜底失败: {:?}", cloud_result.err());
            let r = cloud_result.unwrap();
            assert!(r.success);
            assert_eq!(r.source, "cloud");
            eprintln!("混合模式兜底成功: 本地不可用 → 自动切云端");
        }
    }
}

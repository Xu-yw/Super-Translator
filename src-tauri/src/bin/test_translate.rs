/**
 * SuperTranslator - 翻译功能独立测试
 *
 * 不依赖 Tauri FFI，直接测试 translator 模块的翻译函数
 * 用法: cargo run --bin test_translate
 */
use super_translator_lib::translator;

#[tokio::main]
async fn main() {
    println!("===== SuperTranslator 翻译功能测试 =====\n");

    // 1. 检查 Ollama 状态
    println!("[1/4] 检查 Ollama 状态...");
    match translator::check_ollama_status().await {
        Ok(status) => {
            println!(
                "  Ollama: {} (模型: {})",
                if status.available { "运行中" } else { "未运行" },
                if status.model_ready { "就绪" } else { "未就绪" }
            );
        }
        Err(e) => println!("  状态检测失败: {}", e),
    }

    // 2. 本地翻译 EN→ZH
    println!("\n[2/4] 本地翻译 EN→ZH...");
    match translator::translate_local("hello world".to_string()).await {
        Ok(r) => {
            assert!(r.success);
            assert_eq!(r.source, "local");
            assert!(!r.text.is_empty());
            println!("  ✅ hello world → {}", r.text);
        }
        Err(e) => println!("  ⚠️ 本地翻译不可用: {} (将自动兜底到云端)", e),
    }

    // 3. 云端翻译 ZH→EN
    println!("\n[3/4] 云端翻译 ZH→EN...");
    match translator::translate_cloud("人工智能正在改变世界".to_string()).await {
        Ok(r) => {
            assert!(r.success);
            assert_eq!(r.source, "cloud");
            assert!(!r.text.is_empty());
            println!("  ✅ 人工智能正在改变世界 → {}", r.text);
        }
        Err(e) => println!("  ❌ 云端翻译失败: {}", e),
    }

    // 4. 云端翻译 EN→ZH
    println!("\n[4/4] 云端翻译 EN→ZH...");
    match translator::translate_cloud("The future is already here".to_string()).await {
        Ok(r) => {
            assert!(r.success);
            assert_eq!(r.source, "cloud");
            assert!(!r.text.is_empty());
            println!("  ✅ The future is already here → {}", r.text);
        }
        Err(e) => println!("  ❌ 云端翻译失败: {}", e),
    }

    println!("\n===== 测试完成 =====");
}

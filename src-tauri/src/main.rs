#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
/**
 * SuperTranslator - 极简桌面中英翻译工具
 *
 * 入口文件：启动 Tauri 应用
 */

fn main() {
    super_translator_lib::run();
}

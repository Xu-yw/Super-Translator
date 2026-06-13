/**
 * SuperTranslator - 库入口
 *
 * Tauri v2 标准结构：lib.rs 作为库入口，main.rs 调用它
 * 负责：应用初始化、系统托盘、全局快捷键注册
 */
pub mod translator;

use tauri::Manager;
use tauri_plugin_clipboard_manager::ClipboardExt;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
            use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

            // ===== 系统托盘 =====
            let _tray = TrayIconBuilder::new()
                .tooltip("SuperTranslator - 中英翻译")
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        let app = tray.app_handle();
                        if let Some(window) = app.get_webview_window("main") {
                            if window.is_visible().unwrap_or(false) {
                                let _ = window.hide();
                            } else {
                                let _ = window.show();
                                let _ = window.set_focus();
                            }
                        }
                    }
                })
                .build(app)?;

            // ===== 全局快捷键 =====

            // Ctrl+Shift+T: 唤起/隐藏翻译窗口
            let shortcut_t = Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::SHIFT),
                Code::KeyT,
            );
            let handle_t = app.handle().clone();
            let _ = app.global_shortcut().on_shortcut(shortcut_t, move |_app, _sc, _ev| {
                if let Some(window) = handle_t.get_webview_window("main") {
                    if window.is_visible().unwrap_or(false) {
                        let _ = window.hide();
                    } else {
                        let _ = window.show();
                        let _ = window.set_focus();
                    }
                }
            });

            // Ctrl+Shift+E: 划词翻译（读取剪贴板 → 填入输入框 → 触发翻译）
            let shortcut_e = Shortcut::new(
                Some(Modifiers::CONTROL | Modifiers::SHIFT),
                Code::KeyE,
            );
            let handle_e = app.handle().clone();
            let _ = app.global_shortcut().on_shortcut(shortcut_e, move |app, _sc, _ev| {
                let clipboard_text = app.clipboard().read_text().unwrap_or_default();
                if !clipboard_text.is_empty() {
                    if let Some(window) = handle_e.get_webview_window("main") {
                        let _ = window.show();
                        let _ = window.set_focus();
                        // 将剪贴板文本转义后发送给前端并触发翻译
                        let escaped = clipboard_text
                            .replace('\\', "\\\\")
                            .replace('\'', "\\'")
                            .replace('\n', "\\n")
                            .replace('\r', "");
                        let _ = window.eval(&format!(
                            "(function(){{var t=document.getElementById('input-text');if(t){{t.value='{}';t.dispatchEvent(new Event('input'));}}var b=document.getElementById('translate-btn');if(b)b.click();}})()",
                            escaped
                        ));
                    }
                } else if let Some(window) = handle_e.get_webview_window("main") {
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            });

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            translator::translate_local,
            translator::translate_cloud,
            translator::check_ollama_status,
        ])
        .run(tauri::generate_context!())
        .expect("启动 SuperTranslator 失败");
}

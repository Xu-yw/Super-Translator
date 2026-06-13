/**
 * SuperTranslator - 库入口
 *
 * Tauri v2 标准结构：lib.rs 作为库入口，main.rs 调用它
 */
pub mod translator;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .setup(|app| {
            use tauri::Manager;
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};

            // 系统托盘图标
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

/**
 * SuperTranslator - 库入口
 *
 * Tauri v2 标准结构：lib.rs 作为库入口，main.rs 调用它
 * 负责：应用初始化、系统托盘、全局快捷键注册
 */
pub mod settings;
pub mod translator;

use tauri::{Emitter, Manager, PhysicalSize, Size};
use tauri_plugin_clipboard_manager::ClipboardExt;

const COMPACT_WINDOW_HEIGHT: u32 = 260;
const EXPANDED_WINDOW_HEIGHT: u32 = 520;

/// 切换窗口置顶状态
/// 前端通过 invoke('set_always_on_top', { pinned: true/false }) 调用
#[tauri::command]
fn set_always_on_top(window: tauri::Window, pinned: bool) -> Result<(), String> {
    window.set_always_on_top(pinned).map_err(|e| e.to_string())
}

/// 开始拖动无边框窗口
/// 前端只在标题区域按下鼠标左键时调用，避免影响输入框选择文本
#[tauri::command]
fn start_window_drag(window: tauri::Window) -> Result<(), String> {
    window.start_dragging().map_err(|e| e.to_string())
}

/// 切换窗口紧凑/展开高度
/// 只调整高度，保留当前宽度，避免覆盖用户横向调整后的窗口尺寸
#[tauri::command]
fn set_window_expanded(window: tauri::Window, expanded: bool) -> Result<(), String> {
    let current_size = window.inner_size().map_err(|e| e.to_string())?;
    let height = if expanded {
        EXPANDED_WINDOW_HEIGHT
    } else {
        COMPACT_WINDOW_HEIGHT
    };

    window
        .set_size(Size::Physical(PhysicalSize {
            width: current_size.width,
            height,
        }))
        .map_err(|e| e.to_string())
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_clipboard_manager::init())
        .on_window_event(|window, event| {
            if let tauri::WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .setup(|app| {
            use tauri::menu::{Menu, MenuItem};
            use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
            use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut};

            // ===== 系统托盘 =====
            let settings_item = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
            let quit_item = MenuItem::with_id(app, "quit", "退出", true, None::<&str>)?;
            let tray_menu = Menu::with_items(app, &[&settings_item, &quit_item])?;

            let _tray = TrayIconBuilder::new()
                .icon(app.default_window_icon().unwrap().clone())
                .tooltip("SuperTranslator - 中英翻译")
                .menu(&tray_menu)
                .show_menu_on_left_click(false)
                .on_menu_event(|app, event| {
                    if event.id().as_ref() == "settings" {
                        if let Some(window) = app.get_webview_window("main") {
                            let _ = window.show();
                            let _ = window.set_focus();
                            let _ = window.emit("open-settings", ());
                            let _ = window.eval("window.openSettings && window.openSettings()");
                        }
                    } else if event.id().as_ref() == "quit" {
                        app.exit(0);
                    }
                })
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
            translator::translate_cloud,
            settings::get_settings,
            settings::save_settings,
            set_always_on_top,
            start_window_drag,
            set_window_expanded,
        ])
        .run(tauri::generate_context!())
        .expect("启动 SuperTranslator 失败");
}

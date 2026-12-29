#[cfg(not(windows))]
compile_error!("GlassDesk 只支持 Windows");

mod ai;
mod apps;
mod commands;
mod dock;
mod notices;
mod play;
mod shortcuts;

use dock::Dock;
use glassdesk_core::{autohide::OpenedBy, db::Db, once::{Held, Once}, web::Ai, win32};
use std::sync::Arc;
use tauri::{
    menu::{Menu, MenuItem, Submenu},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Manager, Theme,
};
use tauri_plugin_autostart::ManagerExt;

pub struct Store(Once<Db>);

impl Store {
    pub fn db(&self) -> Held<'_, Db> {
        self.0.lock()
    }
}

pub fn apply_theme(app: &AppHandle, name: Option<&str>) {
    app.set_theme(match name {
        Some("light") => Some(Theme::Light),
        Some("dark") => Some(Theme::Dark),
        _ => None,
    });
}

fn setup(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let handle = app.handle().clone();
    let dir = app.path().app_data_dir()?;
    let db = Db::open(&dir.join("glassdesk.db"))?;
    let today = chrono::Local::now().format("%Y-%m-%d").to_string();
    if let Err(e) = db.backup_daily(&dir.join("backups"), &today) {
        eprintln!("备份失败：{e}");
    }
    let theme = db.get("theme");
    let onboarded = db.get("onboarded").is_some();
    app.manage(Store(Once::new(db)));
    app.manage(shortcuts::Shortcuts::default());

    let dock = Dock::create(&handle)?;
    app.manage(dock.clone());
    apply_theme(&handle, theme.as_deref());
    shortcuts::register_all(&handle);
    tray(&handle)?;
    dock.start();
    // 换了位置的新版打开一次后，开机启动的也跟着换成它
    let auto = app.autolaunch();
    if auto.is_enabled().unwrap_or(false) {
        let _ = auto.enable();
    }

    app.manage(notices::Notices::start(&handle, &dir));
    app.manage(play::Play::start(&handle));
    app.manage(apps::Icons::default());

    // 随系统启动时安静地待在边上；自己双击打开时直接展开，点通知打开的直接到那一页
    let page = std::env::args().find_map(|a| notices::page_of(&a));
    if !onboarded {
        dock.open(OpenedBy::Focus, Some("welcome"));
    } else if !std::env::args().any(|a| a == "--hidden") {
        dock.open(OpenedBy::Focus, page);
    }
    Ok(())
}

fn tray(app: &AppHandle) -> tauri::Result<()> {
    let open = MenuItem::with_id(app, "open", "打开面板", true, None::<&str>)?;
    let settings = MenuItem::with_id(app, "settings", "设置", true, None::<&str>)?;
    let ai = Submenu::new(app, "AI", true)?;
    for a in Ai::ALL {
        ai.append(&MenuItem::with_id(app, format!("ai-{}", a.id()), a.name(), true, None::<&str>)?)?;
    }
    let quit = MenuItem::with_id(app, "quit", "退出 GlassDesk", true, None::<&str>)?;
    let mut builder = TrayIconBuilder::with_id("main")
        .tooltip("GlassDesk")
        .menu(&Menu::with_items(app, &[&open, &ai, &settings, &quit])?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, e| {
            let dock = app.state::<Arc<Dock>>();
            let id = e.id().as_ref();
            if let Some(ai) = id.strip_prefix("ai-").and_then(Ai::of) {
                return ai::pick(app, ai);
            }
            match id {
                "open" => dock.open(OpenedBy::Focus, None),
                "settings" => dock.open(OpenedBy::Focus, Some("settings")),
                _ => {
                    app.state::<play::Play>().finish(app);
                    ai::quit();
                    app.exit(0)
                }
            }
        })
        .on_tray_icon_event(|tray, e| {
            if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e {
                tray.app_handle().state::<Arc<Dock>>().toggle_from_tray();
            }
        });
    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    }
    builder.build(app)?;
    Ok(())
}

pub fn run() {
    // 界面和 AI 对话都要靠它。Windows 11 自带，少数精简过的系统里没有
    if tauri::webview_version().is_err() {
        win32::alert("这台电脑缺少 WebView2 Runtime，GlassDesk 要靠它显示界面。\n\n请从微软官网下载 Evergreen Bootstrapper，装好后再打开 GlassDesk：\nhttps://developer.microsoft.com/microsoft-edge/webview2/");
        return;
    }
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, args, _| {
            if let Some(dock) = app.try_state::<Arc<Dock>>() {
                dock.open(OpenedBy::Focus, args.iter().find_map(|a| notices::page_of(a)));
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_global_shortcut::Builder::new().build())
        .plugin(tauri_plugin_autostart::Builder::new().arg("--hidden").build())
        .setup(setup)
        .invoke_handler(tauri::generate_handler![
            commands::app_state,
            commands::set_setting,
            commands::sem_dates,
            commands::sem_save,
            commands::sem_add,
            commands::sem_cancel,
            commands::sem_list,
            commands::school_scan,
            commands::school_missing,
            commands::school_save,
            commands::home_plan,
            commands::home_make,
            commands::home_reveal,
            commands::set_study_root,
            commands::folder_exists,
            commands::set_shortcut,
            commands::set_autostart,
            commands::panel_open,
            commands::panel_opened,
            commands::panel_close,
            commands::panel_drawn,
            commands::panel_drag,
            commands::panel_drop,
            commands::panel_settled,
            commands::pill_float,
            commands::panel_hold,
            commands::panel_pin,
            commands::save_exam,
            commands::delete_exam,
            commands::save_memo,
            commands::delete_memo,
            commands::save_assignment,
            commands::submit_assignment,
            commands::delete_assignment,
            commands::pill_press,
            commands::bubble_ready,
            commands::bubble_done,
            commands::workspace_list,
            commands::workspace_folder,
            commands::file_drag,
            commands::workspace_reveal,
            commands::recycle_bin,
            commands::workspace_drop,
            commands::undo_drop,
            commands::note_read,
            commands::note_save,
            commands::note_clear,
            commands::note_delete,
            commands::note_drop,
            commands::study_folder,
            commands::work_drop,
            commands::work_remove,
            commands::homework_list,
            commands::homework_reveal,
            commands::homework_drop,
            commands::study_list,
            commands::study_open,
            commands::study_reveal,
            commands::study_read,
            commands::study_link,
            commands::study_reject,
            commands::study_offset,
            commands::study_create,
            commands::study_add_folder,
            commands::study_folder_role,
            commands::study_drop,
            commands::copy_key_down,
            notices::notify_status,
            notices::notify_test,
            ai::ai_window,
            ai::ai_show,
            ai::ai_hide,
            ai::ai_reload,
            commands::panel_shape,
            apps::apps_list,
            apps::apps_installed,
            apps::app_icon,
            apps::app_add,
            apps::app_add_listed,
            apps::app_drag,
            apps::apps_reveal,
            commands::workspace_tidy,
            apps::apps_gone,
            apps::app_remove,
            apps::app_start,
            apps::app_group_save,
            apps::app_group_remove,
            play::games_list,
            play::game_icon,
            play::game_picture,
            play::game_set_icon,
            play::game_start,
            play::game_add,
            play::game_drag,
            play::games_gone,
            play::game_remove,
            play::game_reveal,
            play::game_windows,
            play::game_exe,
            play::game_adjust,
        ])
        .run(tauri::generate_context!());
    if let Err(e) = result {
        win32::alert(&format!("GlassDesk 没能启动：{e}"));
    }
}

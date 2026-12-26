//! 全局快捷键。被别的程序占用时不报错退出，把结果留给设置页显示。
use crate::{dock::Dock, Store};
use glassdesk_core::autohide::OpenedBy;
use serde::Serialize;
use std::sync::{Arc, Mutex};
use tauri::{AppHandle, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut, ShortcutState};

/// AI 对话的编号沿用只有 Claude 时的，改了会丢掉用户换过的快捷键
const DEFAULTS: [(&str, &str); 4] =
    [("toggle", "Ctrl+Alt+Space"), ("study", "Ctrl+Alt+S"), ("games", "Ctrl+Alt+G"), ("claude", "Ctrl+Alt+C")];

#[derive(Clone, Serialize)]
pub struct Binding {
    id: &'static str,
    /// 空字符串表示停用
    keys: String,
    ok: bool,
}

#[derive(Default)]
pub struct Shortcuts(Mutex<Vec<Binding>>);

fn run(app: &AppHandle, id: &str) {
    let dock = app.state::<Arc<Dock>>();
    match id {
        "toggle" => dock.toggle(),
        "claude" => crate::ai::toggle(app),
        section => dock.open(OpenedBy::Focus, Some(section)),
    }
}

fn register(app: &AppHandle, id: &'static str, keys: &str) -> bool {
    if keys.is_empty() {
        return true;
    }
    app.global_shortcut()
        .on_shortcut(keys, move |app, _, e| {
            if e.state == ShortcutState::Pressed {
                run(app, id);
            }
        })
        .is_ok()
}

pub fn list(app: &AppHandle) -> Vec<Binding> {
    app.state::<Shortcuts>().0.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

pub fn register_all(app: &AppHandle) {
    let bindings = DEFAULTS
        .iter()
        .map(|&(id, default)| {
            let keys = app.state::<Store>().db().get(&format!("shortcut.{id}")).unwrap_or_else(|| default.into());
            let ok = register(app, id, &keys);
            Binding { id, keys, ok }
        })
        .collect();
    *app.state::<Shortcuts>().0.lock().unwrap_or_else(|e| e.into_inner()) = bindings;
}

pub fn change(app: &AppHandle, id: &str, keys: &str) -> Result<(), String> {
    let state = app.state::<Shortcuts>();
    let mut all = state.0.lock().unwrap_or_else(|e| e.into_inner());
    let new = match keys {
        "" => None,
        k => Some(k.parse::<Shortcut>().map_err(|_| "这个组合不能用作快捷键".to_string())?),
    };
    let same = |b: &Binding| new.is_some() && b.keys.parse::<Shortcut>().ok() == new;
    if all.iter().any(|b| b.id != id && same(b)) {
        return Err("GlassDesk 的另一个功能已经用了这个组合".into());
    }
    let b = all.iter_mut().find(|b| b.id == id).ok_or("未知的快捷键")?;
    if b.ok && !b.keys.is_empty() {
        let _ = app.global_shortcut().unregister(b.keys.as_str());
    }
    if !register(app, b.id, keys) {
        b.ok = register(app, b.id, &b.keys.clone());
        return Err("这个组合被别的程序占用了，换一个试试".into());
    }
    app.state::<Store>().db().set(&format!("shortcut.{id}"), keys)?;
    b.keys = keys.into();
    b.ok = true;
    Ok(())
}

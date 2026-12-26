//! 工作台和生活页上的应用：添加、启动、移除。
//!
//! 快捷方式都在 App 自己的文件夹里另存一份，桌面上的那个之后删掉也不影响；程序本身从来不碰。
use crate::{dock::Dock, play::{data_url, PATIENCE}, Store};
use glassdesk_core::{
    apps::{App, From, Group},
    drag_out::Kind,
    games,
    gone::{self, Item},
    names::safe_name,
    presence::Presence,
    shell,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, Manager, State};

/// 取过一次的图标留在内存里
#[derive(Default)]
pub struct Icons(Mutex<HashMap<i64, String>>);

#[derive(Serialize)]
pub struct Apps {
    /// 工作台上的
    work: Vec<App>,
    /// 生活页的分组
    groups: Vec<Group>,
}

fn link_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("apps"))
}

/// 只删 App 自己存的那份。
fn drop_link(app: &AppHandle, link: &str) {
    if let Ok(dir) = link_dir(app) {
        let _ = fs::remove_file(dir.join(link));
    }
}

#[tauri::command(async)]
pub fn apps_list(store: State<'_, Store>) -> Result<Apps, String> {
    let db = store.db();
    Ok(Apps { work: db.apps(None)?, groups: db.app_groups()? })
}

#[tauri::command(async)]
pub fn apps_installed() -> Result<Vec<(String, String)>, String> {
    shell::installed().map_err(|e| format!("读不了应用列表：{e}"))
}

#[tauri::command(async)]
pub fn app_icon(app: AppHandle, store: State<'_, Store>, icons: State<'_, Icons>, id: i64) -> Result<String, String> {
    let cache = || icons.0.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(url) = cache().get(&id) {
        return Ok(url.clone());
    }
    let entry = store.db().app(id)?;
    let picture = match (&entry.listed, &entry.link) {
        (Some(listed), _) => shell::listed_icon(listed),
        (_, Some(link)) => shell::icon(&link_dir(&app)?.join(link), None),
        _ => None,
    };
    let url = data_url(picture.ok_or("没有图标")?)?;
    cache().insert(id, url.clone());
    Ok(url)
}

enum Added {
    New,
    Already,
}

/// 存一份自己的快捷方式。`n` 用来错开同一批里的文件名。
fn add(app: &AppHandle, store: &Store, path: &Path, n: usize, group: Option<i64>) -> Result<Added, String> {
    let name = games::title(path);
    if store.db().has_app(group, &name)? {
        return Ok(Added::Already);
    }
    let dir = link_dir(app)?;
    let link = shell::keep_link(path, &dir, &format!("{}-{n}", chrono::Local::now().timestamp_millis())).map_err(|e| e.to_string())?;
    if store.db().add_app(group, &name, From::Link(&link)).inspect_err(|_| drop_link(app, &link))? {
        return Ok(Added::New);
    }
    drop_link(app, &link);
    Ok(Added::Already)
}

/// 从桌面或文件夹拖来的，或者选的程序。原来的一律不动。
#[tauri::command(async)]
pub fn app_add(app: AppHandle, store: State<'_, Store>, paths: Vec<PathBuf>, group: Option<i64>) -> Result<String, String> {
    let (mut new, mut same, mut failed) = (vec![], 0, vec![]);
    for (n, p) in paths.iter().enumerate() {
        match add(&app, &store, p, n, group) {
            Ok(Added::New) => new.push(games::title(p)),
            Ok(Added::Already) => same += 1,
            Err(e) => failed.push(format!("没加进去 {}：{e}", p.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    let mut parts = match &new[..] {
        [] => vec![],
        [one] => vec![format!("已添加 {one}")],
        more => vec![format!("已添加 {} 个应用", more.len())],
    };
    if same > 0 {
        parts.push(if paths.len() == 1 { "它已经在里面了".into() } else { format!("{same} 个已经在里面") });
    }
    parts.extend(failed);
    Ok(parts.join("；"))
}

/// 从 Windows 的应用列表里选的。
#[tauri::command(async)]
pub fn app_add_listed(store: State<'_, Store>, name: String, listed: String, group: Option<i64>) -> Result<String, String> {
    // 记下它指着的程序，以后才看得出是不是被删了
    let target = shell::listed_target(&listed).map(|t| t.to_string_lossy().into_owned());
    let new = store.db().add_app(group, &name, From::List(&listed, target.as_deref()))?;
    Ok(if new { format!("已添加 {name}") } else { "它已经在里面了".into() })
}

/// 在临时的地方按名字放好一份快捷方式，准备拖出去。上一次的这时早就用完了，先清掉。
pub fn out_dir(app: &AppHandle, name: &str, make: impl Fn(&Path, &str) -> io::Result<String>) -> Result<PathBuf, String> {
    let dir = app.path().app_data_dir().map_err(|e| e.to_string())?.join("out");
    for old in fs::read_dir(&dir).into_iter().flatten().flatten() {
        let _ = fs::remove_file(old.path());
    }
    let file = fs::create_dir_all(&dir).and_then(|()| make(&dir, &safe_name(name, "快捷方式")));
    Ok(dir.join(file.map_err(|e| format!("做不了快捷方式：{e}"))?))
}

/// 拖出去的是一份快捷方式，面板上的留着。
#[tauri::command(async)]
pub fn app_drag(app: AppHandle, store: State<'_, Store>, dock: State<'_, Arc<Dock>>, id: i64) -> Result<(), String> {
    let entry = store.db().app(id)?;
    let own = link_dir(&app)?;
    let link = out_dir(&app, &entry.name, |dir, name| match (&entry.listed, &entry.link) {
        (Some(listed), _) => shell::link_to_listed(listed, dir, name),
        (_, link) => shell::keep_link(&own.join(link.as_deref().unwrap_or_default()), dir, name),
    })?;
    dock.drag_out(link, Kind::Shortcut)
}

/// 哪些应用不在了，和有没有还没等到结果的。
#[tauri::command(async)]
pub fn apps_gone(app: AppHandle, store: State<'_, Store>) -> Result<(Vec<(i64, Presence)>, bool), String> {
    let own = link_dir(&app)?;
    let all = {
        let db = store.db();
        let groups = db.app_groups()?.into_iter().flat_map(|g| g.apps);
        db.apps(None)?.into_iter().chain(groups).collect::<Vec<_>>()
    };
    let items = all.into_iter().filter_map(|a| {
        let item = match (a.listed, a.link) {
            (Some(id), _) => Item::Listed(id, a.target.map(PathBuf::from)),
            (_, link) => Item::File(own.join(link?)),
        };
        Some((a.id, item))
    });
    Ok(gone::find(items.collect(), PATIENCE))
}

#[tauri::command(async)]
pub fn app_remove(app: AppHandle, store: State<'_, Store>, id: i64) -> Result<(), String> {
    if let Some(link) = store.db().remove_app(id)? {
        drop_link(&app, &link);
    }
    Ok(())
}

#[tauri::command(async)]
pub fn app_start(app: AppHandle, store: State<'_, Store>, dock: State<'_, Arc<Dock>>, id: i64) -> Result<(), String> {
    let entry = store.db().app(id)?;
    match (&entry.listed, &entry.link) {
        (Some(listed), _) => shell::launch_listed(listed),
        (_, link) => shell::launch(&link_dir(&app)?.join(link.as_deref().unwrap_or_default())).map(|_| ()),
    }
    .map_err(|e| format!("打不开 {}：{e}", entry.name))?;
    dock.step_aside();
    Ok(())
}

#[tauri::command(async)]
pub fn app_group_save(store: State<'_, Store>, id: Option<i64>, name: String) -> Result<(), String> {
    store.db().save_app_group(id, &name)
}

#[tauri::command(async)]
pub fn app_group_remove(app: AppHandle, store: State<'_, Store>, id: i64) -> Result<(), String> {
    for link in store.db().remove_app_group(id)? {
        drop_link(&app, &link);
    }
    Ok(())
}

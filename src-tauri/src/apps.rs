//! 工作台和生活页上的应用：添加、启动、移除。
//!
//! 快捷方式在生活文件夹和工作台文件夹里另存一份，桌面上的那个之后删掉也不影响；程序本身从来不碰。
use crate::{dock::Dock, play::{data_url, PATIENCE}, Store};
use glassdesk_core::{
    apps::{App, From, Group},
    drag_out::Kind,
    games,
    gone::{self, Item},
    names::safe_name,
    presence::Presence,
    shell,
    shelves::{free_stem, Places},
    win32,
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
    /// 有文件夹对不上时，要告诉用户的话
    note: Option<String>,
}

fn places(app: &AppHandle, store: &Store) -> Result<Places, String> {
    let data = app.path().app_data_dir().map_err(|e| e.to_string())?;
    Ok(store.db().places(&data))
}

/// 让面板和文件夹对上，缺的文件夹会建好。
pub fn sync(app: &AppHandle, store: &Store) -> Result<(), String> {
    let places = places(app, store)?;
    store.db().sync_shelves(&places, &shell::link_to_listed)
}

/// 打开页面和每次改动后调用：先让面板和文件夹对上，再给出名单。
#[tauri::command(async)]
pub fn apps_list(app: AppHandle, store: State<'_, Store>) -> Result<Apps, String> {
    let places = places(&app, &store)?;
    let db = store.db();
    // 对不上时名单照样给，只是说一声
    let note = db.sync_shelves(&places, &shell::link_to_listed).err().or_else(|| {
        let lost = [(&places.life, "生活"), (&places.work, "工作台")].into_iter().find(|(p, _)| p.is_none());
        lost.map(|(_, name)| format!("找不到{name}文件夹，可能被移动、改名，或硬盘没接上"))
    });
    Ok(Apps { work: db.apps(None)?, groups: db.app_groups()?, note })
}

/// 在资源管理器里打开生活文件夹，或其中一个分组。
#[tauri::command(async)]
pub fn apps_reveal(app: AppHandle, store: State<'_, Store>, group: Option<i64>) -> Result<(), String> {
    let places = places(&app, &store)?;
    let dir = match group {
        Some(_) => store.db().shelf(&places, group)?,
        None => places.life.ok_or("找不到生活文件夹，可能被移动或改名了")?,
    };
    win32::reveal(&dir).map_err(|e| e.to_string())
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
        _ => {
            let places = places(&app, &store)?;
            let file = store.db().app_file(&places, &entry)?;
            shell::icon(&file, None)
        }
    };
    let url = data_url(picture.ok_or("没有图标")?)?;
    cache().insert(id, url.clone());
    Ok(url)
}

enum Added {
    New,
    Already,
}

/// 在分组的文件夹里存一份快捷方式。
fn add(app: &AppHandle, store: &Store, path: &Path, group: Option<i64>) -> Result<Added, String> {
    let name = games::title(path);
    if store.db().has_app(group, &name)? {
        return Ok(Added::Already);
    }
    let places = places(app, store)?;
    let dir = store.db().shelf(&places, group)?;
    let file = shell::keep_link(path, &dir, &free_stem(&dir, &name)).map_err(|e| e.to_string())?;
    store.db().add_app(group, &name, From::File(&file)).map(|_| Added::New)
}

/// 从桌面或文件夹拖来的，或者选的程序。原来的一律不动。
#[tauri::command(async)]
pub fn app_add(app: AppHandle, store: State<'_, Store>, paths: Vec<PathBuf>, group: Option<i64>) -> Result<String, String> {
    let (mut new, mut same, mut failed) = (vec![], 0, vec![]);
    for p in &paths {
        match add(&app, &store, p, group) {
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
    let places = places(&app, &store)?;
    let file = store.db().app_file(&places, &entry);
    let link = out_dir(&app, &entry.name, |dir, name| match (&entry.listed, &file) {
        (Some(listed), _) => shell::link_to_listed(listed, dir, name),
        (_, Ok(file)) => shell::keep_link(file, dir, name),
        (_, Err(e)) => Err(io::Error::other(e.clone())),
    })?;
    dock.drag_out(link, Kind::Shortcut)
}

/// 哪些应用不在了，和有没有还没等到结果的。
#[tauri::command(async)]
pub fn apps_gone(app: AppHandle, store: State<'_, Store>) -> Result<(Vec<(i64, Presence)>, bool), String> {
    let places = places(&app, &store)?;
    let items = {
        let db = store.db();
        let groups = db.app_groups()?.into_iter().flat_map(|g| g.apps);
        let all = db.apps(None)?.into_iter().chain(groups).filter_map(|a| {
            let item = match &a.listed {
                Some(id) => Item::Listed(id.clone(), a.target.clone().map(PathBuf::from)),
                None => Item::File(db.app_file(&places, &a).ok()?),
            };
            Some((a.id, item))
        });
        all.collect()
    };
    Ok(gone::find(items, PATIENCE))
}

#[tauri::command(async)]
pub fn app_remove(app: AppHandle, store: State<'_, Store>, id: i64) -> Result<(), String> {
    let places = places(&app, &store)?;
    store.db().remove_app(&places, id)
}

#[tauri::command(async)]
pub fn app_start(app: AppHandle, store: State<'_, Store>, dock: State<'_, Arc<Dock>>, id: i64) -> Result<(), String> {
    let entry = store.db().app(id)?;
    match &entry.listed {
        Some(listed) => shell::launch_listed(listed),
        None => {
            let places = places(&app, &store)?;
            let file = store.db().app_file(&places, &entry)?;
            shell::launch(&file).map(|_| ())
        }
    }
    .map_err(|e| format!("打不开 {}：{e}", entry.name))?;
    dock.step_aside();
    Ok(())
}

#[tauri::command(async)]
pub fn app_group_save(app: AppHandle, store: State<'_, Store>, id: Option<i64>, name: String) -> Result<(), String> {
    let places = places(&app, &store)?;
    store.db().save_shelf(&places, id, &name)
}

#[tauri::command(async)]
pub fn app_group_remove(store: State<'_, Store>, id: i64) -> Result<(), String> {
    store.db().remove_app_group(id)
}

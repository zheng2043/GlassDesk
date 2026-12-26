//! 界面能调用的操作。
use crate::{
    dock::{Bubble, Dock, Health, Opened},
    notices::Notices,
    shortcuts::{self, Binding},
    Store,
};
use glassdesk_core::{
    drag_out::Kind,
    autohide::OpenedBy,
    db::{Assignment, Exam, Term},
    files::{self, Dropped, Entry},
    homework::{Area, Contents},
    names::{role_of, Role},
    notes::{Note, Saved},
    study::{self, Course},
    win32,
};
use serde::Serialize;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::{AppHandle, State};
use tauri_plugin_autostart::ManagerExt;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    settings: BTreeMap<String, String>,
    term: Option<Term>,
    shortcuts: Vec<Binding>,
    autostart: bool,
    exams: Vec<Exam>,
    assignments: Vec<Assignment>,
    /// 学习文件夹里有哪些课
    courses: Vec<String>,
    health: Health,
    windows_build: u32,
    webview: String,
    version: &'static str,
}

#[tauri::command]
pub fn app_state(app: AppHandle, store: State<Store>, dock: State<Arc<Dock>>) -> Result<AppState, String> {
    let (settings, term, exams, assignments) = {
        let db = store.db();
        (db.settings()?, db.term()?, db.exams()?, db.assignments()?)
    };
    let courses = settings.get("study_root").map(|r| study::course_names(Path::new(r))).unwrap_or_default();
    Ok(AppState {
        courses,
        settings,
        term,
        shortcuts: shortcuts::list(&app),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        exams,
        assignments,
        health: dock.health(),
        windows_build: dock.build(),
        webview: tauri::webview_version().unwrap_or_default(),
        version: env!("CARGO_PKG_VERSION"),
    })
}

#[tauri::command]
pub fn set_setting(
    app: AppHandle,
    store: State<Store>,
    dock: State<Arc<Dock>>,
    notices: State<Notices>,
    key: String,
    value: String,
) -> Result<(), String> {
    if key.starts_with("shortcut.") {
        return Err("快捷键要用 set_shortcut 修改".into());
    }
    store.db().set(&key, &value)?;
    match key.as_str() {
        "edge" | "pill_pos" => dock.relayout(),
        "glass" => dock.refresh_backdrop(),
        "notify_exam" | "notify_assignment" => notices.changed(),
        "theme" => crate::apply_theme(&app, Some(&value)),
        _ => {}
    }
    dock.notify();
    Ok(())
}

#[tauri::command]
pub fn save_term(store: State<Store>, dock: State<Arc<Dock>>, term: Option<Term>) -> Result<(), String> {
    store.db().save_term(term.as_ref())?;
    dock.notify();
    Ok(())
}

#[tauri::command]
pub async fn folder_exists(path: String) -> bool {
    Path::new(&path).is_dir()
}

#[tauri::command]
pub fn set_shortcut(app: AppHandle, dock: State<Arc<Dock>>, id: String, keys: String) -> Result<(), String> {
    let result = shortcuts::change(&app, &id, &keys);
    dock.notify();
    result
}

#[tauri::command]
pub fn set_autostart(app: AppHandle, dock: State<Arc<Dock>>, on: bool) -> Result<(), String> {
    let auto = app.autolaunch();
    if on { auto.enable() } else { auto.disable() }.map_err(|e| e.to_string())?;
    dock.notify();
    Ok(())
}

#[tauri::command]
pub fn panel_open(dock: State<Arc<Dock>>, focus: bool) {
    dock.open(if focus { OpenedBy::Focus } else { OpenedBy::FileDrag }, None);
}

#[tauri::command]
pub fn panel_opened(dock: State<Arc<Dock>>) -> Option<Opened> {
    dock.opened()
}

#[tauri::command]
pub fn panel_close(dock: State<Arc<Dock>>) {
    dock.close();
}

#[tauri::command]
pub fn panel_hold(dock: State<Arc<Dock>>, on: bool) {
    dock.set_hold(on);
}

/// AI 页要宽一些、高一些。
#[tauri::command(async)]
pub fn panel_wide(dock: State<'_, Arc<Dock>>, on: bool) {
    dock.set_wide(on);
}

#[tauri::command]
pub fn panel_pin(dock: State<Arc<Dock>>, on: bool) {
    dock.set_pinned(on);
}

#[tauri::command]
pub fn save_exam(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, exam: Exam) -> Result<(), String> {
    store.db().save_exam(&exam)?;
    notices.changed();
    dock.notify();
    Ok(())
}

#[tauri::command]
pub fn delete_exam(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, id: i64) -> Result<(), String> {
    store.db().delete_exam(id)?;
    notices.changed();
    dock.notify();
    Ok(())
}

#[tauri::command]
pub fn save_assignment(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, assignment: Assignment) -> Result<(), String> {
    store.db().save_assignment(&assignment)?;
    notices.changed();
    dock.notify();
    Ok(())
}

#[tauri::command]
pub fn submit_assignment(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, id: i64, on: bool) -> Result<(), String> {
    store.db().submit_assignment(id, on)?;
    notices.changed();
    dock.notify();
    Ok(())
}

#[tauri::command]
pub fn delete_assignment(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, id: i64) -> Result<(), String> {
    store.db().delete_assignment(id)?;
    notices.changed();
    dock.notify();
    Ok(())
}

/// 要等到松开鼠标才结束，所以不能放在主线程。
#[tauri::command(async)]
pub fn pill_press(dock: State<'_, Arc<Dock>>, section: Option<String>) {
    dock.press(section.as_deref());
}

#[tauri::command(async)]
pub fn bubble_ready(dock: State<'_, Arc<Dock>>) -> Option<Bubble> {
    dock.bubble_ready()
}

/// `open` 为真表示用户点了气泡，要看考试。
#[tauri::command(async)]
pub fn bubble_done(dock: State<'_, Arc<Dock>>, open: bool) {
    dock.close_bubble();
    if open {
        dock.open(OpenedBy::Focus, Some("exams"));
    }
}

fn workspace(store: &Store) -> Result<PathBuf, String> {
    let root = store.db().get("workspace_root").ok_or("还没有选择工作台文件夹")?;
    let root = PathBuf::from(root);
    if root.is_dir() {
        Ok(root)
    } else {
        Err("找不到工作台文件夹，可能被移动或改名了".into())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Workspace {
    entries: Vec<Entry>,
}

#[tauri::command(async)]
pub fn workspace_list(store: State<'_, Store>) -> Result<Workspace, String> {
    let root = workspace(&store)?;
    let entries = files::list(&root).map_err(|e| format!("读不了这个文件夹：{e}"))?;
    Ok(Workspace { entries })
}

/// `path` 必须在 `root` 里面；为空时指 `root` 本身。
fn inside(root: &Path, path: Option<&Path>) -> Result<PathBuf, String> {
    let path = path.unwrap_or(root);
    let real = path.canonicalize().map_err(|_| "找不到它，可能刚被移走了")?;
    if real.starts_with(root.canonicalize().map_err(|e| e.to_string())?) {
        Ok(path.to_path_buf())
    } else {
        Err("它不在选定的文件夹里".into())
    }
}

/// 工作台里的一个子文件夹，在面板里直接展开看。
#[tauri::command(async)]
pub fn workspace_folder(store: State<'_, Store>, path: PathBuf) -> Result<Vec<Entry>, String> {
    let dir = inside(&workspace(&store)?, Some(&path))?;
    files::list(&dir).map_err(|e| format!("读不了这个文件夹：{e}"))
}

/// 把工作台或课程里的一个文件拖出面板，松手后才返回。
#[tauri::command(async)]
pub fn file_drag(store: State<'_, Store>, dock: State<'_, Arc<Dock>>, path: PathBuf) -> Result<(), String> {
    let path = inside(&study_root(&store)?, Some(&path)).or_else(|_| inside(&workspace(&store)?, Some(&path)))?;
    dock.drag_out(path, Kind::File)
}

#[tauri::command(async)]
pub fn workspace_reveal(store: State<'_, Store>, path: Option<PathBuf>) -> Result<(), String> {
    let target = inside(&workspace(&store)?, path.as_deref())?;
    win32::reveal(&target).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn copy_key_down() -> bool {
    win32::ctrl_down()
}

/// 放完以后给界面的
#[derive(Serialize)]
pub struct Put {
    pub said: String,
    /// 这次真的放进了东西，可以撤销
    pub undo: bool,
}

/// 把每个文件放进各自的文件夹，返回给用户看的一句话。部分失败时，成功的照样保留，并说明哪些没动。
/// `label` 说明一个文件夹在界面上叫什么，不需要说明时返回空。
fn put_all(store: &Store, items: Vec<(PathBuf, PathBuf)>, copy: bool, label: impl Fn(&Path) -> String) -> Result<Put, String> {
    put_each(store, items, copy, label).map(|(said, _)| said)
}

/// 另外返回每个文件最后在哪里，包括本来就在那里、没有动的。
fn put_each(
    store: &Store,
    items: Vec<(PathBuf, PathBuf)>,
    copy: bool,
    label: impl Fn(&Path) -> String,
) -> Result<(Put, Vec<PathBuf>), String> {
    let mut there = vec![];
    let (mut done, mut same, mut failed) = (vec![], 0, vec![]);
    let mut into: BTreeMap<String, usize> = BTreeMap::new();
    for (from, dir) in items {
        match files::put(&from, &dir, copy) {
            Ok(Dropped::Done(op)) => {
                there.push(PathBuf::from(&op.dst));
                done.push(op);
                *into.entry(label(&dir)).or_default() += 1;
            }
            Ok(Dropped::Same | Dropped::Already) => {
                there.push(dir.join(from.file_name().unwrap_or_default()));
                same += 1
            }
            Err(e) => failed.push(format!("{}：{e}", from.file_name().unwrap_or_default().to_string_lossy())),
        }
    }
    if !done.is_empty() {
        store.db().log_ops(&done)?;
    }
    let mut parts = vec![];
    if !done.is_empty() {
        let verb = if copy { "复制" } else { "移入" };
        // 只有一个时直接说名字，好认
        let what = |n: usize| match &done[..] {
            [op] => Path::new(&op.src).file_name().unwrap_or_default().to_string_lossy().into_owned(),
            _ => format!("{n} 项"),
        };
        let places: Vec<_> = into.iter().map(|(dir, n)| format!("{dir} {}", what(*n)).trim_start().to_string()).collect();
        parts.push(format!("已{verb} {}", places.join("、")));
    }
    if same > 0 {
        parts.push(format!("{same} 项已经在里面，没有动"));
    }
    parts.extend(failed.into_iter().map(|f| format!("没放进去 {f}")));
    Ok((Put { said: parts.join("；"), undo: !done.is_empty() }, there))
}

#[tauri::command(async)]
pub fn workspace_drop(
    store: State<'_, Store>,
    paths: Vec<PathBuf>,
    folder: Option<PathBuf>,
    copy: bool,
) -> Result<Put, String> {
    let dir = inside(&workspace(&store)?, folder.as_deref())?;
    put_all(&store, paths.into_iter().map(|p| (p, dir.clone())).collect(), copy, |_| String::new())
}

fn study_root(store: &Store) -> Result<PathBuf, String> {
    let root = PathBuf::from(store.db().get("study_root").ok_or("还没有选择学习文件夹")?);
    if root.is_dir() {
        Ok(root)
    } else {
        Err("找不到学习文件夹，可能被移动或改名了".into())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Study {
    courses: Vec<Course>,
}

#[tauri::command(async)]
pub fn study_list(store: State<'_, Store>) -> Result<Study, String> {
    let root = study_root(&store)?;
    let courses = store.db().study(&root)?;
    Ok(Study { courses })
}

/// 能直接打开的只有文档；程序和脚本改成在文件夹里显示，免得点错就运行了。
#[tauri::command(async)]
pub fn study_open(store: State<'_, Store>, path: PathBuf) -> Result<(), String> {
    let path = inside(&study_root(&store)?, Some(&path))?;
    let ext = path.extension().unwrap_or_default().to_ascii_lowercase();
    const RUNS: &[&str] = &[
        "exe", "com", "scr", "msi", "bat", "cmd", "ps1", "vbs", "vbe", "js", "jse", "wsf", "wsh", "hta", "lnk", "url", "reg", "jar",
        "py", "pyw", "msc", "cpl", "pif", "appref-ms",
    ];
    if path.is_dir() || RUNS.iter().any(|e| ext == *e) {
        win32::reveal(&path)
    } else {
        win32::open(&path)
    }
    .map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn study_reveal(store: State<'_, Store>, path: Option<PathBuf>) -> Result<(), String> {
    let path = inside(&study_root(&store)?, path.as_deref())?;
    win32::reveal(&path).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn study_read(store: State<Store>, id: i64, on: bool) -> Result<(), String> {
    store.db().mark_read(id, on)
}

/// 一个 Tutorial 或 Lab 对应哪些课件。空列表是「不用等课件」，不给就恢复自动配对。
#[tauri::command]
pub fn study_link(store: State<Store>, id: i64, chapters: Option<Vec<i64>>) -> Result<(), String> {
    match chapters {
        Some(c) => store.db().set_link(id, &c),
        None => store.db().clear_link(id),
    }
}

#[tauri::command]
pub fn study_reject(store: State<Store>, id: i64, chapters: Vec<i64>) -> Result<(), String> {
    store.db().reject_link(id, &chapters)
}

/// 整门课错开几份课件；`on` 为假是「不用」，同样的不再问。
#[tauri::command]
pub fn study_offset(store: State<Store>, id: i64, role: Role, by: i32, on: bool) -> Result<(), String> {
    if on {
        store.db().set_offset(id, role, by)
    } else {
        store.db().decline_offset(id, role, by)
    }
}

#[tauri::command(async)]
pub fn study_create(
    store: State<'_, Store>,
    dock: State<'_, Arc<Dock>>,
    name: String,
    tutorial: bool,
    lab: bool,
) -> Result<(), String> {
    study::create_course(&study_root(&store)?, &name, tutorial, lab)?;
    dock.notify();
    Ok(())
}

fn course(store: &Store, id: i64) -> Result<Course, String> {
    let root = study_root(store)?;
    let all = store.db().study(&root)?;
    all.into_iter().find(|c| c.id == id).ok_or("找不到这门课，可能刚被移走了".into())
}

fn ensure(dir: PathBuf) -> Result<PathBuf, String> {
    std::fs::create_dir_all(&dir).map_err(|e| format!("建不了文件夹：{e}"))?;
    Ok(dir)
}

#[tauri::command(async)]
pub fn study_add_folder(store: State<'_, Store>, id: i64, role: Role) -> Result<(), String> {
    ensure(study::folder_for(&course(&store, id)?, role)).map(|_| ())
}

#[tauri::command(async)]
pub fn study_folder_role(store: State<'_, Store>, id: i64, folder: String, role: Role) -> Result<(), String> {
    store.db().set_folder_role(id, &folder, role)
}

/// 放进一门课。指定了 `role` 就放到那一类，否则按每个文件的名字分，看不出来的算课件。
#[tauri::command(async)]
pub fn study_drop(
    store: State<'_, Store>,
    paths: Vec<PathBuf>,
    id: i64,
    role: Option<Role>,
    copy: bool,
) -> Result<Put, String> {
    let course = course(&store, id)?;
    let mut items = vec![];
    for p in paths {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let role = role.or_else(|| role_of(&name)).unwrap_or(Role::Chapter);
        items.push((p, ensure(study::folder_for(&course, role))?));
    }
    put_all(&store, items, copy, |dir| dir.file_name().unwrap_or_default().to_string_lossy().into_owned())
}

#[tauri::command(async)]
pub fn note_read(store: State<'_, Store>, id: i64) -> Result<Option<Note>, String> {
    let root = study_root(&store)?;
    store.db().note(&root, id)
}

/// `stamp` 是上次读到或存下时的样子，对不上说明文件在别处改过，会另存一份。
#[tauri::command(async)]
pub fn note_save(store: State<'_, Store>, id: i64, text: String, stamp: Option<String>) -> Result<Saved, String> {
    let root = study_root(&store)?;
    store.db().save_note(&root, id, &text, stamp.as_deref())
}

#[tauri::command(async)]
pub fn note_clear(store: State<'_, Store>, id: i64) -> Result<(), String> {
    let root = study_root(&store)?;
    store.db().clear_note(&root, id)
}

/// 放进回收站。`file` 是笔记文件的编号。
#[tauri::command(async)]
pub fn note_delete(store: State<'_, Store>, file: i64) -> Result<(), String> {
    let root = study_root(&store)?;
    store.db().delete_note(&root, file)
}

/// 把自己的文件放进笔记文件夹，记在这份课件名下。
#[tauri::command(async)]
pub fn note_drop(store: State<'_, Store>, paths: Vec<PathBuf>, id: i64, copy: bool) -> Result<Put, String> {
    if paths.iter().any(|p| p.is_dir()) {
        return Err("笔记只能放文件，不能放文件夹".into());
    }
    let root = study_root(&store)?;
    let dir = ensure(store.db().note_dir(&root, id)?)?;
    let (said, there) = put_each(&store, paths.into_iter().map(|p| (p, dir.clone())).collect(), copy, |_| "笔记".into())?;
    store.db().attach(&root, id, &there, false)?;
    Ok(said)
}

#[tauri::command(async)]
pub fn homework_list(store: State<'_, Store>, id: i64) -> Result<Contents, String> {
    let root = study_root(&store)?;
    let db = store.db();
    db.homework(&root, id)
}

#[tauri::command(async)]
pub fn homework_reveal(store: State<'_, Store>, id: i64) -> Result<(), String> {
    let root = study_root(&store)?;
    let dir = store.db().make_homework_dir(&root, id)?;
    win32::reveal(&dir).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn homework_drop(store: State<'_, Store>, paths: Vec<PathBuf>, id: i64, area: Area, copy: bool) -> Result<Put, String> {
    let root = study_root(&store)?;
    let dir = store.db().homework_area(&root, id, area)?;
    let label = if area == Area::Questions { "题目" } else { "我的作业" };
    put_all(&store, paths.into_iter().map(|p| (p, dir.clone())).collect(), copy, |_| label.into())
}

#[derive(Serialize)]
pub struct Undone {
    /// 放回原处的
    back: usize,
    /// 当时是复制进来的，副本进了回收站
    binned: usize,
    /// 没撤成的，带着原因
    failed: Vec<String>,
    /// 没撤成的里有等一下能再试的
    again: bool,
}

#[tauri::command(async)]
pub fn undo_drop(store: State<'_, Store>) -> Result<Undone, String> {
    let ops = store.db().last_ops()?;
    let (mut back, mut binned, mut failed, mut again) = (0, 0, vec![], false);
    for op in &ops {
        // 文件正被别的程序占用时留着记录，关掉后还能再撤；其他原因不会好转，不再挡住更早的记录
        let mut retry = false;
        match files::undo(op) {
            Ok(()) if op.moved => back += 1,
            Ok(()) => binned += 1,
            Err(e) => {
                retry = matches!(e.raw_os_error(), Some(5 | 32 | 33));
                let name = Path::new(&op.dst).file_name().unwrap_or_default().to_string_lossy().into_owned();
                let why = if retry { "正被别的程序使用，关掉后再撤".into() } else { e.to_string() };
                failed.push(format!("{name}：{why}"));
            }
        }
        again |= retry;
        if !retry {
            store.db().mark_undone(op.id)?;
        }
    }
    Ok(Undone { back, binned, failed, again })
}

//! 界面能调用的操作。
use crate::{
    dock::{Blocks, Bubble, Dock, Opened},
    notices::Notices,
    shortcuts::{self, Binding},
    Store,
};
use glassdesk_core::{
    drag_out::Kind,
    autohide::OpenedBy,
    db::{Assignment, Exam, Memo},
    files::{self, Dropped, Entry},
    geometry::Shape,
    home::Home,
    homework::{Area, Contents},
    names::{role_of, Role},
    notes::{Note, Saved},
    school,
    sem::{Place, School, Sem},
    shelves,
    study::{self, Course},
    term::{Dates, Plan},
    win32,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::Arc,
};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_autostart::ManagerExt;

/// 现在的学习文件夹看着就在一个学校文件夹里
#[derive(Serialize)]
pub struct Fit {
    root: PathBuf,
    year: u32,
    num: u32,
}

fn now() -> chrono::NaiveDateTime {
    chrono::Local::now().naive_local()
}

fn place(store: &Store) -> Result<Place, String> {
    store.db().place(now())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppState {
    settings: BTreeMap<String, String>,
    /// 现在的学期；假期里是刚结束的那个
    sem: Sem,
    /// 已经添加、还没开学的
    next: Option<Sem>,
    /// 学习、待办和作业用哪一个，假期里为空
    active: Option<i64>,
    school: Option<School>,
    fit: Option<Fit>,
    shortcuts: Vec<Binding>,
    autostart: bool,
    exams: Vec<Exam>,
    memos: Vec<Memo>,
    assignments: Vec<Assignment>,
    /// 学习文件夹里有哪些课
    courses: Vec<String>,
    version: &'static str,
}

#[tauri::command]
pub fn app_state(app: AppHandle, store: State<Store>) -> Result<AppState, String> {
    let (settings, place, school, fit, exams, memos, assignments) = {
        let db = store.db();
        let place = db.place(now())?;
        let fit = db.school_fit(&place).map(|(root, year, num)| Fit { root, year, num });
        let assignments = place.active.map(|id| db.assignments(id)).transpose()?.unwrap_or_default();
        (db.settings()?, place.clone(), db.school(), fit, db.exams(place.exams_in())?, db.memos()?, assignments)
    };
    let courses = place.active().and_then(|s| s.folder.as_ref()).map(|r| study::course_names(Path::new(r))).unwrap_or_default();
    Ok(AppState {
        courses,
        settings,
        sem: place.sem,
        next: place.next,
        active: place.active,
        school,
        fit,
        shortcuts: shortcuts::list(&app),
        autostart: app.autolaunch().is_enabled().unwrap_or(false),
        exams,
        memos,
        assignments,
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
    if key.starts_with("sem_") || key.starts_with("shelf_") || key == "school_root" || key == "school_sems" {
        return Err("学期和学校文件夹要在各自的页面修改".into());
    }
    store.db().set(&key, &value)?;
    match key.as_str() {
        "edge" | "pill_pos" => dock.relayout(),
        "glass" => dock.refresh_backdrop(),
        "notify_exam" | "notify_assignment" | "notify_memo" => notices.changed(),
        "theme" => crate::apply_theme(&app, Some(&value)),
        _ => {}
    }
    dock.notify();
    Ok(())
}

/// 只算日期，不保存。填的时候边改边看。
#[tauri::command]
pub fn sem_dates(plan: Plan) -> Result<Dates, String> {
    plan.dates()
}

#[tauri::command]
pub fn sem_save(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, id: i64, plan: Option<Plan>) -> Result<(), String> {
    store.db().save_plan(id, plan.as_ref())?;
    notices.changed();
    dock.notify();
    Ok(())
}

/// 新学期在哪里：按学年管理时是第几年第几个学期，否则是选好的文件夹。
#[derive(Deserialize)]
#[serde(untagged)]
pub enum At {
    School { year: u32, num: u32 },
    Folder { folder: PathBuf },
}

#[tauri::command(async)]
pub fn sem_add(store: State<'_, Store>, dock: State<'_, Arc<Dock>>, notices: State<'_, Notices>, at: At, plan: Plan) -> Result<(), String> {
    plan.dates()?;
    let school = store.db().school();
    let (which, folder) = match (at, school) {
        (At::School { year, num }, Some(s)) => {
            let root = Path::new(&s.root);
            school::create(root, &s.sems)?;
            (Some((year, num)), school::find(root, year, num).ok_or("学校文件夹里没有这个学期，先在设置里改年数")?)
        }
        (At::School { .. }, None) => return Err("还没有选学校文件夹".into()),
        (At::Folder { folder }, _) if folder.is_dir() => (None, folder),
        (At::Folder { .. }, _) => return Err("找不到这个文件夹".into()),
    };
    store.db().add_sem(which, &folder, &plan, now())?;
    notices.changed();
    dock.notify();
    Ok(())
}

#[tauri::command]
pub fn sem_cancel(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>) -> Result<(), String> {
    store.db().cancel_next()?;
    notices.changed();
    dock.notify();
    Ok(())
}

#[tauri::command(async)]
pub fn sem_list(store: State<'_, Store>) -> Result<Vec<Sem>, String> {
    store.db().all_sems(now())
}

#[tauri::command(async)]
pub fn school_scan(root: PathBuf) -> Result<Vec<school::Year>, String> {
    school::scan(&root)
}

#[tauri::command(async)]
pub fn school_missing(root: PathBuf, sems: Vec<u32>) -> Result<Vec<String>, String> {
    school::missing(&root, &sems)
}

#[tauri::command(async)]
pub fn school_save(
    store: State<'_, Store>,
    dock: State<'_, Arc<Dock>>,
    notices: State<'_, Notices>,
    root: PathBuf,
    sems: Vec<u32>,
    year: u32,
    num: u32,
) -> Result<(), String> {
    store.db().save_school(&root, &sems, year, num, now())?;
    notices.changed();
    dock.notify();
    Ok(())
}

fn home(app: &AppHandle, name: &str, school: &str) -> Result<Home, String> {
    let documents = app.path().document_dir().map_err(|_| "找不到 Windows 的「文档」文件夹，请返回选「我自己选文件夹」")?;
    Home::plan(&documents, name, school)
}

#[derive(Serialize)]
pub struct HomePlan {
    path: PathBuf,
    /// 已经有这个文件夹了，会接着用
    exists: bool,
}

/// 只看看会建在哪里，不建。
#[tauri::command(async)]
pub fn home_plan(app: AppHandle, name: String, school: String) -> Result<HomePlan, String> {
    let path = home(&app, &name, &school)?.root;
    Ok(HomePlan { exists: path.exists(), path })
}

/// 建好全部文件夹，让各页都用它们。返回学校文件夹，学年和学期接着填。
#[tauri::command(async)]
pub fn home_make(app: AppHandle, store: State<'_, Store>, dock: State<'_, Arc<Dock>>, name: String, school: String) -> Result<PathBuf, String> {
    let home = home(&app, &name, &school)?;
    home.make()?;
    {
        let db = store.db();
        for (key, dir) in [("home_root", &home.root), ("life_root", &home.life), ("games_root", &home.games), ("workspace_root", &home.work)] {
            db.set(key, &dir.to_string_lossy())?;
        }
    }
    // 社交、音乐这些分组的文件夹也先建好；没建成的，打开那一页时会再建并说明原因
    let _ = crate::apps::sync(&app, &store);
    dock.notify();
    Ok(home.school)
}

#[tauri::command(async)]
pub fn home_reveal(store: State<'_, Store>) -> Result<(), String> {
    let root = PathBuf::from(store.db().get("home_root").ok_or("还没有建过")?);
    if !root.is_dir() {
        return Err("找不到这个文件夹，可能被移动或改名了".into());
    }
    win32::reveal(&root).map_err(|e| e.to_string())
}

/// 不按学年管理时，选一个普通的课程文件夹。
#[tauri::command]
pub fn set_study_root(store: State<Store>, dock: State<Arc<Dock>>, path: String) -> Result<(), String> {
    store.db().set_study_root(&path, now())?;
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

/// 面板里画好了和挂件一样的气泡
#[tauri::command]
pub fn panel_drawn(dock: State<Arc<Dock>>) {
    dock.put_pill_away();
}

#[tauri::command]
pub fn pill_float(dock: State<Arc<Dock>>, on: bool) {
    dock.float_pill(on);
}

/// 按住面板顶部开始拖动
#[tauri::command(async)]
pub fn panel_drag(dock: State<'_, Arc<Dock>>) {
    dock.drag_panel();
}

#[tauri::command(async)]
pub fn panel_drop(dock: State<'_, Arc<Dock>>, x: f64, y: f64) -> Option<Blocks> {
    dock.drop_panel(x, y)
}

#[tauri::command(async)]
pub fn panel_settled(dock: State<'_, Arc<Dock>>) {
    dock.settle_panel();
}

#[tauri::command]
pub fn panel_close(dock: State<Arc<Dock>>) {
    dock.close();
}

#[tauri::command]
pub fn panel_hold(dock: State<Arc<Dock>>, on: bool) {
    dock.set_hold(on);
}

/// AI 在旁边、在导航下面，还是没开。`moving` 是气泡正要开始动，停稳后再叫一次。
#[tauri::command(async)]
pub fn panel_shape(dock: State<'_, Arc<Dock>>, shape: Shape, moving: bool) {
    dock.set_shape(shape, moving);
}

#[tauri::command]
pub fn panel_pin(dock: State<Arc<Dock>>, on: bool) {
    dock.set_pinned(on);
}

#[tauri::command]
pub fn save_exam(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, exam: Exam) -> Result<(), String> {
    {
        let db = store.db();
        let sem = db.place(now())?.exams_in();
        db.save_exam(&exam, sem)?;
    }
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
pub fn save_memo(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, memo: Memo) -> Result<(), String> {
    store.db().save_memo(&memo)?;
    notices.changed();
    dock.notify();
    Ok(())
}

#[tauri::command]
pub fn delete_memo(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, id: i64) -> Result<(), String> {
    store.db().delete_memo(id)?;
    notices.changed();
    dock.notify();
    Ok(())
}

#[tauri::command]
pub fn save_assignment(store: State<Store>, dock: State<Arc<Dock>>, notices: State<Notices>, assignment: Assignment) -> Result<(), String> {
    {
        let db = store.db();
        let sem = db.place(now())?.active.ok_or("现在是假期，添加新学期后才能加作业")?;
        db.save_assignment(&assignment, sem)?;
    }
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
    /// 直接放在工作台文件夹里的，不在 Files 和 Apps 里
    loose: Vec<Entry>,
}

/// 拖进工作台的文件放在这里。
fn work_files(root: &Path) -> Result<PathBuf, String> {
    ensure(root.join(shelves::FILES))
}

fn loose(root: &Path) -> Result<Vec<Entry>, String> {
    let mut all = files::list(root).map_err(|e| format!("读不了这个文件夹：{e}"))?;
    all.retain(|e| !(e.dir && [shelves::FILES, shelves::APPS].iter().any(|n| e.name.eq_ignore_ascii_case(n))));
    Ok(all)
}

#[tauri::command(async)]
pub fn workspace_list(store: State<'_, Store>) -> Result<Workspace, String> {
    let root = workspace(&store)?;
    let entries = files::list(&work_files(&root)?).map_err(|e| format!("读不了这个文件夹：{e}"))?;
    Ok(Workspace { entries, loose: loose(&root)? })
}

/// 把原来就在工作台文件夹里的移进 Files，可以撤销。
#[tauri::command(async)]
pub fn workspace_tidy(store: State<'_, Store>) -> Result<Put, String> {
    let root = workspace(&store)?;
    let dir = work_files(&root)?;
    put_all(&store, loose(&root)?.into_iter().map(|e| (e.path, dir.clone())).collect(), false, |_| shelves::FILES.into())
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
    let path = in_study(&store, &path).or_else(|_| inside(&workspace(&store)?, Some(&path)))?;
    dock.drag_out(path, Kind::File)
}

#[tauri::command(async)]
pub fn workspace_reveal(store: State<'_, Store>, path: Option<PathBuf>) -> Result<(), String> {
    let target = inside(&workspace(&store)?, path.as_deref())?;
    win32::reveal(&target).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn recycle_bin() -> Result<(), String> {
    win32::open_recycle_bin().map_err(|e| format!("打不开回收站：{e}"))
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

/// 放完以后、记下来之前，还能补上顺便做了什么。
type Tick<'a> = &'a dyn Fn() -> Result<Option<i64>, String>;

/// 另外返回每个文件最后在哪里，包括本来就在那里、没有动的。
fn put_each(
    store: &Store,
    items: Vec<(PathBuf, PathBuf)>,
    copy: bool,
    label: impl Fn(&Path) -> String,
) -> Result<(Put, Vec<PathBuf>), String> {
    put_and(store, items, copy, label, &|| Ok(None))
}

fn put_and(
    store: &Store,
    items: Vec<(PathBuf, PathBuf)>,
    copy: bool,
    label: impl Fn(&Path) -> String,
    tick: Tick,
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
    if !there.is_empty() {
        let ticked = tick()?;
        done.iter_mut().for_each(|op| op.ticked = ticked);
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
    let root = workspace(&store)?;
    let dir = match &folder {
        Some(f) => inside(&root, Some(f))?,
        None => work_files(&root)?,
    };
    put_all(&store, paths.into_iter().map(|p| (p, dir.clone())).collect(), copy, |_| String::new())
}

/// 现在的学期的课程文件夹。
fn study_root(store: &Store) -> Result<PathBuf, String> {
    let id = place(store)?.active.ok_or("现在是假期，还没有新学期")?;
    store.db().sem_folder(id)
}

/// `path` 必须在某个学期的课程文件夹里，以前的学期也算。
fn in_study(store: &Store, path: &Path) -> Result<PathBuf, String> {
    let folders = store.db().all_folders()?;
    folders.iter().find_map(|root| inside(root, Some(path)).ok()).ok_or_else(|| {
        if path.exists() { "它不在学习文件夹里".into() } else { "找不到它，可能刚被移走了".into() }
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Study {
    courses: Vec<Course>,
}

#[tauri::command(async)]
pub fn study_list(store: State<'_, Store>, sem: Option<i64>) -> Result<Study, String> {
    let root = match sem {
        Some(id) => store.db().sem_folder(id)?,
        None => study_root(&store)?,
    };
    let courses = store.db().study(&root)?;
    Ok(Study { courses })
}

/// 能直接打开的只有文档；程序和脚本改成在文件夹里显示，免得点错就运行了。
#[tauri::command(async)]
pub fn study_open(store: State<'_, Store>, path: PathBuf) -> Result<(), String> {
    let path = in_study(&store, &path)?;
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
    let path = match path {
        Some(p) => in_study(&store, &p)?,
        None => study_root(&store)?,
    };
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
    let root = store.db().folder_of_course(id)?;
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
    let root = store.db().folder_of_file(id)?;
    store.db().note(&root, id)
}

/// `stamp` 是上次读到或存下时的样子，对不上说明文件在别处改过，会另存一份。
#[tauri::command(async)]
pub fn note_save(store: State<'_, Store>, id: i64, text: String, stamp: Option<String>) -> Result<Saved, String> {
    let root = store.db().folder_of_file(id)?;
    store.db().save_note(&root, id, &text, stamp.as_deref())
}

#[tauri::command(async)]
pub fn note_clear(store: State<'_, Store>, id: i64) -> Result<(), String> {
    let root = store.db().folder_of_file(id)?;
    store.db().clear_note(&root, id)
}

/// 放进回收站。`file` 是笔记文件的编号。
#[tauri::command(async)]
pub fn note_delete(store: State<'_, Store>, file: i64) -> Result<(), String> {
    let root = store.db().folder_of_file(file)?;
    store.db().delete_note(&root, file)
}

/// 把自己的文件放进笔记文件夹，记在这份课件名下。
#[tauri::command(async)]
pub fn note_drop(store: State<'_, Store>, paths: Vec<PathBuf>, id: i64, copy: bool) -> Result<Put, String> {
    if paths.iter().any(|p| p.is_dir()) {
        return Err("笔记只能放文件，不能放文件夹".into());
    }
    let root = store.db().folder_of_file(id)?;
    let dir = ensure(store.db().note_dir(&root, id)?)?;
    let (said, there) = put_each(&store, paths.into_iter().map(|p| (p, dir.clone())).collect(), copy, |_| "笔记".into())?;
    store.db().attach(&root, id, &there, false)?;
    Ok(said)
}

/// 看以前学期或交过的文件夹里面有什么。
#[tauri::command(async)]
pub fn study_folder(store: State<'_, Store>, path: PathBuf) -> Result<Vec<Entry>, String> {
    let dir = in_study(&store, &path)?;
    files::list(&dir).map_err(|e| format!("读不了这个文件夹：{e}"))
}

/// 提交一份 Tutorial 或 Lab，交了就算做完。
#[tauri::command(async)]
pub fn work_drop(store: State<'_, Store>, paths: Vec<PathBuf>, id: i64, copy: bool) -> Result<Put, String> {
    let root = store.db().folder_of_file(id)?;
    let (dir, question) = store.db().make_work_dir(&root, id)?;
    let same = |p: &Path| p.canonicalize().ok().zip(question.canonicalize().ok()).is_some_and(|(a, b)| a == b);
    if !copy && paths.iter().any(|p| same(p)) {
        let _ = std::fs::remove_dir(&dir);
        return Err("这是题目本身，留在原来的地方了".into());
    }
    let items = paths.into_iter().map(|p| (p, dir.clone())).collect();
    let tick = || Ok(store.db().tick_for_work(id)?.then_some(id));
    let put = put_and(&store, items, copy, |_| String::new(), &tick);
    // 一个都没放进去时，不留空文件夹；里面有东西的删不掉
    let _ = std::fs::remove_dir(&dir);
    let (put, _) = put?;
    Ok(Put { said: put.said.replacen(if copy { "已复制" } else { "已移入" }, "已提交", 1), ..put })
}

#[tauri::command(async)]
pub fn work_remove(store: State<'_, Store>, id: i64, path: PathBuf) -> Result<(), String> {
    store.db().remove_work(id, &path)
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
    // 全部撤回了，才把提交时顺便勾上的取消
    if let (true, Some(file)) = (failed.is_empty(), ops.first().and_then(|o| o.ticked)) {
        store.db().untick_after_undo(file)?;
    }
    Ok(Undone { back, binned, failed, again })
}

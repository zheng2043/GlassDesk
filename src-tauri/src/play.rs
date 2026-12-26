//! 游戏页：列出、启动、计时。
use crate::{apps, commands::Put, dock::Dock, Store};
use base64::Engine;
use glassdesk_core::{
    db::FileOp,
    drag_out::Kind,
    files::{self, Dropped},
    games::{self, Game, Pending, Session, Step, Watch},
    gone::{self, Item},
    presence::Presence,
    shell,
};
use serde::Serialize;
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    sync::{Arc, Condvar, Mutex, MutexGuard},
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager, State};

/// 多久看一次游戏还在不在
const LOOK: Duration = Duration::from_secs(4);
/// 看游戏还在不在时，最多等硬盘多久
pub const PATIENCE: Duration = Duration::from_secs(3);
const SAVE_SECONDS: i64 = 60;

struct Playing {
    game: i64,
    /// 开始时间，作为这次游玩的名字
    id: String,
    watch: Watch,
    session: Session,
    pending: Pending,
}

#[derive(Default)]
struct Inner {
    now: Vec<Playing>,
    /// 启动了却没找到进程的游戏
    lost: Vec<i64>,
    icons: HashMap<(PathBuf, Option<String>), String>,
    /// 今天全部游戏的时间，同时开着几个也只算一份
    all: Pending,
}

#[derive(Default)]
struct Shared {
    inner: Mutex<Inner>,
    wake: Condvar,
}

pub struct Play(Arc<Shared>);

fn stamp() -> (String, String) {
    let now = chrono::Local::now();
    (now.format("%Y-%m-%dT%H:%M:%S").to_string(), now.format("%Y-%m-%d").to_string())
}

impl Shared {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn save(app: &AppHandle, p: &mut Playing) {
    let store = app.state::<Store>();
    let db = store.db();
    for (day, seconds) in p.pending.take() {
        let _ = db.add_play(p.game, &p.id, &day, seconds);
    }
}

fn save_all(app: &AppHandle, all: &mut Pending) {
    let store = app.state::<Store>();
    let db = store.db();
    for (day, seconds) in all.take() {
        let _ = db.add_play_day(&day, seconds);
    }
}

impl Play {
    /// 没有游戏在运行时，这个线程一直睡着，不占处理器。
    pub fn start(app: &AppHandle) -> Play {
        let shared = Arc::new(Shared::default());
        let (me, app) = (shared.clone(), app.clone());
        thread::spawn(move || {
            let mut last = Instant::now();
            loop {
                {
                    let mut s = me.lock();
                    if s.now.is_empty() {
                        while s.now.is_empty() {
                            s = me.wake.wait(s).unwrap_or_else(|e| e.into_inner());
                        }
                        last = Instant::now();
                    }
                }
                thread::sleep(LOOK);
                let all = shell::processes(true);
                let elapsed = last.elapsed().as_secs_f64().round() as i64;
                last = Instant::now();
                let day = stamp().1;
                let mut s = me.lock();
                let (mut lost, mut steps) = (vec![], vec![]);
                let before = s.now.len();
                s.now.retain_mut(|p| {
                    let running = p.watch.running(&all);
                    let step = p.session.step(running, elapsed);
                    steps.push(step);
                    match step {
                        Step::Count(n) => {
                            p.pending.add(&day, n);
                            if p.pending.seconds() >= SAVE_SECONDS {
                                save(&app, p);
                            }
                            true
                        }
                        Step::Idle => true,
                        Step::Ended => {
                            save(&app, p);
                            false
                        }
                        Step::NotFound => {
                            lost.push(p.game);
                            false
                        }
                    }
                });
                let ended = s.now.len() != before;
                s.all.add(&day, games::together(&steps));
                if ended || s.all.seconds() >= SAVE_SECONDS {
                    save_all(&app, &mut s.all);
                }
                s.lost.extend(lost);
                drop(s);
                if ended {
                    app.state::<Arc<Dock>>().notify();
                }
            }
        });
        Play(shared)
    }

    /// 退出前把还没存的时间存下。
    pub fn finish(&self, app: &AppHandle) {
        let mut s = self.0.lock();
        for p in &mut s.now {
            save(app, p);
        }
        save_all(app, &mut s.all);
    }
}

fn root(store: &Store) -> Result<PathBuf, String> {
    let root = PathBuf::from(store.db().get("games_root").ok_or("还没有选择游戏文件夹")?);
    if root.is_dir() {
        Ok(root)
    } else {
        Err("找不到游戏文件夹，可能被移动或改名了".into())
    }
}

/// 先问完文件夹再要数据库。写在一行里会自己等自己，整个 App 卡死。
fn all_games(store: &Store) -> Result<(PathBuf, Vec<Game>), String> {
    let root = root(store)?;
    let all = store.db().games(&root, &stamp().1)?;
    Ok((root, all))
}

fn find(store: &Store, id: i64) -> Result<(PathBuf, Game), String> {
    let (root, all) = all_games(store)?;
    all.into_iter().find(|g| g.id == id).map(|g| (root, g)).ok_or("找不到这个游戏，可能刚被移走了".into())
}

#[derive(Serialize)]
pub struct Row {
    #[serde(flatten)]
    game: Game,
    /// off、starting、playing，或 lost：启动了但没认出进程，所以没计时
    state: &'static str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Games {
    games: Vec<Row>,
    /// 今天全部游戏一共多少秒
    today: i64,
}

#[tauri::command(async)]
pub fn games_list(store: State<'_, Store>, play: State<'_, Play>) -> Result<Games, String> {
    let root = root(&store)?;
    let day = stamp().1;
    let (list, saved) = {
        let mut db = store.db();
        (db.games(&root, &day)?, db.play_day(&day)?)
    };
    let s = play.0.lock();
    let games = list
        .into_iter()
        .map(|mut game| {
            let now = s.now.iter().find(|p| p.game == game.id);
            if let Some(p) = now {
                let more = p.pending.seconds();
                game.total += more;
                game.today += p.pending.of(&day);
                game.last += more;
            }
            let state = match now {
                Some(p) if p.session.seen => "playing",
                Some(_) => "starting",
                None if s.lost.contains(&game.id) => "lost",
                None => "off",
            };
            Row { game, state }
        })
        .collect();
    Ok(Games { games, today: saved + s.all.of(&day) })
}

fn png(side: u32, px: &[u8]) -> Result<Vec<u8>, png::EncodingError> {
    let mut out = vec![];
    let mut e = png::Encoder::new(&mut out, side, side);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    e.write_header()?.write_image_data(px)?;
    Ok(out)
}

pub fn data_url((side, px): shell::Picture) -> Result<String, String> {
    let image = png(side, &px).map_err(|e| e.to_string())?;
    Ok(as_url("png", &image))
}

fn as_url(kind: &str, bytes: &[u8]) -> String {
    format!("data:image/{kind};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// 用户换过的图标都放在这里
fn icon_dir(app: &AppHandle) -> Result<PathBuf, String> {
    Ok(app.path().app_data_dir().map_err(|e| e.to_string())?.join("icons"))
}

#[tauri::command(async)]
pub fn game_icon(app: AppHandle, store: State<'_, Store>, play: State<'_, Play>, id: i64) -> Result<String, String> {
    let (_, game) = find(&store, id)?;
    let key = (game.path.clone(), game.icon.clone());
    if let Some(done) = play.0.lock().icons.get(&key) {
        return Ok(done.clone());
    }
    let own = || Some(as_url("png", &std::fs::read(icon_dir(&app).ok()?.join(game.icon.as_ref()?)).ok()?));
    let url = match own() {
        Some(url) => url,
        None => data_url(shell::icon(&game.path, store_dir(&game.path).as_deref()).ok_or("没有图标")?)?,
    };
    play.0.lock().icons.insert(key, url.clone());
    Ok(url)
}

/// 读一张用户选的图，交给界面裁成方形。图标文件和程序里取最合适的一张。
#[tauri::command(async)]
pub fn game_picture(path: PathBuf) -> Result<String, String> {
    let kind = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let mime = match kind.as_str() {
        "ico" | "exe" | "dll" => return data_url(shell::extract(&path, 0).ok_or("这个文件里没有图标")?),
        "jpg" | "jpeg" => "jpeg",
        "png" | "webp" | "bmp" | "gif" => &kind,
        _ => return Err("只能选图片、.ico 或 .exe".into()),
    };
    if std::fs::metadata(&path).map_err(|e| e.to_string())?.len() > 30 << 20 {
        return Err("这张图太大了，换一张 30 MB 以内的".into());
    }
    Ok(as_url(mime, &std::fs::read(&path).map_err(|e| format!("读不了这张图：{e}"))?))
}

/// 换图标：只在 App 自己的文件夹里存一份，不动游戏和原图。不给图就恢复游戏自己的。
#[tauri::command(async)]
pub fn game_set_icon(app: AppHandle, store: State<'_, Store>, id: i64, image: Option<String>) -> Result<(), String> {
    let dir = icon_dir(&app)?;
    let file = match image {
        Some(url) => {
            let text = url.strip_prefix("data:image/png;base64,").ok_or("图片格式不对")?;
            let bytes = base64::engine::general_purpose::STANDARD.decode(text).map_err(|e| e.to_string())?;
            if !bytes.starts_with(b"\x89PNG") || bytes.len() > 4 << 20 {
                return Err("图片格式不对".into());
            }
            let name = format!("{id}-{}.png", chrono::Local::now().timestamp_millis());
            std::fs::create_dir_all(&dir).and_then(|()| std::fs::write(dir.join(&name), bytes)).map_err(|e| format!("存不了图标：{e}"))?;
            Some(name)
        }
        None => None,
    };
    if let Some(old) = store.db().set_game_icon(id, file.as_deref())? {
        let _ = std::fs::remove_file(dir.join(old));
    }
    Ok(())
}

fn store_link(link: &str) -> Option<PathBuf> {
    let epic = || games::epic_dir(&shell::epic_manifests()?, link);
    shell::steam_root().and_then(|s| games::steam_dir(&s, link)).or_else(epic)
}

/// Steam 或 Epic 把这个游戏装在哪里。
fn store_dir(path: &Path) -> Option<PathBuf> {
    let link = match path.extension()?.to_string_lossy().to_lowercase().as_str() {
        "url" => shell::url_field(path, "URL")?,
        "lnk" => shell::read_link(path).ok()?.args,
        _ => return None,
    };
    store_link(&link)
}

/// 从快捷方式看出游戏装在哪里，用来认它的进程。返回文件夹和愿意等多少秒。
fn place(root: &Path, path: &Path) -> (Option<PathBuf>, i64) {
    const SHORT: i64 = 180;
    // Steam 和 Epic 可能先更新再启动
    const LONG: i64 = 1800;
    if let Some(dir) = store_dir(path) {
        return (Some(dir), LONG);
    }
    let target = match path.extension().unwrap_or_default().to_string_lossy().to_lowercase().as_str() {
        "lnk" => shell::read_link(path).ok().map(|l| l.target).filter(|t| !t.as_os_str().is_empty()),
        "exe" => Some(path.into()),
        _ => None,
    };
    (target.and_then(|t| games::own_dir(&t, root).or(Some(t))), SHORT)
}

#[tauri::command(async)]
pub fn game_start(app: AppHandle, store: State<'_, Store>, play: State<'_, Play>, id: i64) -> Result<(), String> {
    let (root, game) = find(&store, id)?;
    let (dir, patience) = place(&root, &game.path);
    let pid = shell::launch(&game.path).map_err(|e| format!("启动不了：{e}"))?;
    let mut s = play.0.lock();
    s.lost.retain(|g| *g != id);
    // 已经在玩时又点了一次，通常只是把它叫到前面，不另算一次
    if let Some(p) = s.now.iter_mut().find(|p| p.game == id) {
        p.watch.family.extend(pid);
    } else {
        let watch = Watch { exe: game.exe, dir, family: pid.into_iter().collect() };
        s.now.push(Playing { game: id, id: stamp().0, watch, session: Session::new(patience), pending: Pending::default() });
        play.0.wake.notify_all();
    }
    drop(s);
    app.state::<Arc<Dock>>().close();
    Ok(())
}

/// 快捷方式放进游戏文件夹；拖来的是程序时只建快捷方式，因为单独挪走程序会让游戏打不开。
#[tauri::command(async)]
pub fn game_add(store: State<'_, Store>, paths: Vec<PathBuf>, copy: bool) -> Result<Put, String> {
    let root = root(&store)?;
    let (mut done, mut same, mut failed) = (vec![], 0, vec![]);
    for p in paths {
        let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let kind = p.extension().unwrap_or_default().to_string_lossy().to_lowercase();
        let r = match kind.as_str() {
            // 公共桌面上的快捷方式不让移动，改成复制
            "lnk" | "url" => files::put(&p, &root, copy).or_else(|e| match e.kind() {
                std::io::ErrorKind::PermissionDenied if !copy => files::put(&p, &root, true),
                _ => Err(e),
            }),
            "exe" if p.starts_with(&root) => Ok(Dropped::Already),
            "exe" => link_to(&p, &root),
            _ => Err(std::io::Error::other("只能放快捷方式或 .exe")),
        };
        match r {
            Ok(Dropped::Done(op)) => done.push(op),
            Ok(_) => same += 1,
            Err(e) => failed.push(format!("没加进去 {name}：{e}")),
        }
    }
    if !done.is_empty() {
        store.db().log_ops(&done)?;
    }
    let mut parts = vec![];
    if !done.is_empty() {
        parts.push(match &done[..] {
            [op] => format!("已添加 {}", games::title(Path::new(&op.dst))),
            _ => format!("已添加 {} 个游戏", done.len()),
        });
    }
    if same > 0 {
        parts.push(format!("{same} 个已经在里面"));
    }
    parts.extend(failed);
    Ok(Put { said: parts.join("；"), undo: !done.is_empty() })
}

fn link_to(exe: &Path, root: &Path) -> std::io::Result<Dropped> {
    let mut name = exe.file_stem().unwrap_or_default().to_os_string();
    name.push(".lnk");
    let first = root.join(&name);
    if shell::read_link(&first).is_ok_and(|l| l.target == exe) {
        return Ok(Dropped::Same);
    }
    let link = files::free_name(root, Path::new(&name));
    shell::make_link(exe, &link)?;
    let (dst_size, dst_mtime) = files::stamp(&link)?;
    let text = |p: &Path| p.to_string_lossy().into_owned();
    Ok(Dropped::Done(FileOp { id: 0, moved: false, src: text(exe), dst: text(&link), dst_size, dst_mtime, ticked: None }))
}

/// 哪些游戏不在了，和有没有还没等到结果的。慢的硬盘最多等 3 秒，这期间图标照常显示。
#[tauri::command(async)]
pub fn games_gone(store: State<'_, Store>) -> Result<(Vec<(i64, Presence)>, bool), String> {
    let (_, all) = all_games(&store)?;
    Ok(gone::find(all.into_iter().map(|g| (g.id, Item::File(g.path))).collect(), PATIENCE))
}

/// 把已经没用的快捷方式放进回收站。时长留着，以后同名的再加进来接着算。
#[tauri::command(async)]
pub fn game_remove(store: State<'_, Store>, id: i64) -> Result<(), String> {
    let (_, game) = find(&store, id)?;
    // 只收快捷方式，程序本身绝不碰
    if !game.path.extension().is_some_and(|e| e.eq_ignore_ascii_case("lnk") || e.eq_ignore_ascii_case("url")) {
        return Err("它不是快捷方式，请在文件夹里处理".into());
    }
    files::to_bin(&game.path).map_err(|e| format!("移除不了：{e}"))
}

/// 拖出去的是一份快捷方式，游戏留在面板里，时长也还在。
#[tauri::command(async)]
pub fn game_drag(app: AppHandle, store: State<'_, Store>, dock: State<'_, Arc<Dock>>, id: i64) -> Result<(), String> {
    let (_, game) = find(&store, id)?;
    let link = apps::out_dir(&app, &game.name, |dir, name| shell::keep_link(&game.path, dir, name))?;
    dock.drag_out(link, Kind::Shortcut)
}

#[tauri::command(async)]
pub fn game_reveal(store: State<'_, Store>, id: Option<i64>) -> Result<(), String> {
    let path = match id {
        Some(id) => find(&store, id)?.1.path,
        None => root(&store)?,
    };
    glassdesk_core::win32::reveal(&path).map_err(|e| e.to_string())
}

/// 开着的窗口，让用户指认哪个是游戏。
#[tauri::command(async)]
pub fn game_windows() -> Vec<(String, String)> {
    shell::open_windows()
}

/// `exe` 为空时恢复自动辨认。游戏正开着，就从现在开始计时。
#[tauri::command(async)]
pub fn game_exe(store: State<'_, Store>, play: State<'_, Play>, id: i64, exe: Option<String>) -> Result<(), String> {
    store.db().set_game_exe(id, exe.as_deref())?;
    let mut s = play.0.lock();
    s.lost.retain(|g| *g != id);
    if let Some(p) = s.now.iter_mut().find(|p| p.game == id) {
        p.watch.exe = exe;
    } else if exe.is_some() {
        let watch = Watch { exe, ..Default::default() };
        s.now.push(Playing { game: id, id: stamp().0, watch, session: Session::new(20), pending: Pending::default() });
        play.0.wake.notify_all();
    }
    Ok(())
}

#[tauri::command(async)]
pub fn game_adjust(store: State<'_, Store>, id: i64, minutes: i64) -> Result<(), String> {
    store.db().adjust_play(id, &stamp().0, minutes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use glassdesk_core::{db::Db, once::Once};

    /// 0.15.1 和 0.16.0 在这里卡死过：打开游戏页以后，别的页也读不出来
    #[test]
    fn looking_for_games_leaves_the_database_free() {
        let dir = std::env::temp_dir().join(format!("gd-play-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("Hades.url"), "[InternetShortcut]\r\nURL=steam://rungameid/1145360\r\n").unwrap();
        let store = Store(Once::new(Db::memory().unwrap()));
        assert!(all_games(&store).is_err());
        store.db().set("games_root", &dir.to_string_lossy()).unwrap();
        let (root, all) = all_games(&store).unwrap();
        assert_eq!((root, all.len()), (dir.clone(), 1));
        assert!(find(&store, all[0].id).is_ok());
        assert!(store.db().get("games_root").is_some());
        std::fs::remove_dir_all(dir).unwrap();
    }
}

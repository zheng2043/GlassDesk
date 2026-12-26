//! 游戏列表和游玩时长。文件夹里有什么游戏就列什么，数据库只记时长。
use crate::{
    db::{err, Db, Result},
    names::natural,
    study::disk_id,
};
use rusqlite::params;
use serde::Serialize;
use std::{
    collections::{BTreeMap, HashSet},
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Game {
    pub id: i64,
    pub name: String,
    pub path: PathBuf,
    /// 用户指认的游戏进程
    pub exe: Option<String>,
    /// 用户换过的图标，存在 App 自己的文件夹里
    pub icon: Option<String>,
    /// 都是秒
    pub total: i64,
    pub today: i64,
    pub last: i64,
}

fn ext(p: &Path) -> String {
    p.extension().unwrap_or_default().to_string_lossy().to_ascii_lowercase()
}
fn stem(p: &Path) -> String {
    p.file_stem().unwrap_or_default().to_string_lossy().into_owned()
}
fn plain(s: &str) -> String {
    s.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// 卸载程序、安装包和报错工具不是游戏。
pub(crate) fn is_tool(name: &str) -> bool {
    let n = name.to_lowercase();
    ["unins", "卸载", "setup", "redist", "crash", "directx", "dxweb", "report"].iter().any(|w| n.contains(w))
}

/// 一个游戏自己的文件夹里哪个是主程序。看不出来时返回空，不乱猜。
fn main_exe(dir: &Path) -> Option<PathBuf> {
    let exes: Vec<PathBuf> =
        fs::read_dir(dir).ok()?.flatten().map(|e| e.path()).filter(|p| ext(p) == "exe" && !is_tool(&stem(p))).collect();
    let folder = plain(&dir.file_name()?.to_string_lossy());
    let same = |p: &&PathBuf| {
        let n = plain(&stem(p));
        n.len() > 2 && (n.contains(&folder) || folder.contains(&n))
    };
    exes.iter().filter(same).min_by_key(|p| p.as_os_str().len()).or(if exes.len() == 1 { exes.first() } else { None }).cloned()
}

/// 图标文件不见时，从安装文件夹里找一个最像主程序的来取图标：先看名字，再看大小。
pub fn icon_exe(dir: &Path) -> Option<PathBuf> {
    let folder = plain(&dir.file_name()?.to_string_lossy());
    let (mut todo, mut best, mut left) = (vec![(dir.to_path_buf(), 0)], None, 3000);
    while let Some((d, depth)) = todo.pop() {
        for e in fs::read_dir(d).into_iter().flatten().flatten() {
            left -= 1;
            if left < 0 {
                return best.map(|(_, p)| p);
            }
            let (p, Ok(m)) = (e.path(), e.metadata()) else { continue };
            if m.is_dir() && depth < 3 {
                todo.push((p, depth + 1));
            } else if m.is_file() && ext(&p) == "exe" && !is_tool(&stem(&p)) && !is_launcher(&stem(&p)) {
                let n = plain(&stem(&p));
                let score = (n.len() > 2 && (n.contains(&folder) || folder.contains(&n)), m.len());
                if best.as_ref().is_none_or(|(b, _)| score > *b) {
                    best = Some((score, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

/// 快捷方式显示的名字
pub fn title(p: &Path) -> String {
    let mut s = stem(p);
    for tail in [" - Shortcut", " - 快捷方式", ".exe"] {
        s = s.strip_suffix(tail).map(str::to_string).unwrap_or(s);
    }
    s
}

/// (名字, 相对路径, 完整路径)
fn found(root: &Path) -> std::io::Result<Vec<(String, String, PathBuf)>> {
    let mut out = vec![];
    for e in fs::read_dir(root)?.flatten() {
        let (path, file) = (e.path(), e.file_name().to_string_lossy().into_owned());
        let Ok(m) = e.metadata() else { continue };
        if crate::files::hidden(&file, &m) {
            continue;
        }
        if path.is_dir() {
            if let Some(exe) = main_exe(&path) {
                let rel = format!("{file}/{}", exe.file_name().unwrap_or_default().to_string_lossy());
                out.push((file, rel, exe));
            }
        } else if ["exe", "lnk", "url"].contains(&ext(&path).as_str()) && !is_tool(&stem(&path)) {
            out.push((title(&path), file, path));
        }
    }
    out.sort_by(|a, b| natural(&a.0, &b.0));
    out.truncate(200);
    Ok(out)
}

impl Db {
    pub fn games(&mut self, root: &Path, today: &str) -> Result<Vec<Game>> {
        let here = found(root).map_err(|e| format!("读不了游戏文件夹：{e}"))?;
        let mut out = vec![];
        for (name, file, path) in &here {
            let id = self.game_id(file, path, &here)?;
            let (exe, icon) =
                self.0.query_row("SELECT exe, icon FROM game WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
            let (total, day): (i64, i64) = self
                .0
                .query_row(
                    "SELECT coalesce(sum(seconds), 0), coalesce(sum(CASE WHEN day = ?2 THEN seconds END), 0) FROM play WHERE game = ?1",
                    params![id, today],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .map_err(err)?;
            let last = self
                .0
                .query_row(
                    "SELECT coalesce(sum(seconds), 0) FROM play WHERE game = ?1 AND session =
                     (SELECT max(session) FROM play WHERE game = ?1 AND session NOT LIKE 'manual%')",
                    [id],
                    |r| r.get(0),
                )
                .map_err(err)?;
            out.push(Game { id, name: name.clone(), path: path.clone(), exe, icon, total, today: day, last });
        }
        Ok(out)
    }

    /// 先按文件名认，改过名的再按磁盘编号认，这样时长不会丢。
    fn game_id(&self, file: &str, path: &Path, here: &[(String, String, PathBuf)]) -> Result<i64> {
        let mut st = self.0.prepare_cached("SELECT id FROM game WHERE file = ?1").map_err(err)?;
        if let Some(r) = st.query([file]).map_err(err)?.next().map_err(err)? {
            return r.get(0).map_err(err);
        }
        let disk = disk_id(path);
        let mut st = self.0.prepare("SELECT id, file FROM game WHERE disk_id = ?1").map_err(err)?;
        let known = st.query_map([&disk], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).map_err(err)?;
        for row in known {
            let (id, old) = row.map_err(err)?;
            if !here.iter().any(|(_, f, _)| *f == old) {
                self.0.execute("UPDATE game SET file = ?2 WHERE id = ?1", params![id, file]).map_err(err)?;
                return Ok(id);
            }
        }
        self.0.execute("INSERT INTO game (file, disk_id) VALUES (?1, ?2)", params![file, disk]).map_err(err)?;
        Ok(self.0.last_insert_rowid())
    }

    /// `session` 是开始时间；跨过零点的分到两天。
    pub fn add_play(&self, game: i64, session: &str, day: &str, seconds: i64) -> Result<()> {
        self.0
            .execute(
                "INSERT INTO play VALUES (?1, ?2, ?3, ?4) ON CONFLICT DO UPDATE SET seconds = seconds + ?4",
                params![game, session, day, seconds],
            )
            .map_err(err)?;
        Ok(())
    }

    /// 手动补或减时长，总数不会减到零以下。
    pub fn adjust_play(&self, game: i64, now: &str, minutes: i64) -> Result<()> {
        let total: i64 =
            self.0.query_row("SELECT coalesce(sum(seconds), 0) FROM play WHERE game = ?1", [game], |r| r.get(0)).map_err(err)?;
        let seconds = (minutes.clamp(-600_000, 600_000) * 60).max(-total);
        // 不算进今天
        self.add_play(game, &format!("manual {now}"), "", seconds)
    }

    /// 这一天玩了多久。同时开着两个游戏时，同一段时间只算一次。
    pub fn play_day(&self, day: &str) -> Result<i64> {
        self.0.query_row("SELECT coalesce(sum(seconds), 0) FROM play_day WHERE day = ?1", [day], |r| r.get(0)).map_err(err)
    }

    pub fn add_play_day(&self, day: &str, seconds: i64) -> Result<()> {
        self.0
            .execute("INSERT INTO play_day VALUES (?1, ?2) ON CONFLICT DO UPDATE SET seconds = seconds + ?2", params![day, seconds])
            .map_err(err)?;
        Ok(())
    }

    /// 返回换掉的旧图标，好把那份副本删掉。
    pub fn set_game_icon(&self, game: i64, icon: Option<&str>) -> Result<Option<String>> {
        let old = self.0.query_row("SELECT icon FROM game WHERE id = ?1", [game], |r| r.get(0)).map_err(err)?;
        self.0.execute("UPDATE game SET icon = ?2 WHERE id = ?1", params![game, icon]).map_err(err)?;
        Ok(old)
    }

    pub fn set_game_exe(&self, game: i64, exe: Option<&str>) -> Result<()> {
        self.0.execute("UPDATE game SET exe = ?2 WHERE id = ?1", params![game, exe]).map_err(err)?;
        Ok(())
    }
}

pub fn steam_id(text: &str) -> Option<u32> {
    let rest = ["steam://rungameid/", "steam://run/", "-applaunch "].iter().find_map(|p| Some(text.split_once(p)?.1))?;
    rest.trim_start().split(|c: char| !c.is_ascii_digit()).next()?.parse().ok()
}

/// Steam 的 `"key"  "value"` 文件里某个键的所有值。
fn vdf(text: &str, key: &str) -> Vec<String> {
    text.lines()
        .filter_map(|l| {
            let mut parts = l.split('"').skip(1).step_by(2);
            (parts.next()?.eq_ignore_ascii_case(key)).then(|| parts.next().map(|v| v.replace(r"\\", r"\")))?
        })
        .collect()
}

/// 从快捷方式的地址或参数里找到 Steam 游戏装在哪里。
pub fn steam_dir(steam: &Path, link: &str) -> Option<PathBuf> {
    let id = steam_id(link)?;
    let libraries = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")).unwrap_or_default();
    std::iter::once(steam.to_path_buf()).chain(vdf(&libraries, "path").into_iter().map(PathBuf::from)).find_map(|lib| {
        let apps = lib.join("steamapps");
        let text = fs::read_to_string(apps.join(format!("appmanifest_{id}.acf"))).ok()?;
        Some(apps.join("common").join(vdf(&text, "installdir").first()?))
    })
}

/// Epic 的快捷方式：`com.epicgames.launcher://apps/空间%3A编号%3A名字?action=launch`
pub fn epic_app(link: &str) -> Option<String> {
    let app = link.strip_prefix("com.epicgames.launcher://apps/")?.split('?').next()?.replace("%3A", ":").replace("%3a", ":");
    app.rsplit(':').next().filter(|a| !a.is_empty()).map(str::to_string)
}

pub(crate) fn json_field(text: &str, key: &str) -> Option<String> {
    let rest = text.split_once(&format!("\"{key}\""))?.1.split_once('"')?.1;
    Some(rest.split_once('"')?.0.replace(r"\\", r"\"))
}

pub fn epic_dir(manifests: &Path, link: &str) -> Option<PathBuf> {
    let app = epic_app(link)?;
    fs::read_dir(manifests).ok()?.flatten().filter(|e| ext(&e.path()) == "item").find_map(|e| {
        let text = fs::read_to_string(e.path()).ok()?;
        (json_field(&text, "AppName")? == app).then(|| json_field(&text, "InstallLocation").map(PathBuf::from))?
    })
}

/// 游戏程序自己的文件夹。太笼统的不算，否则会把别的程序也当成这个游戏。
pub fn own_dir(target: &Path, root: &Path) -> Option<PathBuf> {
    let dir = target.parent()?;
    let name = dir.file_name()?.to_string_lossy().to_lowercase();
    const SHARED: &[&str] = &["desktop", "桌面", "downloads", "下载", "program files", "program files (x86)", "windows", "system32", "games"];
    let shared = SHARED.contains(&name.as_str()) || under(root, dir) || is_launcher(&target.file_name()?.to_string_lossy());
    (!shared).then(|| dir.to_path_buf())
}

fn under(path: &Path, dir: &Path) -> bool {
    let low = |p: &Path| p.to_string_lossy().to_lowercase().replace('/', "\\").trim_end_matches('\\').to_string();
    let (path, dir) = (low(path), low(dir));
    path == dir || path.strip_prefix(&dir).is_some_and(|r| r.starts_with('\\'))
}

/// 游戏关了还会留着的程序
const STAYS: &[&str] = &[
    "steam", "steamwebhelper", "steamservice", "gameoverlayui", "gameoverlayui64", "epicgameslauncher", "epicwebhelper",
    "epiconlineservicesuserhelper", "riotclientservices", "riotclientux", "riotclientuxrender", "riotclientcrashhandler", "riot client",
    "battle.net", "agent", "upc", "ubisoftconnect", "uplaywebcore", "eadesktop", "ealauncher", "eabackgroundservice", "origin",
    "galaxyclient", "galaxyclient helper", "rockstarservice", "launcherpatcher", "socialclubhelper", "easyanticheat", "easyanticheat_eos",
    "beservice", "vgtray", "explorer", "conhost", "cmd", "chrome", "msedge", "msedgewebview2", "firefox", "crashpad_handler",
    "crashreportclient", "unitycrashhandler64", "unitycrashhandler32",
];
fn is_launcher(name: &str) -> bool {
    let n = name.to_lowercase();
    STAYS.contains(&n.strip_suffix(".exe").unwrap_or(&n))
}

#[derive(Debug, Clone)]
pub struct Proc {
    pub pid: u32,
    pub parent: u32,
    pub name: String,
    pub path: Option<PathBuf>,
}

/// 怎么认出一个游戏正在运行。
#[derive(Debug, Default)]
pub struct Watch {
    /// 用户指认过的，只看它
    pub exe: Option<String>,
    /// 游戏的安装文件夹；文件夹太笼统时就是程序本身
    pub dir: Option<PathBuf>,
    /// 我们启动的程序，以及它后来启动的
    pub family: HashSet<u32>,
}

impl Watch {
    pub fn running(&mut self, all: &[Proc]) -> bool {
        while let Some(p) = all.iter().find(|p| self.family.contains(&p.parent) && !self.family.contains(&p.pid)) {
            self.family.insert(p.pid);
        }
        if let Some(exe) = &self.exe {
            return all.iter().any(|p| p.name.eq_ignore_ascii_case(exe));
        }
        all.iter().filter(|p| !is_launcher(&p.name)).any(|p| {
            self.family.contains(&p.pid) || matches!((&p.path, &self.dir), (Some(p), Some(d)) if under(p, d))
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Step {
    /// 这一下该记多少秒
    Count(i64),
    Idle,
    Ended,
    NotFound,
}

/// 一次游玩：先等游戏出现，看不见一会儿才算结束，因为启动器换成游戏时中间会空一下。
#[derive(Debug)]
pub struct Session {
    pub seen: bool,
    quiet: i64,
    patience: i64,
}

const GONE_SECONDS: i64 = 20;

impl Session {
    pub fn new(patience: i64) -> Self {
        Session { seen: false, quiet: 0, patience }
    }

    /// `elapsed` 是距离上一次多少秒。隔得太久说明电脑睡着了，那段不算。
    pub fn step(&mut self, running: bool, elapsed: i64) -> Step {
        let elapsed = if elapsed > 30 { 0 } else { elapsed };
        if running {
            self.quiet = 0;
            let first = !self.seen;
            self.seen = true;
            return Step::Count(if first { 0 } else { elapsed });
        }
        self.quiet += elapsed;
        match (self.seen, self.quiet) {
            (true, q) if q >= GONE_SECONDS => Step::Ended,
            (false, q) if q >= self.patience => Step::NotFound,
            _ => Step::Idle,
        }
    }
}

/// 这一下全部游戏一共该记多少秒：同时开着几个，也只算一份。
pub fn together(steps: &[Step]) -> i64 {
    steps.iter().map(|s| if let Step::Count(n) = s { *n } else { 0 }).max().unwrap_or(0)
}

/// 不满一分钟的先攒着，免得每几秒就写一次硬盘。
#[derive(Debug, Default)]
pub struct Pending(BTreeMap<String, i64>);
impl Pending {
    pub fn add(&mut self, day: &str, seconds: i64) {
        *self.0.entry(day.into()).or_default() += seconds;
    }
    pub fn of(&self, day: &str) -> i64 {
        self.0.get(day).copied().unwrap_or(0)
    }
    pub fn seconds(&self) -> i64 {
        self.0.values().sum()
    }
    pub fn take(&mut self) -> impl Iterator<Item = (String, i64)> {
        std::mem::take(&mut self.0).into_iter()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rusqlite::Connection;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Self {
            let d = std::env::temp_dir().join(format!("gd-games-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Tmp(d)
        }
        fn file(&self, p: &str, text: &str) {
            let p = self.0.join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn lists_games_and_keeps_time_after_a_rename() {
        let t = Tmp::new("list");
        for f in ["Hades.lnk", "Celeste.url", "osu!.exe - Shortcut.lnk", "Uninstall Hades.lnk", "readme.txt", "Terraria/Terraria.exe", "Terraria/TerrariaServer.exe", "Mystery/a.exe", "Mystery/b.exe", "Solo/game.exe", "Solo/unins000.exe"] {
            t.file(f, f);
        }
        let mut db = Db::init(Connection::open_in_memory().unwrap()).unwrap();
        let names = |g: &[Game]| g.iter().map(|g| g.name.clone()).collect::<Vec<_>>();
        let g = db.games(&t.0, "2027-01-02").unwrap();
        assert_eq!(names(&g), ["Celeste", "Hades", "osu!", "Solo", "Terraria"]);
        assert!(g[4].path.ends_with("Terraria/Terraria.exe"));
        let id = g[1].id;
        db.add_play(id, "2027-01-01T23:50:00", "2027-01-01", 600).unwrap();
        db.add_play(id, "2027-01-01T23:50:00", "2027-01-02", 60).unwrap();
        db.add_play(id, "2027-01-01T23:50:00", "2027-01-02", 60).unwrap();
        db.add_play(id, "2026-12-30T20:00:00", "2026-12-30", 3600).unwrap();
        db.adjust_play(id, "2027-01-02T10:00:00", 30).unwrap();
        fs::rename(t.0.join("Hades.lnk"), t.0.join("哈迪斯.lnk")).unwrap();
        let g = db.games(&t.0, "2027-01-02").unwrap();
        let h = g.iter().find(|g| g.name == "哈迪斯").unwrap();
        assert_eq!((h.id, h.total, h.today, h.last), (id, 600 + 120 + 3600 + 1800, 120, 720));
        db.adjust_play(id, "2027-01-02T10:00:01", -5000).unwrap();
        assert_eq!(db.games(&t.0, "2027-01-02").unwrap().iter().find(|g| g.id == id).unwrap().total, 0);
        assert_eq!(db.set_game_icon(id, Some("1-5.png")).unwrap(), None);
        assert_eq!(db.set_game_icon(id, None).unwrap().as_deref(), Some("1-5.png"));
        db.set_game_exe(id, Some("Hades2.exe")).unwrap();
        assert_eq!(db.games(&t.0, "2027-01-02").unwrap().iter().find(|g| g.id == id).unwrap().exe.as_deref(), Some("Hades2.exe"));
    }

    #[test]
    fn time_goes_on_after_removing_and_installing_again() {
        let t = Tmp::new("again");
        t.file("Hades.lnk", "1");
        t.file("Other.lnk", "2");
        let mut db = Db::init(Connection::open_in_memory().unwrap()).unwrap();
        let hades = |db: &mut Db| db.games(&t.0, "2027-01-02").unwrap().into_iter().find(|g| g.name == "Hades");
        let id = hades(&mut db).unwrap().id;
        db.add_play(id, "2027-01-01T20:00:00", "2027-01-01", 3600).unwrap();
        fs::remove_file(t.0.join("Hades.lnk")).unwrap();
        assert!(hades(&mut db).is_none() && hades(&mut db).is_none());
        t.file("Hades.lnk", "new");
        let g = hades(&mut db).unwrap();
        assert_eq!((g.id, g.total), (id, 3600));
    }

    #[test]
    fn finds_where_steam_and_epic_games_live() {
        let t = Tmp::new("stores");
        let lib = t.0.join("lib");
        t.file("steam/steamapps/libraryfolders.vdf", &format!("\"libraryfolders\"\n{{\n \"0\"\n {{\n  \"path\"\t\t\"{}\"\n }}\n}}", lib.display().to_string().replace('\\', r"\\")));
        t.file("lib/steamapps/appmanifest_504230.acf", "\"AppState\"\n{\n\t\"appid\"\t\t\"504230\"\n\t\"installdir\"\t\t\"Celeste\"\n}");
        let steam = t.0.join("steam");
        let want = Some(lib.join("steamapps").join("common").join("Celeste"));
        assert_eq!(steam_dir(&steam, "steam://rungameid/504230"), want);
        assert_eq!(steam_dir(&steam, "-silent -applaunch 504230 -windowed"), want);
        assert_eq!(steam_dir(&steam, "steam://rungameid/9999999999999999999"), None);
        assert_eq!(steam_dir(&steam, "https://example.com"), None);
        t.file("epic/x.item", "{\n \"AppName\": \"Fortnite\",\n \"InstallLocation\": \"C:\\\\Epic\\\\Fortnite\"\n}");
        let link = "com.epicgames.launcher://apps/fn%3Aabc%3AFortnite?action=launch&silent=true";
        assert_eq!(epic_dir(&t.0.join("epic"), link), Some(PathBuf::from(r"C:\Epic\Fortnite")));
        assert_eq!(epic_dir(&t.0.join("epic"), "com.epicgames.launcher://apps/Other?x"), None);
    }

    fn p(pid: u32, parent: u32, path: &str) -> Proc {
        Proc { pid, parent, name: path.rsplit('\\').next().unwrap().into(), path: Some(path.into()) }
    }

    #[test]
    fn tells_the_game_from_its_launcher() {
        let all = |more: &[Proc]| [&[p(4, 0, r"C:\Windows\explorer.exe"), p(10, 4, r"C:\Steam\steam.exe"), p(11, 10, r"C:\Steam\steamwebhelper.exe")], more].concat();
        // Steam 一直开着，只有游戏文件夹里的程序才算
        let mut w = Watch { dir: Some(r"C:\steam\steamapps\common\Celeste".into()), ..Default::default() };
        assert!(!w.running(&all(&[p(12, 10, r"C:\Steam\steamapps\common\Celeste 2\x.exe")])));
        assert!(w.running(&all(&[p(12, 10, r"C:\Steam\steamapps\common\Celeste\Celeste.exe")])));
        // 没有自己的文件夹时，只认那一个程序
        let mut w = Watch { dir: Some(r"D:\Desktop\a.exe".into()), ..Default::default() };
        assert!(w.running(&all(&[p(12, 4, r"D:\Desktop\A.exe")])) && !w.running(&all(&[p(12, 4, r"D:\Desktop\b.exe")])));
        // 自己启动的程序又启动了别的，原来那个退出也还算
        let mut w = Watch { family: HashSet::from([20]), ..Default::default() };
        assert!(w.running(&all(&[p(20, 4, r"D:\g\start.exe")])));
        assert!(w.running(&all(&[p(20, 4, r"D:\g\start.exe"), p(21, 20, r"D:\java\javaw.exe")])));
        assert!(w.running(&all(&[p(21, 20, r"D:\java\javaw.exe")])));
        assert!(!w.running(&all(&[])));
        // 指认过的只看它
        let mut w = Watch { exe: Some("League.exe".into()), family: HashSet::from([20]), ..Default::default() };
        assert!(!w.running(&all(&[p(20, 4, r"D:\g\start.exe")])));
        assert!(w.running(&all(&[p(30, 1, r"E:\lol\league.exe")])));
    }

    #[test]
    fn shared_folders_do_not_belong_to_one_game() {
        let root = Path::new("/home/me/play");
        assert_eq!(own_dir(Path::new("/opt/Hades/Hades.exe"), root), Some("/opt/Hades".into()));
        for shared in ["/home/me/Desktop/a.exe", "/home/me/play/a.exe", "/home/me/a.exe", "/opt/Riot Client/RiotClientServices.exe"] {
            assert_eq!(own_dir(Path::new(shared), root), None, "{shared}");
        }
    }

    #[test]
    fn the_days_total_counts_each_minute_once() {
        // 两个游戏同时开着 5 秒，只算 5 秒；一个刚出现、另一个在玩，算在玩的
        assert_eq!(together(&[Step::Count(5), Step::Count(5)]), 5);
        assert_eq!(together(&[Step::Count(0), Step::Count(4), Step::Idle]), 4);
        assert_eq!(together(&[Step::Ended]), 0);
        let db = Db::init(Connection::open_in_memory().unwrap()).unwrap();
        let mut p = Pending::default();
        // 跨过零点，各算各的
        for (day, n) in [("2027-01-01", 4), ("2027-01-01", 4), ("2027-01-02", 4)] {
            p.add(day, n);
        }
        assert_eq!((p.of("2027-01-01"), p.of("2027-01-02"), p.of("2027-01-03")), (8, 4, 0));
        for (day, n) in p.take() {
            db.add_play_day(&day, n).unwrap();
        }
        db.add_play_day("2027-01-02", 6).unwrap();
        assert_eq!((db.play_day("2027-01-01").unwrap(), db.play_day("2027-01-02").unwrap(), db.play_day("2027-01-03").unwrap()), (8, 10, 0));
    }

    #[test]
    fn finds_the_program_to_take_an_icon_from() {
        let t = Tmp::new("icon");
        t.file("Star Farm/UnityCrashHandler64.exe", &"x".repeat(900));
        t.file("Star Farm/tool.exe", &"x".repeat(500));
        t.file("Star Farm/bin/x64/StarFarm.exe", "x");
        t.file("Other/a.exe", "x");
        t.file("Other/b.exe", "xxxx");
        t.file("Empty/readme.txt", "x");
        assert!(icon_exe(&t.0.join("Star Farm")).unwrap().ends_with("bin/x64/StarFarm.exe"));
        assert!(icon_exe(&t.0.join("Other")).unwrap().ends_with("b.exe"));
        assert_eq!(icon_exe(&t.0.join("Empty")), None);
    }

    #[test]
    fn counts_only_time_the_game_was_running() {
        let mut s = Session::new(180);
        assert_eq!(s.step(false, 5), Step::Idle);
        assert_eq!(s.step(true, 5), Step::Count(0));
        assert_eq!(s.step(true, 5), Step::Count(5));
        // 睡眠一小时不算
        assert_eq!(s.step(true, 3600), Step::Count(0));
        // 短暂消失后又出现，仍是同一次
        assert_eq!(s.step(false, 5), Step::Idle);
        assert_eq!(s.step(true, 5), Step::Count(5));
        assert_eq!((0..4).map(|_| s.step(false, 5)).last(), Some(Step::Ended));
        let mut s = Session::new(10);
        assert_eq!([s.step(false, 5), s.step(false, 5)], [Step::Idle, Step::NotFound]);
    }
}

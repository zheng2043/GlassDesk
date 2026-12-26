//! 在 Windows 上逐个去看游戏和应用还在不在。每个盘各用一个线程，睡着的硬盘不会拖住别的，也不会拖住面板。
use crate::{
    games,
    presence::{self, Drive, Presence},
    shell,
};
use std::{
    collections::{BTreeMap, HashSet},
    path::{Component, Path, PathBuf, Prefix},
    sync::{mpsc, Mutex},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::HSTRING,
    Win32::{
        Foundation::{ERROR_NOT_READY, ERROR_PATH_NOT_FOUND},
        Storage::FileSystem::{GetDriveTypeW, GetVolumeInformationW},
    },
};

pub enum Item {
    /// 快捷方式或程序
    File(PathBuf),
    /// 从应用列表里加的：编号，和添加时记下的程序
    Listed(String, Option<PathBuf>),
}

enum Clue {
    File(PathBuf, Option<u32>),
    Steam(u32),
    Epic(String),
    Listed(String, Option<PathBuf>),
}

fn letter(path: &Path) -> Option<char> {
    match path.components().next() {
        Some(Component::Prefix(p)) => match p.kind() {
            Prefix::Disk(d) | Prefix::VerbatimDisk(d) => Some(d.to_ascii_uppercase() as char),
            _ => None,
        },
        _ => None,
    }
}

/// `serial` 是快捷方式里记着的那个盘的序列号，和现在的对不上就说不准。
fn drive(path: &Path, serial: Option<u32>) -> Drive {
    const NO_ROOT: u32 = 1;
    const REMOTE: u32 = 4;
    let Some(letter) = letter(path) else { return Drive::Unsure };
    let root = HSTRING::from(format!("{letter}:\\"));
    match unsafe { GetDriveTypeW(&root) } {
        NO_ROOT => return Drive::Missing,
        REMOTE => return Drive::Unsure,
        _ => {}
    }
    let mut now = 0;
    match unsafe { GetVolumeInformationW(&root, None, Some(&mut now), None, None, None) } {
        Ok(()) if serial.is_none_or(|s| s == now) => Drive::Here,
        Ok(()) => Drive::Unsure,
        Err(e) if [ERROR_NOT_READY, ERROR_PATH_NOT_FOUND].iter().any(|x| e.code() == x.to_hresult()) => Drive::Missing,
        Err(_) => Drive::Unsure,
    }
}

/// 看不出线索的返回空，图标照常显示。
fn clue(item: Item) -> Option<Clue> {
    let store = |link: &str| games::steam_id(link).map(Clue::Steam).or_else(|| games::epic_app(link).map(Clue::Epic));
    match item {
        Item::Listed(id, target) => store(&id).or(Some(Clue::Listed(id, target))),
        Item::File(path) => match path.extension()?.to_string_lossy().to_lowercase().as_str() {
            "url" => store(&shell::url_field(&path, "URL")?),
            "lnk" => {
                let link = shell::read_link(&path).ok()?;
                let facts = presence::facts(&std::fs::read(&path).ok()?);
                if facts.managed || link.target.as_os_str().is_empty() {
                    return None;
                }
                store(&link.args).or(Some(Clue::File(link.target, facts.serial)))
            }
            _ => Some(Clue::File(path, None)),
        },
    }
}

fn look(clue: &Clue, listed: &dyn Fn(&str) -> Option<bool>) -> Presence {
    match clue {
        Clue::File(path, serial) => presence::of_file(path, &|p| drive(p, *serial)),
        Clue::Steam(id) => match shell::steam_root().filter(|s| s.join("steam.exe").is_file()) {
            Some(steam) => presence::of_steam(&steam, *id, &|p| drive(p, None)),
            None => Presence::Fine,
        },
        Clue::Epic(app) => match shell::epic_manifests() {
            Some(dir) => presence::of_epic(&dir, app, &|p| drive(p, None)),
            None => Presence::Fine,
        },
        Clue::Listed(id, target) => {
            // 绝大多数还在，直接问得到；问不到的才去翻整个列表
            let there = if shell::is_listed(id) { Some(true) } else { listed(id) };
            presence::of_listed(id, there, target.as_deref(), &|p| drive(p, None))
        }
    }
}

/// 还没有回音的盘，下次先不去问，免得越积越多
static WAITING: Mutex<Option<HashSet<String>>> = Mutex::new(None);

fn waiting<T>(f: impl FnOnce(&mut HashSet<String>) -> T) -> T {
    f(WAITING.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default())
}

/// 不在了的那些，和有没有还没等到结果的。最多等 `patience` 这么久。
pub fn find(items: Vec<(i64, Item)>, patience: Duration) -> (Vec<(i64, Presence)>, bool) {
    let until = Instant::now() + patience;
    let mut groups: BTreeMap<String, Vec<(i64, Clue)>> = BTreeMap::new();
    for (id, item) in items {
        let Some(c) = clue(item) else { continue };
        let key = match &c {
            Clue::File(p, _) => match letter(p) {
                Some(l) => l.to_string(),
                None => continue,
            },
            Clue::Steam(_) => "steam".into(),
            Clue::Epic(_) => "epic".into(),
            Clue::Listed(..) => "list".into(),
        };
        groups.entry(key).or_default().push((id, c));
    }
    let (send, got) = mpsc::channel();
    let (mut left, mut unsure) = (0, false);
    for (key, clues) in groups {
        if !waiting(|w| w.insert(key.clone())) {
            unsure = true;
            continue;
        }
        left += 1;
        let send = send.clone();
        thread::spawn(move || {
            let all = std::cell::OnceCell::new();
            let listed = |id: &str| {
                let all: &Vec<String> = all.get_or_init(|| shell::listed_ids().unwrap_or_default());
                (!all.is_empty()).then(|| all.iter().any(|a| a.eq_ignore_ascii_case(id)))
            };
            let found: Vec<_> = clues.iter().map(|(id, c)| (*id, look(c, &listed))).filter(|(_, p)| *p != Presence::Fine).collect();
            waiting(|w| w.remove(&key));
            let _ = send.send(found);
        });
    }
    let mut out = vec![];
    while left > 0 {
        match got.recv_timeout(until.saturating_duration_since(Instant::now())) {
            Ok(found) => out.extend(found),
            Err(_) => return (out, true),
        }
        left -= 1;
    }
    (out, unsure)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checks_real_shortcuts() {
        let dir = std::env::temp_dir().join(format!("gd-gone-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Game")).unwrap();
        let exe = dir.join("Game").join("game.exe");
        std::fs::copy(r"C:\windows\system32\notepad.exe", &exe).unwrap();
        let link = |name: &str, target: &Path| {
            let l = dir.join(name);
            shell::make_link(target, &l).unwrap();
            l
        };
        let url = |name: &str, to: &str| {
            let l = dir.join(name);
            std::fs::write(&l, format!("[InternetShortcut]\r\nURL={to}\r\n")).unwrap();
            l
        };
        let free = ('G'..='Y').find(|c| drive(Path::new(&format!("{c}:\\")), None) == Drive::Missing).expect("有空着的盘符");
        let ask = || {
            let items = vec![
                (1, Item::File(link("好的.lnk", &exe))),
                (2, Item::File(link("记事本.lnk", Path::new(r"C:\windows\system32\notepad.exe")))),
                (3, Item::File(link("移动硬盘.lnk", Path::new(&format!("{free}:\\Games\\a.exe"))))),
                // 这台电脑上没有 Steam 和 Epic，网址也没法查
                (4, Item::File(url("s.url", "steam://rungameid/504230"))),
                (5, Item::File(url("e.url", "com.epicgames.launcher://apps/fn%3Aabc%3AFortnite?action=launch"))),
                (6, Item::File(url("w.url", "https://example.com/"))),
                (7, Item::File(dir.join("没有这个.lnk"))),
                (8, Item::Listed("Some.App_x!App".into(), None)),
                (9, Item::Listed("Discord".into(), Some(exe.clone()))),
            ];
            let (mut found, unsure) = find(items, Duration::from_secs(10));
            found.sort_by_key(|f| f.0);
            assert!(!unsure);
            found
        };
        assert_eq!(ask(), [(3, Presence::Unplugged)]);
        std::fs::remove_dir_all(dir.join("Game")).unwrap();
        assert_eq!(ask(), [(1, Presence::Deleted), (3, Presence::Unplugged)]);
        // 一个盘还没回音时，不再去问它，别的照常
        waiting(|w| w.insert("C".into()));
        let (found, unsure) = find(vec![(1, Item::File(dir.join("好的.lnk"))), (3, Item::File(dir.join("移动硬盘.lnk")))], Duration::from_secs(5));
        waiting(|w| w.remove("C"));
        assert_eq!((found, unsure), (vec![(3, Presence::Unplugged)], true));
        assert_eq!(drive(Path::new(r"C:\x"), Some(1)), Drive::Unsure, "同一个盘符换了盘");
        assert_eq!(drive(Path::new(r"\\nas\games\a.exe"), None), Drive::Unsure);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

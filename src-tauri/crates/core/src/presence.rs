//! 快捷方式指的游戏或应用还在不在。只要拿不准就当作还在，绝不乱说已删除。
use serde::Serialize;
use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Presence {
    /// 还在，或者看不出来
    Fine,
    Deleted,
    /// 所在的硬盘现在没接上
    Unplugged,
}
use Presence::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Drive {
    Here,
    Missing,
    /// 网络盘、上了锁的盘，或者同一个盘符换成了另一个盘
    Unsure,
}

/// 一个路径所在的盘是什么情况，由调用的一方去看
pub type Look<'a> = &'a dyn Fn(&Path) -> Drive;

pub fn of_file(path: &Path, look: Look) -> Presence {
    if !path.is_absolute() {
        return Fine;
    }
    match look(path) {
        Drive::Unsure => Fine,
        Drive::Missing => Unplugged,
        Drive::Here => match fs::metadata(path) {
            Err(e) if e.kind() == io::ErrorKind::NotFound && !through_link(path) => Deleted,
            _ => Fine,
        },
    }
}

/// 有的人把游戏文件夹用链接搬到别的盘，链接那头没接上时也是「找不到」
fn through_link(path: &Path) -> bool {
    path.ancestors().any(|p| fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink()))
}

/// 一个 Steam 库：在哪里，里面装了哪些游戏。老版本的 Steam 不写后一项。
#[derive(Debug, PartialEq)]
struct Library {
    path: PathBuf,
    apps: Option<HashSet<String>>,
}

fn libraries(vdf: &str) -> Vec<Library> {
    let mut out: Vec<Library> = vec![];
    let mut inside = false;
    for line in vdf.lines() {
        let words: Vec<&str> = line.split('"').skip(1).step_by(2).collect();
        match (&words[..], out.last_mut()) {
            (["path", path], _) => {
                out.push(Library { path: path.replace(r"\\", r"\").into(), apps: None });
                inside = false;
            }
            (["apps"], Some(lib)) => {
                lib.apps = Some(HashSet::new());
                inside = true;
            }
            ([id, _], Some(Library { apps: Some(apps), .. })) if inside => {
                apps.insert(id.to_string());
            }
            ([], _) if line.trim() == "}" => inside = false,
            _ => {}
        }
    }
    out
}

/// `steam` 是 Steam 自己的文件夹。Steam 不在，或者它的库读不出来，就不下结论。
pub fn of_steam(steam: &Path, id: u32, look: Look) -> Presence {
    let id = id.to_string();
    let here = |lib: &Path| fs::exists(lib.join("steamapps").join(format!("appmanifest_{id}.acf")));
    let Ok(vdf) = fs::read_to_string(steam.join("steamapps").join("libraryfolders.vdf")) else { return Fine };
    let all = libraries(&vdf);
    if all.is_empty() || look(steam) != Drive::Here || here(steam).unwrap_or(true) {
        return Fine;
    }
    let (mut unplugged, mut unsure) = (false, false);
    for lib in &all {
        let listed = lib.apps.as_ref().map(|a| a.contains(&id));
        match look(&lib.path) {
            Drive::Here => match (here(&lib.path), lib.path.join("steamapps").is_dir()) {
                (Ok(true), _) => return Fine,
                (Ok(false), true) => {}
                // 盘在，库却不在：可能换了一个盘，也可能整个搬走了
                _ => unsure |= listed != Some(false),
            },
            Drive::Missing if listed == Some(true) => unplugged = true,
            _ => unsure |= listed != Some(false),
        }
    }
    match (unplugged, unsure) {
        (true, _) => Unplugged,
        (_, true) => Fine,
        _ => Deleted,
    }
}

/// `manifests` 是 Epic 记着装了什么的文件夹，`app` 是游戏在 Epic 里的编号。
pub fn of_epic(manifests: &Path, app: &str, look: Look) -> Presence {
    let Ok(all) = fs::read_dir(manifests) else { return Fine };
    for e in all {
        let Ok(e) = e else { return Fine };
        if e.path().extension().is_none_or(|x| x != "item") {
            continue;
        }
        let Ok(text) = fs::read_to_string(e.path()) else { return Fine };
        let Some(name) = crate::games::json_field(&text, "AppName") else { return Fine };
        if name == app {
            return crate::games::json_field(&text, "InstallLocation").map_or(Fine, |dir| of_file(Path::new(&dir), look));
        }
    }
    Deleted
}

/// 从 Windows 应用列表里加的。`listed` 是列表里现在有没有它，读不出列表时为空；`target` 是添加时记下的程序。
pub fn of_listed(id: &str, listed: Option<bool>, target: Option<&Path>, look: Look) -> Presence {
    match (listed, target) {
        (Some(false), _) if id.contains('!') => Deleted, // 商店装的，编号里有感叹号，卸载了才会不在
        // 普通程序可能只是开始菜单里的图标被删了，所以还要看程序本身
        (Some(false), Some(t)) => of_file(t, look),
        _ => Fine,
    }
}

/// 快捷方式文件里要紧的两件事：是不是由安装程序代管的，以及目标所在的盘的序列号。
#[derive(Debug, Default, PartialEq)]
pub struct Facts {
    /// 这种的目标路径不是程序真正的位置
    pub managed: bool,
    pub serial: Option<u32>,
}

/// 格式见微软公开的 MS-SHLLINK。
pub fn facts(lnk: &[u8]) -> Facts {
    let u32_at = |at: usize| Some(u32::from_le_bytes(lnk.get(at..at + 4)?.try_into().ok()?));
    let flags = if lnk.starts_with(&[0x4c, 0, 0, 0]) { u32_at(0x14).unwrap_or(0) } else { 0 };
    let serial = || {
        let mut at = 0x4c;
        if flags & 1 != 0 {
            at += 2 + u16::from_le_bytes(lnk.get(at..at + 2)?.try_into().ok()?) as usize;
        }
        // 有位置信息，而且目标在本机的盘上
        if flags & 2 == 0 || u32_at(at + 8)? & 1 == 0 {
            return None;
        }
        u32_at(at + u32_at(at + 12)? as usize + 8).filter(|s| *s != 0)
    };
    Facts { managed: flags & 0x1000 != 0, serial: serial() }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Tmp(PathBuf);
    impl Tmp {
        fn new(name: &str) -> Self {
            let d = std::env::temp_dir().join(format!("gd-here-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&d);
            fs::create_dir_all(&d).unwrap();
            Tmp(d)
        }
        fn file(&self, p: &str, text: &str) -> PathBuf {
            let p = self.0.join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            p
        }
    }
    impl Drop for Tmp {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    /// 名字里带 usb 的当作移动硬盘，现在没接；带 nas 的是网络盘
    fn look(p: &Path) -> Drive {
        let p = p.to_string_lossy();
        if p.contains("usb") {
            Drive::Missing
        } else if p.contains("nas") {
            Drive::Unsure
        } else {
            Drive::Here
        }
    }

    #[test]
    fn tells_deleted_from_unplugged_and_unknown() {
        let t = Tmp::new("file");
        let game = t.file("Game/game.exe", "x");
        assert_eq!(of_file(&game, &look), Fine);
        fs::remove_dir_all(t.0.join("Game")).unwrap();
        assert_eq!(of_file(&game, &look), Deleted);
        assert_eq!(of_file(&t.0.join("usb/game.exe"), &look), Unplugged);
        assert_eq!(of_file(&t.0.join("nas/game.exe"), &look), Fine);
        assert_eq!(of_file(Path::new(""), &look), Fine);
        assert_eq!(of_file(Path::new("game.exe"), &look), Fine);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(t.0.join("elsewhere"), t.0.join("Moved")).unwrap();
            assert_eq!(of_file(&t.0.join("Moved/game.exe"), &look), Fine, "链接那头没接上，不能说删了");
        }
    }

    #[test]
    fn steam_games() {
        let t = Tmp::new("steam");
        let steam = t.0.join("Steam");
        let esc = |p: &Path| p.display().to_string().replace('\\', r"\\");
        let write = |libs: &[(&str, Option<&str>)]| {
            let body: String = libs
                .iter()
                .enumerate()
                .map(|(i, (p, apps))| {
                    let apps = apps.map(|a| format!("\t\t\"apps\"\n\t\t{{\n{a}\t\t}}\n")).unwrap_or_default();
                    format!("\t\"{i}\"\n\t{{\n\t\t\"path\"\t\t\"{}\"\n\t\t\"label\"\t\t\"\"\n{apps}\t}}\n", esc(&t.0.join(p)))
                })
                .collect();
            t.file("Steam/steamapps/libraryfolders.vdf", &format!("\"libraryfolders\"\n{{\n{body}}}\n"));
        };
        assert_eq!(of_steam(&steam, 1, &look), Fine, "Steam 不在就看不出来");
        let seven = "\t\t\t\"7\"\t\t\"123\"\n";
        write(&[("Steam", Some("")), ("lib", Some(seven))]);
        fs::create_dir_all(t.0.join("lib/steamapps")).unwrap();
        assert_eq!(of_steam(&steam, 7, &look), Deleted, "两个库里都没有");
        t.file("lib/steamapps/appmanifest_7.acf", "x");
        assert_eq!(of_steam(&steam, 7, &look), Fine);

        write(&[("Steam", Some("")), ("usb", Some(seven))]);
        assert_eq!(of_steam(&steam, 7, &look), Unplugged);
        assert_eq!(of_steam(&steam, 8, &look), Deleted, "没接上的那个库里本来就没有它");
        // 没写清楚装了什么的，或者库读不到，都不下结论
        write(&[("Steam", Some("")), ("usb", None)]);
        assert_eq!(of_steam(&steam, 7, &look), Fine);
        write(&[("Steam", Some("")), ("moved", Some(seven))]);
        assert_eq!(of_steam(&steam, 7, &look), Fine);
        write(&[("Steam", Some("")), ("nas", Some(seven))]);
        assert_eq!(of_steam(&steam, 7, &look), Fine);
        t.file("Steam/steamapps/libraryfolders.vdf", "坏了");
        assert_eq!(of_steam(&steam, 7, &look), Fine);
    }

    #[test]
    fn epic_games_and_listed_apps() {
        let t = Tmp::new("epic");
        let dir = t.0.join("Manifests");
        assert_eq!(of_epic(&dir, "Fort", &look), Fine, "没有 Epic");
        let item = |name: &str, at: &Path| t.file(&format!("Manifests/{name}.item"), &format!("{{\n \"AppName\": \"{name}\",\n \"InstallLocation\": \"{}\"\n}}", at.display().to_string().replace('\\', r"\\")));
        let real = t.file("Fort/a.exe", "x");
        item("Fort", real.parent().unwrap());
        item("Rocket", &t.0.join("usb/Rocket"));
        assert_eq!(of_epic(&dir, "Fort", &look), Fine);
        assert_eq!(of_epic(&dir, "Rocket", &look), Unplugged);
        assert_eq!(of_epic(&dir, "Other", &look), Deleted);
        t.file("Manifests/bad.item", "{}");
        assert_eq!(of_epic(&dir, "Other", &look), Fine, "有一份读不懂，可能就是它");

        let gone = t.0.join("gone.exe");
        assert_eq!(of_listed("Spotify_x!Spotify", Some(false), None, &look), Deleted);
        assert_eq!(of_listed("Spotify_x!Spotify", Some(true), None, &look), Fine);
        assert_eq!(of_listed("Spotify_x!Spotify", None, None, &look), Fine, "列表读不出来");
        assert_eq!(of_listed("Discord", Some(false), None, &look), Fine);
        assert_eq!(of_listed("Discord", Some(false), Some(&gone), &look), Deleted);
        assert_eq!(of_listed("Discord", Some(false), Some(&real), &look), Fine, "只是开始菜单里的图标没了");
        assert_eq!(of_listed("Discord", Some(true), Some(&gone), &look), Fine, "更新换了位置");
        assert_eq!(of_listed("Discord", Some(false), Some(&t.0.join("usb/d.exe")), &look), Unplugged);
    }

    #[test]
    fn reads_what_matters_from_a_shortcut() {
        let make = |flags: u32, serial: u32| {
            let mut b = vec![0u8; 0x4c];
            b[0] = 0x4c;
            b[0x14..0x18].copy_from_slice(&flags.to_le_bytes());
            if flags & 1 != 0 {
                b.extend([3, 0, 9, 9, 9]);
            }
            if flags & 2 != 0 {
                for v in [0x40u32, 0x1c, 1, 0x1c, 0, 0, 0, 0x10, 3, serial, 0x10] {
                    b.extend(v.to_le_bytes());
                }
            }
            b
        };
        assert_eq!(facts(&make(3, 77)), Facts { managed: false, serial: Some(77) });
        assert_eq!(facts(&make(2, 77)).serial, Some(77));
        assert_eq!(facts(&make(1, 77)), Facts::default());
        assert!(facts(&make(0x1001, 0)).managed);
        for bad in [&b""[..], b"L", &make(3, 77)[..0x50], b"[InternetShortcut]"] {
            assert_eq!(facts(bad), Facts::default());
        }
    }
}

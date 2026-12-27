//! 工作台和生活页上的应用都放在真的文件夹里：`生活文件夹\社交\Discord.lnk`、`工作台文件夹\Apps\VS Code.lnk`。
//!
//! 打开页面时对一遍：缺的文件夹建好，在资源管理器里放进去的快捷方式会出现在面板上，拿走的就不再显示。
//! 里面只有快捷方式，用户桌面上的和程序本身从来不动；要删的一律进回收站。
use crate::{
    apps::App,
    db::{err, Db, Result},
    files,
    games::title,
    homework::same_folder,
    names::safe_name,
    study::disk_id,
};
use rusqlite::params;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

/// 工作台文件夹里的两个子文件夹
pub const APPS: &str = "Apps";
pub const FILES: &str = "Files";

/// 上次把快捷方式放在哪里，换了文件夹时从那里搬过来
const LIFE_AT: &str = "shelf_life";
const WORK_AT: &str = "shelf_work";

/// 快捷方式该放在哪里。选过的文件夹现在找不到时为空，例如硬盘没接上，这时一概不动。
pub struct Places {
    pub life: Option<PathBuf>,
    pub work: Option<PathBuf>,
    /// 0.16 以前全都放在这里
    own: PathBuf,
}

/// 给应用列表里的一个在文件夹里建快捷方式，返回文件名。参数是编号、文件夹和名字（没有扩展名）。
pub type Make<'a> = &'a dyn Fn(&str, &Path, &str) -> io::Result<String>;

struct Shelf {
    id: i64,
    name: String,
    folder: Option<String>,
    disk: Option<String>,
}

fn name_of(p: &Path) -> String {
    p.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

fn same(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}

/// 里面看得见的快捷方式和程序。
fn shortcuts(dir: &Path) -> Result<Vec<String>> {
    let all = files::list(dir).map_err(|e| format!("读不了「{}」文件夹：{e}", name_of(dir)))?;
    let kind = |n: &str| Path::new(n).extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let mut names: Vec<String> = all.into_iter().filter(|e| !e.dir && ["lnk", "url", "exe"].contains(&kind(&e.name).as_str())).map(|e| e.name).collect();
    names.sort();
    Ok(names)
}

/// 还没有被占用的名字，不带扩展名。
pub fn free_stem(dir: &Path, name: &str) -> String {
    let wanted = safe_name(name, "快捷方式");
    let taken = |s: &str| ["lnk", "url", "exe"].iter().any(|e| dir.join(format!("{s}.{e}")).exists());
    (1..).map(|n| if n == 1 { wanted.clone() } else { format!("{wanted} ({n})") }).find(|s| !taken(s)).unwrap()
}

fn make_dir(dir: &Path) -> Result<()> {
    fs::create_dir_all(dir).map_err(|e| format!("建不了「{}」文件夹：{e}", name_of(dir)))
}

impl Db {
    /// `data` 是 App 自己的文件夹，还没选过别处时放在里面。
    pub fn places(&self, data: &Path) -> Places {
        let chosen = |key: &str| self.get(key).map(PathBuf::from);
        let there = |p: PathBuf| Some(p).filter(|p| p.is_dir());
        Places {
            life: chosen("life_root").map_or_else(|| Some(data.join("apps")), there),
            work: chosen("workspace_root").map_or_else(|| Some(data.join("apps-work")), |p| there(p).map(|p| p.join(APPS))),
            own: data.join("apps"),
        }
    }

    fn at(&self, key: &str) -> Option<PathBuf> {
        self.get(key).map(PathBuf::from)
    }

    fn shelves(&self) -> Result<Vec<Shelf>> {
        let mut st = self.0.prepare("SELECT id, name, folder, disk_id FROM app_group ORDER BY id").map_err(err)?;
        let rows = st.query_map([], |r| Ok(Shelf { id: r.get(0)?, name: r.get(1)?, folder: r.get(2)?, disk: r.get(3)? })).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    fn keep_shelf(&self, id: i64, name: &str, dir: &Path) -> Result<()> {
        self.0
            .execute("UPDATE app_group SET name = ?2, folder = ?3, disk_id = ?4 WHERE id = ?1", params![id, name, name_of(dir), disk_id(dir)])
            .map_err(err)?;
        Ok(())
    }

    /// 一个分组的文件夹，没有就建好。另外返回是不是整个被删掉、重新建的。
    fn shelf_dir(&self, root: &Path, s: &Shelf, all: &[Shelf]) -> Result<(PathBuf, bool)> {
        let taken = |n: &str| all.iter().any(|o| o.id != s.id && o.folder.as_deref().is_some_and(|f| same(f, n)));
        if let Some(dir) = s.folder.as_ref().map(|f| root.join(f)) {
            if dir.is_dir() {
                return Ok((dir, false));
            }
            // 在资源管理器里改了名，分组跟着改
            // 有的磁盘会把删掉的文件夹的编号给新建的用，已经是别的分组的就不算
            if let Some(dir) = same_folder(root, s.disk.as_deref()).filter(|d| !taken(&name_of(d))) {
                self.keep_shelf(s.id, &name_of(&dir), &dir)?;
                return Ok((dir, false));
            }
        }
        let wanted = safe_name(&s.name, "分组");
        let free = |n: &String| !taken(n) && !root.join(n).is_file();
        let name = (1..).map(|n| if n == 1 { wanted.clone() } else { format!("{wanted} ({n})") }).find(free).unwrap();
        let dir = root.join(name);
        make_dir(&dir)?;
        self.keep_shelf(s.id, &s.name, &dir)?;
        Ok((dir, s.folder.is_some()))
    }

    /// 某个分组现在的文件夹，没有就建好。空的是工作台。
    pub fn shelf(&self, places: &Places, group: Option<i64>) -> Result<PathBuf> {
        let Some(id) = group else {
            let dir = places.work.clone().ok_or("找不到工作台文件夹，可能被移动或改名了")?;
            return make_dir(&dir).map(|()| dir);
        };
        let root = places.life.as_ref().ok_or("找不到生活文件夹，可能被移动或改名了")?;
        let all = self.shelves()?;
        let s = all.iter().find(|s| s.id == id).ok_or("找不到这个分组，可能刚被删了")?;
        self.shelf_dir(root, s, &all).map(|(dir, _)| dir)
    }

    /// 它的快捷方式在哪里。
    pub fn app_file(&self, places: &Places, app: &App) -> Result<PathBuf> {
        let home = || match app.group {
            None => self.at(WORK_AT),
            Some(id) => Some(self.at(LIFE_AT)?.join(self.shelves().ok()?.into_iter().find(|s| s.id == id)?.folder?)),
        };
        let path = match (&app.file, &app.link) {
            (Some(file), _) => home().map(|d| d.join(file)),
            (_, link) => link.as_ref().map(|l| places.own.join(l)),
        };
        path.ok_or_else(|| format!("找不到 {} 的快捷方式", app.name))
    }

    /// 让面板和文件夹对上。
    pub fn sync_shelves(&self, places: &Places, make: Make) -> Result<()> {
        if let Some(dir) = &places.work {
            let lost = !dir.is_dir();
            make_dir(dir)?;
            if let Some(old) = self.at(WORK_AT).filter(|old| old != dir) {
                self.move_apps(&old, dir, None)?;
            }
            self.set(WORK_AT, &dir.to_string_lossy())?;
            self.sync_shelf(dir, places, None, lost, make)?;
        }
        let Some(root) = &places.life else { return Ok(()) };
        make_dir(root)?;
        if let Some(old) = self.at(LIFE_AT).filter(|old| old != root) {
            for s in self.shelves()? {
                let Some(folder) = &s.folder else { continue };
                let dir = root.join(folder);
                make_dir(&dir)?;
                self.move_apps(&old.join(folder), &dir, Some(s.id))?;
                self.keep_shelf(s.id, &s.name, &dir)?;
            }
        }
        self.set(LIFE_AT, &root.to_string_lossy())?;
        for id in self.shelves()?.into_iter().map(|s| s.id) {
            let all = self.shelves()?;
            let Some(s) = all.iter().find(|s| s.id == id) else { continue };
            let (dir, lost) = self.shelf_dir(root, s, &all)?;
            self.sync_shelf(&dir, places, Some(id), lost, make)?;
        }
        // 自己在里面新建、放了快捷方式的文件夹，也是一个分组
        let known: Vec<String> = self.shelves()?.into_iter().filter_map(|s| s.folder).collect();
        let mut new = files::list(root).map_err(|e| format!("读不了生活文件夹：{e}"))?;
        new.retain(|e| e.dir && !known.iter().any(|k| same(k, &e.name)) && shortcuts(&e.path).is_ok_and(|s| !s.is_empty()));
        new.sort_by(|a, b| crate::names::natural(&a.name, &b.name));
        for e in new {
            self.0.execute("INSERT INTO app_group (name) VALUES (?1)", [&e.name]).map_err(err)?;
            let id = self.0.last_insert_rowid();
            self.keep_shelf(id, &e.name, &e.path)?;
            self.sync_shelf(&e.path, places, Some(id), false, make)?;
        }
        Ok(())
    }

    /// 换了文件夹：把面板上有的快捷方式搬过去，别的东西留在原处。
    fn move_apps(&self, old: &Path, new: &Path, group: Option<i64>) -> Result<()> {
        for app in self.apps(group)? {
            let Some(file) = &app.file else { continue };
            let from = old.join(file);
            let to = if from.is_file() {
                let kind = from.extension().unwrap_or_default().to_string_lossy().into_owned();
                let stem = from.file_stem().unwrap_or_default().to_string_lossy().into_owned();
                let name = format!("{}.{kind}", free_stem(new, &stem));
                files::move_far(&from, &new.join(&name)).map_err(|e| format!("搬不过去 {file}：{e}"))?;
                Some(name)
            } else if app.listed.is_some() && !new.join(file).is_file() {
                None
            } else {
                continue;
            };
            self.0.execute("UPDATE app SET file = ?2 WHERE id = ?1", params![app.id, to]).map_err(err)?;
        }
        // 只有空了才删得掉
        let _ = fs::remove_dir(old);
        Ok(())
    }

    /// `lost`：整个文件夹刚重新建过。应用列表里的能补一份，其余的已经不在了。
    fn sync_shelf(&self, dir: &Path, places: &Places, group: Option<i64>, lost: bool, make: Make) -> Result<()> {
        let mut loose = shortcuts(dir)?;
        let mut waiting = vec![];
        for app in self.apps(group)? {
            let Some(file) = &app.file else {
                waiting.push(app);
                continue;
            };
            if let Some(at) = loose.iter().position(|f| same(f, file)) {
                loose.remove(at);
            } else if lost && app.listed.is_some() {
                waiting.push(app);
            } else {
                self.forget_app(app.id)?;
            }
        }
        for app in waiting {
            // 上次放到一半就停了的，接着用
            let there = loose.iter().position(|f| Path::new(f).file_stem().is_some_and(|s| same(&s.to_string_lossy(), &safe_name(&app.name, "快捷方式"))));
            let file = match (there, &app.listed, &app.link) {
                (Some(at), ..) => Some(loose.remove(at)),
                // 做不了的先留着，点它照样能从应用列表打开
                (_, Some(listed), _) => make(listed, dir, &free_stem(dir, &app.name)).ok(),
                (_, _, Some(link)) => {
                    let from = places.own.join(link);
                    let kind = from.extension().unwrap_or_default().to_string_lossy().into_owned();
                    let name = format!("{}.{kind}", free_stem(dir, &app.name));
                    files::move_far(&from, &dir.join(&name)).is_ok().then_some(name)
                }
                _ => None,
            };
            if let Some(file) = file {
                self.0.execute("UPDATE app SET file = ?2, link = NULL WHERE id = ?1", params![app.id, file]).map_err(err)?;
            }
        }
        for file in loose {
            self.0
                .execute("INSERT INTO app (app_group, name, file) VALUES (?1, ?2, ?3)", params![group, title(Path::new(&file)), file])
                .map_err(err)?;
        }
        Ok(())
    }

    /// 从面板移除：快捷方式进回收站，程序不动。
    pub fn remove_app(&self, places: &Places, id: i64) -> Result<()> {
        let Ok(app) = self.app(id) else { return Ok(()) };
        if let Some(path) = self.app_file(places, &app).ok().filter(|p| p.is_file()) {
            files::to_bin(&path).map_err(|e| format!("移除不了 {}：{e}", app.name))?;
        }
        self.forget_app(id)
    }

    /// 整个分组的文件夹进回收站。
    pub fn remove_app_group(&self, id: i64) -> Result<()> {
        let folder = self.shelves()?.into_iter().find(|s| s.id == id).and_then(|s| s.folder);
        if let Some(dir) = folder.and_then(|f| Some(self.at(LIFE_AT)?.join(f))).filter(|d| d.is_dir()) {
            files::to_bin(&dir).map_err(|e| format!("删不了这个分组的文件夹：{e}"))?;
        }
        self.forget_group(id)
    }

    /// 新建分组，或给分组改名。文件夹跟着变。
    pub fn save_shelf(&self, places: &Places, id: Option<i64>, name: &str) -> Result<()> {
        self.check_group(id, name)?;
        let name = name.trim();
        let Some(id) = id else {
            let root = places.life.as_ref().ok_or("找不到生活文件夹，可能被移动或改名了")?;
            make_dir(root)?;
            self.0.execute("INSERT INTO app_group (name) VALUES (?1)", [name]).map_err(err)?;
            return self.shelf(places, Some(self.0.last_insert_rowid())).map(|_| ());
        };
        let old = self.shelf(places, Some(id))?;
        let wanted = safe_name(name, "分组");
        let mut dir = old.clone();
        if name_of(&old) != wanted {
            // 只改大小写时，占着这个名字的就是它自己
            let own = same(&name_of(&old), &wanted);
            let names = (1..).map(|n| old.with_file_name(if n == 1 { wanted.clone() } else { format!("{wanted} ({n})") }));
            dir = names.into_iter().find(|d| own || !d.exists()).unwrap();
            files::move_file(&old, &dir).map_err(|e| format!("改不了文件夹的名字：{e}"))?;
        }
        self.keep_shelf(id, name, &dir)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apps::From;

    struct Shelves(PathBuf, Db);
    impl Shelves {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("gd-shelves-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("apps")).unwrap();
            Shelves(root, Db::memory().unwrap())
        }
        fn sync(&self) -> Vec<String> {
            let make = |id: &str, dir: &Path, name: &str| {
                if id == "bad" {
                    return Err(io::Error::other("没有它"));
                }
                fs::write(dir.join(format!("{name}.lnk")), id).map(|()| format!("{name}.lnk"))
            };
            self.1.sync_shelves(&self.places(), &make).unwrap();
            self.seen()
        }
        fn places(&self) -> Places {
            self.1.places(&self.0)
        }
        /// 面板上看到的
        fn seen(&self) -> Vec<String> {
            let line = |g: &str, apps: Vec<App>| format!("{g}: {}", apps.into_iter().map(|a| a.name).collect::<Vec<_>>().join(" "));
            let mut out = vec![line("work", self.1.apps(None).unwrap())];
            out.extend(self.1.app_groups().unwrap().into_iter().map(|g| line(&g.name, g.apps)));
            out
        }
        fn write(&self, p: &str) {
            fs::create_dir_all(self.0.join(p).parent().unwrap()).unwrap();
            fs::write(self.0.join(p), p).unwrap();
        }
        fn has(&self, p: &str) -> bool {
            self.0.join(p).exists()
        }
        fn id(&self, name: &str) -> i64 {
            self.1.app_groups().unwrap().into_iter().find(|g| g.name == name).unwrap().id
        }
    }
    impl Drop for Shelves {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn old_entries_move_into_named_folders() {
        let s = Shelves::new("old");
        s.write("apps/1766-0.lnk");
        s.write("apps/1767-0.url");
        let (social, music) = (s.id("社交"), s.id("音乐"));
        for (group, name, listed, link) in [
            (None, "VS Code", None, Some("1766-0.lnk")),
            (Some(social), "Steam: 聊天", None, Some("1767-0.url")),
            (Some(social), "微信", Some("wx"), None),
            (Some(music), "没了的", Some("bad"), None),
            (Some(music), "找不到的", None, Some("9.lnk")),
        ] {
            s.1 .0.execute("INSERT INTO app (app_group, name, listed, link) VALUES (?1, ?2, ?3, ?4)", params![group, name, listed, link]).unwrap();
        }
        let before = s.seen();
        let want = ["work: VS Code", "社交: Steam: 聊天 微信", "音乐: 没了的 找不到的", "影视: "];
        assert_eq!(before, want);
        for _ in 0..3 {
            assert_eq!(s.sync(), want, "一个都不少，也不重复");
        }
        assert!(s.has("apps-work/VS Code.lnk") && s.has("apps/社交/Steam- 聊天.url") && s.has("apps/社交/微信.lnk") && s.has("apps/影视"));
        assert!(!s.has("apps/1766-0.lnk") && !s.has("apps/1767-0.url"));
        let app = &s.1.app_groups().unwrap()[0].apps[0];
        assert_eq!(fs::read_to_string(s.1.app_file(&s.places(), app).unwrap()).unwrap(), "apps/1767-0.url");
    }

    #[test]
    fn follows_what_happens_in_explorer() {
        let s = Shelves::new("explorer");
        s.write("apps/社交/旧的.txt");
        assert_eq!(s.sync(), ["work: ", "社交: ", "音乐: ", "影视: "], "已有的文件夹直接用");
        s.write("apps/社交/Discord - Shortcut.lnk");
        s.write("apps/学车/题库.url");
        s.write("apps-work/VS Code.lnk");
        fs::create_dir_all(s.0.join("apps/空的")).unwrap();
        assert_eq!(s.sync(), ["work: VS Code", "社交: Discord", "音乐: ", "影视: ", "学车: 题库"]);
        // 改文件夹的名字，分组跟着改，应用还是原来那几个
        let app = s.1.app_groups().unwrap()[0].apps[0].id;
        fs::rename(s.0.join("apps/社交"), s.0.join("apps/聊天")).unwrap();
        assert_eq!(s.sync(), ["work: VS Code", "聊天: Discord", "音乐: ", "影视: ", "学车: 题库"]);
        assert_eq!(s.1.app_groups().unwrap()[0].apps[0].id, app);
        assert!(!s.has("apps/社交"));
        // 拿走快捷方式就不再显示；整个文件夹没了会重新建
        fs::remove_file(s.0.join("apps/聊天/Discord - Shortcut.lnk")).unwrap();
        s.1.add_app(Some(s.id("音乐")), "Spotify", From::List("sp", None)).unwrap();
        s.sync();
        assert!(s.has("apps/音乐/Spotify.lnk"));
        fs::remove_dir_all(s.0.join("apps/音乐")).unwrap();
        fs::remove_dir_all(s.0.join("apps/学车")).unwrap();
        assert_eq!(s.sync(), ["work: VS Code", "聊天: ", "音乐: Spotify", "影视: ", "学车: "]);
        assert!(s.has("apps/音乐/Spotify.lnk") && s.has("apps/学车"));
    }

    #[test]
    fn renaming_and_removing_groups_moves_folders() {
        let s = Shelves::new("groups");
        s.sync();
        s.write("apps/音乐/网易云.lnk");
        s.sync();
        let music = s.id("音乐");
        s.1.save_shelf(&s.places(), Some(music), " 听歌 ").unwrap();
        assert!(s.has("apps/听歌/网易云.lnk") && !s.has("apps/音乐"));
        assert!(s.1.save_shelf(&s.places(), Some(music), "影视").is_err());
        assert!(s.has("apps/听歌"));
                s.1.save_shelf(&s.places(), None, "A/B").unwrap();
        assert!(s.has("apps/A-B"));
        let want = ["work: ", "社交: ", "听歌: 网易云", "影视: ", "A/B: "];
        assert_eq!(s.sync(), want);
        let app = s.1.app_groups().unwrap()[1].apps[0].id;
        s.1.remove_app(&s.places(), app).unwrap();
        s.1.remove_app(&s.places(), app).unwrap();
        assert!(!s.has("apps/听歌/网易云.lnk"));
        s.1.remove_app_group(music).unwrap();
        assert!(!s.has("apps/听歌"));
        assert_eq!(s.sync(), ["work: ", "社交: ", "影视: ", "A/B: "]);
    }

    #[test]
    fn same_names_never_overwrite() {
        let s = Shelves::new("same");
        s.sync();
        s.write("apps/社交/QQ.url");
        assert_eq!(free_stem(&s.0.join("apps/社交"), "QQ"), "QQ (2)");
        assert_eq!(free_stem(&s.0.join("apps/社交"), "a?b"), "a-b");
    }

    #[test]
    fn choosing_another_folder_brings_everything_along() {
        let s = Shelves::new("move");
        s.write("apps/社交/QQ.url");
        s.write("apps/社交/说明.txt");
        s.write("apps-work/VS Code.lnk");
        s.1.add_app(None, "Word", From::List("word", None)).unwrap();
        s.write("生活/社交/QQ.url");
        s.write("code/project/main.py");
        s.write("code/Apps/Figma.lnk");
        s.sync();
        let ids = |s: &Shelves| s.1.apps(None).unwrap().iter().map(|a| a.id).collect::<Vec<_>>();
        let before = ids(&s);
        s.1.set("life_root", &s.0.join("生活").to_string_lossy()).unwrap();
        s.1.set("workspace_root", &s.0.join("code").to_string_lossy()).unwrap();
        let want = ["work: Word VS Code Figma", "社交: QQ QQ", "音乐: ", "影视: "];
        assert_eq!(s.sync(), want);
        assert_eq!(s.sync(), want);
        assert_eq!(ids(&s)[..2], before, "还是原来那几个，图标和名字不变");
        assert!(s.has("code/Apps/VS Code.lnk") && s.has("code/Apps/Word.lnk") && s.has("生活/社交/QQ (2).url") && s.has("生活/音乐"));
        assert!(s.has("apps/社交/说明.txt") && s.has("code/project/main.py") && !s.has("apps-work"));
        // 硬盘没接上：什么都不动，名单照样在
        fs::rename(s.0.join("code"), s.0.join("拔掉了")).unwrap();
        fs::rename(s.0.join("生活"), s.0.join("也拔掉了")).unwrap();
        assert_eq!(s.sync(), want);
        assert!(!s.has("code") && !s.has("生活"));
        assert!(s.1.save_shelf(&s.places(), None, "学车").is_err() && s.1.shelf(&s.places(), None).is_err());
        fs::rename(s.0.join("拔掉了"), s.0.join("code")).unwrap();
        fs::rename(s.0.join("也拔掉了"), s.0.join("生活")).unwrap();
        assert_eq!(s.sync(), want);
    }
}

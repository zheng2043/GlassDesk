//! 一次建好全部文件夹：在「文档」里建一个用户名字的文件夹，里面放生活、游戏、学校和工作台。
//! 已经有的直接用，里面的东西不改名、不移动、不删除。
use crate::{names::check_name, shelves};
use std::{fs, path::{Path, PathBuf}};

pub const LIFE: &str = "APP";
pub const GAMES: &str = "Game";
pub const WORK: &str = "WorkSpace";

#[derive(Debug, Clone, PartialEq)]
pub struct Home {
    pub root: PathBuf,
    pub life: PathBuf,
    pub games: PathBuf,
    pub school: PathBuf,
    pub work: PathBuf,
}

impl Home {
    /// 只算出放在哪里，不建。名字不能用时说明原因。
    pub fn plan(documents: &Path, name: &str, school: &str) -> Result<Home, String> {
        let (name, school) = (name.trim(), school.trim());
        check_name(name, "名字")?;
        check_name(school, "学校名")?;
        if let Some(taken) = [LIFE, GAMES, WORK].into_iter().find(|n| n.eq_ignore_ascii_case(school)) {
            return Err(format!("学校名不能叫 {taken}，那是另一个文件夹的名字"));
        }
        let root = documents.join(name);
        Ok(Home { life: root.join(LIFE), games: root.join(GAMES), school: root.join(school), work: root.join(WORK), root })
    }

    pub fn make(&self) -> Result<(), String> {
        let inner = [self.work.join(shelves::FILES), self.work.join(shelves::APPS)];
        for dir in [&self.life, &self.games, &self.school, &inner[0], &inner[1]] {
            fs::create_dir_all(dir).map_err(|e| format!("建不了 {}：{e}", dir.display()))?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn makes_every_folder_and_leaves_what_is_there() {
        let docs = std::env::temp_dir().join(format!("gd-home-{}", std::process::id()));
        let _ = fs::remove_dir_all(&docs);
        let home = Home::plan(&docs, " 小明 ", "XMUM").unwrap();
        assert!(!docs.exists(), "还没有建");
        assert_eq!(home.root, docs.join("小明"));
        fs::create_dir_all(docs.join("小明/Game")).unwrap();
        fs::write(docs.join("小明/Game/a.lnk"), "a").unwrap();
        home.make().unwrap();
        for dir in ["APP", "Game", "XMUM", "WorkSpace/Files", "WorkSpace/Apps"] {
            assert!(docs.join("小明").join(dir).is_dir(), "{dir}");
        }
        home.make().unwrap();
        assert_eq!(fs::read(docs.join("小明/Game/a.lnk")).unwrap(), b"a");
        // 有一个同名的文件挡着
        fs::write(docs.join("小红"), "").unwrap();
        assert!(Home::plan(&docs, "小红", "XMUM").unwrap().make().is_err());
        assert_eq!(fs::read(docs.join("小红")).unwrap(), b"");
        fs::remove_dir_all(&docs).unwrap();
    }

    #[test]
    fn refuses_names_that_would_land_somewhere_else() {
        let docs = Path::new("docs");
        for bad in ["", "  ", "..", ".", "a/b", r"a\b", "C:", "CON", "小明?"] {
            assert!(Home::plan(docs, bad, "XMUM").is_err(), "{bad}");
            assert!(Home::plan(docs, "小明", bad).is_err(), "{bad}");
        }
        for taken in ["app", "Game", "workspace"] {
            assert!(Home::plan(docs, "小明", taken).unwrap_err().contains("另一个文件夹"));
        }
        assert_eq!(Home::plan(docs, "", "XMUM").unwrap_err(), "请填写名字");
    }
}

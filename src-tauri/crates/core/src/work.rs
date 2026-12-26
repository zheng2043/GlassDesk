//! 自己做完的 Tutorial 和 Lab。放在课程的 Tutorial（或 Lab）文件夹里：`My work/<题目的名字>/`，
//! 第一次提交时才建。题目后来改名或挪走，照样认得是哪一份的。
use crate::{
    db::{err, Db, Result},
    files,
    homework::same_folder,
    names::{natural, safe_name, Role},
    study::{disk_id, folder_for, Course, Item},
};
use rusqlite::{params, OptionalExtension};
use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
};

const MINE: &str = "My work";

/// Tutorials 和 Labs 里的这个文件夹放的是自己的东西，里面的不是题目。
pub(crate) fn is_mine(name: &str) -> bool {
    name.eq_ignore_ascii_case(MINE)
}

fn stem(item: &Item) -> String {
    safe_name(&Path::new(&item.name).file_stem().unwrap_or_default().to_string_lossy(), "Work")
}

fn relative(course: &Path, dir: &Path) -> String {
    dir.strip_prefix(course).unwrap_or(dir).to_string_lossy().replace('\\', "/")
}

/// 存着自己文件的那些 `My work`。
fn homes(course: &Path) -> impl Iterator<Item = PathBuf> {
    let all = fs::read_dir(course).into_iter().flatten().flatten().map(|e| e.path().join(MINE));
    all.filter(|p| p.is_dir())
}

impl Db {
    fn work_row(&self, file: i64) -> Result<Option<(PathBuf, String, Option<String>)>> {
        self.0
            .query_row(
                "SELECT s.folder, c.name, w.folder, w.disk_id FROM work w JOIN course c ON c.id = w.course JOIN sem s ON s.id = c.sem
                 WHERE w.file = ?1 AND s.folder IS NOT NULL",
                [file],
                |r| Ok((Path::new(&r.get::<_, String>(0)?).join(r.get::<_, String>(1)?), r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(err)
    }

    /// 这份题目交的东西在哪里。还没交过，或者文件夹被删了，就是空。
    fn work_dir(&self, file: i64) -> Result<Option<PathBuf>> {
        let Some((course, folder, disk)) = self.work_row(file)? else { return Ok(None) };
        let dir = files::native(&course.join(&folder));
        if dir.is_dir() {
            return Ok(Some(dir));
        }
        // 它自己改了名，或者上面的 Tutorials 改了名
        let found = homes(&course).find_map(|home| same_folder(&home, disk.as_deref()));
        if let Some(dir) = &found {
            self.0.execute("UPDATE work SET folder = ?2 WHERE file = ?1", params![file, relative(&course, dir)]).map_err(err)?;
        }
        Ok(found)
    }

    fn keep_work(&self, file: i64, course: &Course, dir: &Path) -> Result<()> {
        self.0
            .execute(
                "INSERT INTO work VALUES (?1, ?2, ?3, ?4) ON CONFLICT(file) DO UPDATE SET course = ?2, folder = ?3, disk_id = ?4",
                params![file, course.id, relative(&course.path, dir), disk_id(dir)],
            )
            .map_err(err)?;
        Ok(())
    }

    /// 给每个 Tutorial 和 Lab 配上自己交过的文件。`My work` 里没人认领的留在其他资料里，不会不见。
    pub(crate) fn fill_work(&self, courses: &mut [Course]) -> Result<()> {
        let known: HashSet<i64> = {
            let mut st = self.0.prepare("SELECT file FROM work").map_err(err)?;
            let rows = st.query_map([], |r| r.get(0)).map_err(err)?;
            rows.collect::<rusqlite::Result<_>>().map_err(err)?
        };
        for c in courses {
            let practice = |i: &Item| matches!(i.role, Role::Tutorial | Role::Lab);
            let loose: Vec<(String, PathBuf)> = c.items.iter().filter(|i| i.mine && i.dir).map(|i| (i.name.to_lowercase(), i.path.clone())).collect();
            if loose.is_empty() && !c.items.iter().any(|i| i.id.is_some_and(|id| known.contains(&id))) {
                continue;
            }
            let mut claimed = HashSet::new();
            let mut dirs = vec![];
            for (n, i) in c.items.iter().enumerate().filter(|(_, i)| practice(i)) {
                let Some(id) = i.id.filter(|id| known.contains(id)) else { continue };
                if let Some(dir) = self.work_dir(id)? {
                    claimed.insert(dir.clone());
                    dirs.push((n, dir));
                }
            }
            // 换了电脑，或者自己先建好的：名字和唯一的一份题目一样，就是它的
            for (name, dir) in loose.iter().filter(|(_, d)| !claimed.contains(d)).cloned().collect::<Vec<_>>() {
                let mut same = c.items.iter().enumerate().filter(|(_, i)| practice(i) && i.id.is_some() && stem(i).to_lowercase() == name);
                let (Some((n, item)), None) = (same.next(), same.next()) else { continue };
                if dirs.iter().any(|(m, _)| *m == n) {
                    continue;
                }
                self.keep_work(item.id.unwrap(), c, &dir)?;
                claimed.insert(dir.clone());
                dirs.push((n, dir));
            }
            for (n, dir) in dirs {
                let mut all = files::list(&dir).unwrap_or_default();
                all.sort_by(|a, b| natural(&a.name, &b.name));
                c.items[n].work = all;
            }
            c.items.retain(|i| !i.mine || !claimed.contains(&i.path));
        }
        Ok(())
    }

    /// 提交要放进哪里，没有就建好。另外返回题目本身在哪里。
    pub fn make_work_dir(&mut self, root: &Path, file: i64) -> Result<(PathBuf, PathBuf)> {
        let all = self.study(root)?;
        let (course, item) = all
            .iter()
            .find_map(|c| c.items.iter().find(|i| i.id == Some(file)).map(|i| (c, i)))
            .filter(|(_, i)| matches!(i.role, Role::Tutorial | Role::Lab))
            .ok_or("找不到这份 Tutorial 或 Lab，可能刚被移走了")?;
        if let Some(dir) = self.work_dir(file)? {
            return Ok((dir, item.path.clone()));
        }
        let home = folder_for(course, item.role).join(MINE);
        let wanted = stem(item);
        // 同名的题目各用各的；已经有、又不知道是谁的文件夹，不往里面混
        let dir = (1..).map(|n| home.join(if n == 1 { wanted.clone() } else { format!("{wanted} ({n})") })).find(|d| !d.exists()).unwrap();
        fs::create_dir_all(&dir).map_err(|e| format!("建不了文件夹：{e}"))?;
        self.keep_work(file, course, &dir)?;
        Ok((dir, item.path.clone()))
    }

    /// 把交过的一项放进回收站。只认这份题目文件夹里最外一层的东西。
    pub fn remove_work(&mut self, file: i64, path: &Path) -> Result<()> {
        let dir = self.work_dir(file)?.ok_or("找不到它，可能刚被移走了")?;
        let ours = files::list(&dir).map_err(err)?.into_iter().any(|e| e.path == path);
        if !ours {
            return Err("找不到它，可能刚被移走了".into());
        }
        files::to_bin(path).map_err(|e| format!("删不了：{e}"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::{put, Dropped};

    struct Root(PathBuf, Db);
    impl Root {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("gd-work-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let r = Root(root, Db::memory().unwrap());
            r.file("in/answer.docx", "a");
            r.file("in/calc/main.py", "m");
            r.file("in/calc/tut3.py", "看着像题目");
            r.file("sem1/A/lecture/lecture1.pdf", "l1");
            r.file("sem1/A/tutorial/Tut1.pdf", "t1");
            r.file("sem1/A/tutorial/Tut2.pdf", "t2");
            r.file("sem1/A/Lab/lab1.pdf", "b1");
            let now = chrono::NaiveDate::from_ymd_opt(2027, 1, 1).unwrap().into();
            r.1.set_study_root(r.0.join("sem1").to_str().unwrap(), now).unwrap();
            r
        }
        fn file(&self, p: &str, text: &str) {
            let p = self.0.join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
        }
        fn mv(&self, a: &str, b: &str) {
            fs::create_dir_all(self.0.join(b).parent().unwrap()).unwrap();
            fs::rename(self.0.join(a), self.0.join(b)).unwrap();
        }
        fn items(&mut self) -> Vec<Item> {
            let root = self.0.join("sem1");
            self.1.study(&root).unwrap().into_iter().flat_map(|c| c.items).collect()
        }
        fn names(&mut self, role: Role) -> Vec<String> {
            self.items().into_iter().filter(|i| i.role == role).map(|i| i.name).collect()
        }
        fn id(&mut self, name: &str) -> i64 {
            self.items().into_iter().find(|i| i.name == name).unwrap_or_else(|| panic!("{name}")).id.unwrap()
        }
        fn work(&mut self, name: &str) -> Vec<String> {
            self.items().into_iter().find(|i| i.name == name).unwrap().work.into_iter().map(|e| e.name).collect()
        }
        fn submit(&mut self, name: &str, what: &str) {
            let (id, root) = (self.id(name), self.0.join("sem1"));
            let (dir, _) = self.1.make_work_dir(&root, id).unwrap();
            assert!(matches!(put(&self.0.join("in").join(what), &dir, true).unwrap(), Dropped::Done(_)));
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn work_goes_beside_the_questions_and_is_not_one_of_them() {
        let mut r = Root::new("beside");
        assert!(!r.0.join("sem1/A/tutorial/My work").exists());
        r.submit("Tut1.pdf", "answer.docx");
        r.submit("Tut1.pdf", "calc");
        r.submit("lab1.pdf", "answer.docx");
        assert!(r.0.join("sem1/A/tutorial/My work/Tut1/calc/tut3.py").is_file());
        assert!(r.0.join("sem1/A/Lab/My work/lab1/answer.docx").is_file());
        assert_eq!(r.work("Tut1.pdf"), ["answer.docx", "calc"]);
        assert_eq!((r.work("Tut2.pdf").len(), r.work("lab1.pdf").len()), (0, 1));
        // 交的东西没有混进题目、课件和其他资料
        assert_eq!(r.names(Role::Tutorial), ["Tut1.pdf", "Tut2.pdf"]);
        assert_eq!((r.names(Role::Lab).len(), r.names(Role::Chapter).len(), r.names(Role::Extra).len()), (1, 1, 0));
        // 同名的另存一份
        r.submit("Tut1.pdf", "calc");
        assert_eq!(r.work("Tut1.pdf"), ["answer.docx", "calc", "calc (2)"]);
    }

    #[test]
    fn renaming_either_side_keeps_them_together() {
        let mut r = Root::new("rename");
        r.submit("Tut1.pdf", "answer.docx");
        r.mv("sem1/A/tutorial/Tut1.pdf", "sem1/A/tutorial/week 2/Tutorial 1 (new).pdf");
        assert_eq!(r.work("Tutorial 1 (new).pdf"), ["answer.docx"]);
        r.mv("sem1/A/tutorial/My work/Tut1", "sem1/A/tutorial/My work/第一次");
        assert_eq!(r.work("Tutorial 1 (new).pdf"), ["answer.docx"]);
        r.mv("sem1/A/tutorial", "sem1/A/Tutorials");
        assert_eq!(r.work("Tutorial 1 (new).pdf"), ["answer.docx"]);
        r.mv("sem1/A", "sem1/Algebra");
        assert_eq!(r.work("Tutorial 1 (new).pdf"), ["answer.docx"]);
        // 文件夹自己删掉了，再交就重新建
        fs::remove_dir_all(r.0.join("sem1/Algebra/Tutorials/My work")).unwrap();
        assert!(r.work("Tutorial 1 (new).pdf").is_empty());
        r.submit("Tutorial 1 (new).pdf", "answer.docx");
        assert_eq!(r.work("Tutorial 1 (new).pdf"), ["answer.docx"]);
    }

    #[test]
    fn an_existing_folder_is_never_hidden_or_mixed_into() {
        let mut r = Root::new("existing");
        r.file("sem1/A/tutorial/My work/随手写的.txt", "x");
        r.file("sem1/A/tutorial/My work/期中复习/q.docx", "x");
        // 名字对得上的就是那一份的
        r.file("sem1/A/tutorial/My work/tut2/old.docx", "x");
        assert_eq!(r.names(Role::Extra), ["期中复习", "随手写的.txt"]);
        assert_eq!(r.names(Role::Tutorial), ["Tut1.pdf", "Tut2.pdf"]);
        assert_eq!(r.work("Tut2.pdf"), ["old.docx"]);
        // 题目被删掉以后，交过的东西还看得到
        r.submit("Tut1.pdf", "answer.docx");
        fs::remove_file(r.0.join("sem1/A/tutorial/Tut1.pdf")).unwrap();
        assert!(r.names(Role::Extra).contains(&"Tut1".to_string()));
        r.file("sem1/A/tutorial/Tut1.pdf", "t1 again");
        assert_eq!(r.work("Tut1.pdf"), ["answer.docx"]);
        assert_eq!(r.names(Role::Extra).len(), 2);
    }

    #[test]
    fn same_named_questions_keep_separate_folders() {
        let mut r = Root::new("same");
        r.file("sem1/A/tutorial/week 5/sheet.pdf", "w5");
        r.file("sem1/A/tutorial/week 6/sheet.pdf", "w6, longer");
        let ids: Vec<i64> = r.items().into_iter().filter(|i| i.name == "sheet.pdf").map(|i| i.id.unwrap()).collect();
        let root = r.0.join("sem1");
        for (id, folder) in ids.iter().zip(["sheet", "sheet (2)"]) {
            assert_eq!(r.1.make_work_dir(&root, *id).unwrap().0, root.join("A/tutorial/My work").join(folder));
        }
        assert_eq!(r.names(Role::Extra).len(), 0);
        let lecture = r.id("lecture1.pdf");
        assert!(r.1.make_work_dir(&root, lecture).is_err());
    }

    #[test]
    fn removes_only_what_was_submitted() {
        let mut r = Root::new("remove");
        r.submit("Tut1.pdf", "calc");
        let id = r.id("Tut1.pdf");
        let dir = r.0.join("sem1/A/tutorial/My work/Tut1");
        for bad in ["sem1/A/tutorial/Tut1.pdf", "sem1/A/tutorial/My work/Tut1/calc/main.py", "sem1/A/tutorial/My work"] {
            let p = r.0.join(bad);
            assert!(r.1.remove_work(id, &p).is_err());
            assert!(p.exists());
        }
        r.1.remove_work(id, &dir.join("calc")).unwrap();
        assert!(r.work("Tut1.pdf").is_empty());
    }

    #[test]
    fn undoing_takes_the_tick_back_unless_you_ticked_it_yourself() {
        let mut r = Root::new("tick");
        let id = r.id("Tut1.pdf");
        let op = |ticked| crate::db::FileOp { id: 0, moved: false, src: "a".into(), dst: "b".into(), dst_size: 1, dst_mtime: 1, ticked };
        assert!(r.1.tick_for_work(id).unwrap());
        assert!(!r.1.tick_for_work(id).unwrap());
        r.1.log_ops(&[op(Some(id))]).unwrap();
        r.1.untick_after_undo(id).unwrap();
        assert!(!r.items().iter().any(|i| i.read));
        r.1.tick_for_work(id).unwrap();
        r.1.log_ops(&[op(Some(id))]).unwrap();
        r.1.mark_read(id, false).unwrap();
        r.1.mark_read(id, true).unwrap();
        assert_eq!(r.1.last_ops().unwrap()[0].ticked, None);
    }
}

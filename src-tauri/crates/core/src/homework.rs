//! 每份作业在课程的 Assignments 里有自己的文件夹，分「题目」和「我的作业」两个子文件夹。
//! 第一次放东西或打开文件夹时才建，已有的文件一概不动。
use crate::{
    db::{err, Db, Result},
    files::{self, Entry},
    names::{natural, Role},
    study::{disk_id, folder_for, Course},
};
use rusqlite::{params, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Area {
    Questions,
    Work,
}

impl Area {
    fn folder(self) -> &'static str {
        match self {
            Area::Questions => "Questions",
            Area::Work => "My work",
        }
    }
}

#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Contents {
    pub questions: Vec<Entry>,
    pub work: Vec<Entry>,
}

/// 作业名变成文件夹名。
fn folder_name(name: &str) -> String {
    crate::names::safe_name(name, "Assignment")
}

/// 在 `parent` 这一层里，按磁盘给的编号找一个改过名的文件夹。
pub(crate) fn same_folder(parent: &Path, disk: Option<&str>) -> Option<PathBuf> {
    let disk = disk?;
    let all = fs::read_dir(parent).ok()?.flatten().map(|e| e.path());
    all.into_iter().find(|p| p.is_dir() && disk_id(p).as_deref() == Some(disk))
}

impl Db {
    /// 这份作业的文件夹。还没建过，或者被删了，就是空。
    fn homework_dir(&self, root: &Path, id: i64) -> Result<Option<PathBuf>> {
        let saved: Option<(String, String, Option<String>, Option<String>)> = self
            .0
            .query_row(
                "SELECT c.name, a.folder, a.disk_id, s.folder FROM assignment a JOIN course c ON c.id = a.folder_course JOIN sem s ON s.id = c.sem WHERE a.id = ?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )
            .optional()
            .map_err(err)?;
        let Some((course, folder, disk, home)) = saved else { return Ok(None) };
        // 课程可能在另一个学期的文件夹里
        let dir = files::native(&home.map_or_else(|| root.to_path_buf(), PathBuf::from).join(course).join(&folder));
        if dir.is_dir() {
            return Ok(Some(dir));
        }
        // 在资源管理器里改了名：在同一层里按编号找回来
        let Some(parent) = dir.parent() else { return Ok(None) };
        let found = same_folder(parent, disk.as_deref());
        if let Some(p) = &found {
            let name = p.file_name().unwrap_or_default().to_string_lossy();
            let folder = Path::new(&folder).with_file_name(&*name).to_string_lossy().replace('\\', "/");
            self.0.execute("UPDATE assignment SET folder = ?2 WHERE id = ?1", params![id, folder]).map_err(err)?;
        }
        Ok(found)
    }

    /// 需要时建好文件夹。同名的文件夹已经在那里、又不属于别的作业时，直接用它。
    pub fn make_homework_dir(&mut self, root: &Path, id: i64) -> Result<PathBuf> {
        if let Some(dir) = self.homework_dir(root, id)? {
            return Ok(dir);
        }
        let (course, name): (String, String) = self
            .0
            .query_row("SELECT course, name FROM assignment WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map_err(|_| "这份作业已经删掉了".to_string())?;
        let all = self.study(root)?;
        let course: &Course = all
            .iter()
            .find(|c| c.name.eq_ignore_ascii_case(&course))
            .ok_or_else(|| format!("学习文件夹里还没有「{course}」这门课"))?;
        let parent = folder_for(course, Role::Assignment);
        let wanted = folder_name(&name);
        let taken = |rel: &str| -> Result<bool> {
            self.0
                .query_row(
                    "SELECT count(*) > 0 FROM assignment WHERE folder_course = ?1 AND folder = ?2 COLLATE NOCASE AND id <> ?3",
                    params![course.id, rel, id],
                    |r| r.get(0),
                )
                .map_err(err)
        };
        for n in 1.. {
            let name = if n == 1 { wanted.clone() } else { format!("{wanted} ({n})") };
            let dir = parent.join(&name);
            let rel = dir.strip_prefix(&course.path).unwrap_or(&dir).to_string_lossy().replace('\\', "/");
            if taken(&rel)? || dir.is_file() {
                continue;
            }
            fs::create_dir_all(&dir).map_err(|e| format!("建不了文件夹：{e}"))?;
            self.0
                .execute(
                    "UPDATE assignment SET folder_course = ?2, folder = ?3, disk_id = ?4 WHERE id = ?1",
                    params![id, course.id, rel, disk_id(&dir)],
                )
                .map_err(err)?;
            return Ok(dir);
        }
        unreachable!()
    }

    pub fn homework_area(&mut self, root: &Path, id: i64, area: Area) -> Result<PathBuf> {
        let dir = self.make_homework_dir(root, id)?.join(area.folder());
        fs::create_dir_all(&dir).map_err(|e| format!("建不了文件夹：{e}"))?;
        Ok(dir)
    }

    /// 直接放在作业文件夹里、没分到两边的，算作题目。
    pub fn homework(&self, root: &Path, id: i64) -> Result<Contents> {
        let Some(dir) = self.homework_dir(root, id)? else { return Ok(Contents::default()) };
        let read = |area: Area| files::list(&dir.join(area.folder())).unwrap_or_default();
        let areas = [Area::Questions, Area::Work].map(Area::folder);
        let loose = files::list(&dir).map_err(|e| format!("读不了作业文件夹：{e}"))?;
        let mut questions = read(Area::Questions);
        questions.extend(loose.into_iter().filter(|e| !(e.dir && areas.iter().any(|a| e.name.eq_ignore_ascii_case(a)))));
        let mut work = read(Area::Work);
        for list in [&mut questions, &mut work] {
            list.sort_by(|a, b| natural(&a.name, &b.name));
        }
        Ok(Contents { questions, work })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db::Assignment;

    fn setup(name: &str) -> (PathBuf, Db) {
        let root = std::env::temp_dir().join(format!("gd-homework-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("数据结构")).unwrap();
        (root, Db::memory().unwrap())
    }
    fn add(db: &Db, course: &str, name: &str) -> i64 {
        db.save_assignment(&Assignment { id: None, course: course.into(), name: name.into(), due_date: None, due_time: None, kind: "group".into(), note: String::new(), submitted: false }, 1).unwrap();
        db.0.last_insert_rowid()
    }
    fn names(list: &[Entry]) -> Vec<&str> {
        list.iter().map(|e| e.name.as_str()).collect()
    }

    #[test]
    fn two_areas_in_their_own_folder() {
        let (root, mut db) = setup("areas");
        let id = add(&db, "数据结构", "Assignment 1: Trees");
        assert_eq!(db.homework(&root, id).unwrap(), Contents::default());
        assert!(!root.join("数据结构/Assignments").exists()); // 看一眼不会建文件夹
        let q = db.homework_area(&root, id, Area::Questions).unwrap();
        assert_eq!(q, root.join("数据结构/Assignments/Assignment 1- Trees/Questions"));
        for f in ["q10.pdf", "q2.pdf"] {
            fs::write(q.join(f), f).unwrap();
        }
        fs::write(db.homework_area(&root, id, Area::Work).unwrap().join("answer.docx"), "").unwrap();
        fs::write(q.parent().unwrap().join("data.csv"), "").unwrap();
        let c = db.homework(&root, id).unwrap();
        assert_eq!(names(&c.questions), ["data.csv", "q2.pdf", "q10.pdf"]);
        assert_eq!(names(&c.work), ["answer.docx"]);
        // Windows 的拖放、资源管理器和回收站不认混着 / 的路径
        #[cfg(windows)]
        for e in c.questions.iter().chain(&c.work) {
            assert!(!e.path.to_string_lossy().contains('/'), "{:?}", e.path);
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn follows_renames_and_never_shares_a_folder() {
        let (root, mut db) = setup("rename");
        // 已有的同义文件夹和里面的东西直接沿用
        fs::create_dir_all(root.join("数据结构/Homework/A1")).unwrap();
        fs::write(root.join("数据结构/Homework/A1/spec.pdf"), "old").unwrap();
        fs::write(root.join("数据结构/Homework/A9.pdf"), "loose").unwrap();
        let (a, b) = (add(&db, "数据结构", "A1"), add(&db, "数据结构", "a1"));
        assert_eq!(db.make_homework_dir(&root, a).unwrap(), root.join("数据结构/Homework/A1"));
        assert_eq!(names(&db.homework(&root, a).unwrap().questions), ["spec.pdf"]);
        assert_eq!(db.make_homework_dir(&root, b).unwrap(), root.join("数据结构/Homework/a1 (2)"));
        // 作业文件夹和课程文件夹先后改名
        fs::rename(root.join("数据结构/Homework/A1"), root.join("数据结构/Homework/First one")).unwrap();
        assert_eq!(names(&db.homework(&root, a).unwrap().questions), ["spec.pdf"]);
        db.study(&root).unwrap();
        fs::rename(root.join("数据结构"), root.join("Data Structures")).unwrap();
        db.study(&root).unwrap();
        assert_eq!(names(&db.homework(&root, a).unwrap().questions), ["spec.pdf"]);
        // 作业改了课程，文件仍在原处找得到
        let mut item = db.assignments(1).unwrap().into_iter().find(|x| x.id == Some(a)).unwrap();
        item.course = "别的课".into();
        db.save_assignment(&item, 1).unwrap();
        assert_eq!(names(&db.homework(&root, a).unwrap().questions), ["spec.pdf"]);
        assert_eq!(fs::read_to_string(root.join("Data Structures/Homework/A9.pdf")).unwrap(), "loose");
        // 删掉记录不碰文件
        db.delete_assignment(a).unwrap();
        assert!(root.join("Data Structures/Homework/First one/spec.pdf").exists());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unknown_course_is_explained_and_odd_names_are_safe() {
        let (root, mut db) = setup("unknown");
        let id = add(&db, "网络", "A1");
        assert!(db.make_homework_dir(&root, id).unwrap_err().contains("网络"));
        assert!(!root.join("网络").exists());
        for (name, want) in [("", "Assignment"), ("../x", "-x"), ("CON", "Assignment"), ("a/b?", "a-b-"), ("...", "Assignment")] {
            assert_eq!(folder_name(name), want, "{name}");
        }
        fs::remove_dir_all(root).unwrap();
    }
}

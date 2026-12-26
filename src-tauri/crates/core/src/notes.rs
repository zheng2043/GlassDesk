//! 用户自己的笔记。都是课程 Notes 文件夹里的普通文件，数据库只记它是哪份课件的。
//! 在 App 里写的那份是 `.txt`，每份课件最多一份；拖进来的文件不限。
use crate::{
    db::{err, Db, Result},
    files,
    names::Role,
    study::{folder_for, Course},
};
use rusqlite::params;
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Note {
    pub text: String,
    /// 存的时候带回来，用来发现文件有没有在别处改过
    pub stamp: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Saved {
    pub stamp: String,
    /// 需要告诉用户的事
    pub message: Option<String>,
}

fn stamp(p: &Path) -> Result<String> {
    files::stamp(p).map(|(size, time)| format!("{size}:{time}")).map_err(err)
}

/// 先写到旁边再换过去，写到一半断电也不会弄坏原来的。
fn replace(path: &Path, text: &str) -> io::Result<()> {
    let name = path.file_name().unwrap_or_default().to_string_lossy();
    let draft = path.with_file_name(format!(".{name}.tmp"));
    let write = || {
        let mut f = fs::File::create(&draft)?;
        io::Write::write_all(&mut f, text.as_bytes())?;
        f.sync_all()?;
        drop(f);
        fs::rename(&draft, path)
    };
    write().inspect_err(|_| {
        let _ = fs::remove_file(&draft);
    })
}

fn read(path: &Path) -> Result<String> {
    let text = String::from_utf8(fs::read(path).map_err(err)?).map_err(|_| "这份笔记换过编码，请双击用别的程序打开".to_string())?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(&text).replace("\r\n", "\n"))
}

/// 列表里显示的开头几个字。
pub(crate) fn preview(path: &Path) -> Option<String> {
    let mut start = vec![];
    io::Read::read_to_end(&mut io::Read::take(fs::File::open(path).ok()?, 400), &mut start).ok()?;
    let text = String::from_utf8_lossy(&start);
    let line = text.trim_start_matches('\u{feff}').lines().map(str::trim).find(|l| !l.is_empty())?;
    Some(line.chars().filter(|c| *c != '\u{fffd}').take(80).collect())
}

fn find(all: &[Course], file: i64) -> Option<(&Course, &crate::study::Item)> {
    all.iter().find_map(|c| c.items.iter().find(|i| i.id == Some(file)).map(|i| (c, i)))
}

impl Db {
    /// 在 App 里写的那份笔记现在在哪里。
    fn typed_note(&mut self, root: &Path, chapter: i64) -> Result<Option<(i64, PathBuf)>> {
        let look = |db: &Db| -> Result<Vec<(i64, PathBuf)>> {
            let mut st = db
                .0
                .prepare(
                    "SELECT f.id, c.name, f.rel_path FROM note n JOIN file f ON f.id = n.file JOIN course c ON c.id = f.course
                     WHERE n.chapter = ?1 AND n.typed ORDER BY f.id DESC",
                )
                .map_err(err)?;
            let rows = st
                .query_map([chapter], |r| Ok((r.get(0)?, root.join(r.get::<_, String>(1)?).join(r.get::<_, String>(2)?))))
                .map_err(err)?;
            rows.collect::<rusqlite::Result<_>>().map_err(err)
        };
        let known = look(self)?;
        if known.is_empty() {
            return Ok(None);
        }
        if let Some(n) = known.into_iter().find(|(_, p)| p.is_file()) {
            return Ok(Some(n));
        }
        // 改过名或挪过：重新读一遍文件夹就能对上
        self.study(root)?;
        Ok(look(self)?.into_iter().find(|(_, p)| p.is_file()))
    }

    pub fn note(&mut self, root: &Path, chapter: i64) -> Result<Option<Note>> {
        let Some((_, path)) = self.typed_note(root, chapter)? else { return Ok(None) };
        Ok(Some(Note { stamp: stamp(&path)?, text: read(&path)? }))
    }

    /// 存下写的内容，第一次存时才建文件。文件在别处改过时另存一份，两边都留着。
    pub fn save_note(&mut self, root: &Path, chapter: i64, text: &str, seen: Option<&str>) -> Result<Saved> {
        let mut message = None;
        if let Some((id, path)) = self.typed_note(root, chapter)? {
            let now = stamp(&path)?;
            if read(&path).is_ok_and(|t| t == text) {
                return Ok(Saved { stamp: now, message });
            }
            if seen == Some(now.as_str()) {
                replace(&path, text).map_err(|e| format!("没存上：{e}"))?;
                return Ok(Saved { stamp: stamp(&path)?, message });
            }
            self.0.execute("UPDATE note SET typed = 0 WHERE file = ?1", [id]).map_err(err)?;
            message = Some("这份笔记在别处改过，你刚写的另存成了一份，原来的没有动".into());
        }
        let all = self.study(root)?;
        let (course, item) = find(&all, chapter).ok_or("找不到这份课件，可能刚被移走了")?;
        let dir = folder_for(course, Role::Note);
        fs::create_dir_all(&dir).map_err(|e| format!("建不了笔记文件夹：{e}"))?;
        let stem = Path::new(&item.name).file_stem().unwrap_or_default().to_string_lossy().into_owned();
        let path = files::free_name(&dir, Path::new(&format!("{stem} notes.txt")));
        // 只新建，绝不盖掉已有的
        let made = fs::OpenOptions::new().write(true).create_new(true).open(&path);
        made.and_then(|mut f| io::Write::write_all(&mut f, text.as_bytes()).and_then(|()| f.sync_all())).map_err(|e| format!("没存上：{e}"))?;
        self.attach(root, chapter, &[path.clone()], true)?;
        Ok(Saved { stamp: stamp(&path)?, message })
    }

    /// 把 Notes 里的文件记到这份课件名下。
    pub fn attach(&mut self, root: &Path, chapter: i64, paths: &[PathBuf], typed: bool) -> Result<()> {
        let all = self.study(root)?;
        for i in all.iter().flat_map(|c| &c.items).filter(|i| i.role == Role::Note && paths.contains(&i.path)) {
            self.0
                .execute("INSERT OR IGNORE INTO note (file, chapter, typed) VALUES (?1, ?2, ?3)", params![i.id, chapter, typed])
                .map_err(err)?;
        }
        Ok(())
    }

    /// 这份课件的笔记文件该放在哪里。
    pub fn note_dir(&mut self, root: &Path, chapter: i64) -> Result<PathBuf> {
        let all = self.study(root)?;
        let (course, _) = find(&all, chapter).ok_or("找不到这份课件，可能刚被移走了")?;
        Ok(folder_for(course, Role::Note))
    }

    /// 放进回收站。只认笔记，别的文件一概不删；从回收站还原后仍记在原来的课件名下。
    pub fn delete_note(&mut self, root: &Path, file: i64) -> Result<()> {
        let all = self.study(root)?;
        let (_, item) = find(&all, file).filter(|(_, i)| i.role == Role::Note).ok_or("找不到这份笔记，可能已经删了")?;
        files::to_bin(&item.path).map_err(|e| format!("删不了：{e}"))
    }

    /// 清空了在 App 里写的那份，就把文件放进回收站，里面是清空之前的内容。
    pub fn clear_note(&mut self, root: &Path, chapter: i64) -> Result<()> {
        match self.typed_note(root, chapter)? {
            Some((_, path)) => files::to_bin(&path).map_err(|e| format!("删不了：{e}")),
            None => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::study::Item;

    struct Root(PathBuf, Db);
    impl Root {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("gd-notes-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let r = Root(root, Db::memory().unwrap());
            r.file("A/lecture/lecture1.pdf", "l1");
            r.file("A/lecture/lecture2.pdf", "l2");
            r
        }
        fn file(&self, p: &str, text: &str) -> PathBuf {
            let p = self.0.join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            p
        }
        fn mv(&self, a: &str, b: &str) {
            fs::create_dir_all(self.0.join(b).parent().unwrap()).unwrap();
            fs::rename(self.0.join(a), self.0.join(b)).unwrap();
        }
        fn items(&mut self) -> Vec<Item> {
            self.1.study(&self.0).unwrap().into_iter().flat_map(|c| c.items).collect()
        }
        fn item(&mut self, name: &str) -> Item {
            self.items().into_iter().find(|i| i.name == name).unwrap_or_else(|| panic!("{name}"))
        }
        fn save(&mut self, chapter: i64, text: &str, seen: Option<&str>) -> Saved {
            self.1.save_note(&self.0, chapter, text, seen).unwrap()
        }
        fn text(&mut self, chapter: i64) -> Option<String> {
            self.1.note(&self.0, chapter).unwrap().map(|n| n.text)
        }
        fn exists(&self, p: &str) -> bool {
            self.0.join(p).exists()
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_typed_note_is_an_ordinary_file_that_follows_its_lecture() {
        let mut r = Root::new("typed");
        let l1 = r.item("lecture1.pdf").id.unwrap();
        assert_eq!(r.text(l1), None);
        assert!(!r.exists("A/Notes"), "没写之前不建文件夹");
        let s = r.save(l1, "极限\n第二行", None);
        assert_eq!(fs::read_to_string(r.0.join("A/Notes/lecture1 notes.txt")).unwrap(), "极限\n第二行");
        let n = r.item("lecture1 notes.txt");
        assert_eq!((n.role, n.note_of, n.typed, n.preview.as_deref()), (Role::Note, vec![l1], true, Some("极限")));
        // 没有混进课件和其他资料里
        assert_eq!(r.items().iter().filter(|i| i.role == Role::Chapter).count(), 2);
        assert!(r.items().iter().all(|i| i.role != Role::Extra));
        r.save(l1, "改过的", Some(&s.stamp));
        assert_eq!(fs::read_dir(r.0.join("A/Notes")).unwrap().count(), 1);

        // 课件改名、换文件夹，笔记自己改名，都还对得上
        r.mv("A/lecture/lecture1.pdf", "A/lecture/week 1/Limits.pdf");
        assert_eq!(r.item("Limits.pdf").id, Some(l1));
        assert_eq!(r.text(l1).as_deref(), Some("改过的"));
        r.mv("A/Notes/lecture1 notes.txt", "A/Notes/我的极限.txt");
        assert_eq!(r.text(l1).as_deref(), Some("改过的"));
        r.mv("A", "Calculus");
        assert_eq!(r.text(l1).as_deref(), Some("改过的"));
        assert_eq!(r.item("我的极限.txt").note_of, [l1]);
    }

    #[test]
    fn dragging_a_lecture_out_and_back_loses_nothing() {
        let mut r = Root::new("out");
        r.file("A/tutorial/tut1.pdf", "t1");
        let desk = std::env::temp_dir().join(format!("gd-notes-desk-{}", std::process::id()));
        fs::create_dir_all(&desk).unwrap();
        let (l1, t1) = (r.item("lecture1.pdf").id.unwrap(), r.item("tut1.pdf").id.unwrap());
        r.1.mark_read(l1, true).unwrap();
        r.1.set_link(t1, &[l1]).unwrap();
        r.save(l1, "要背的", None);
        let whole = |r: &mut Root| {
            let l = r.item("lecture1.pdf");
            let t = r.item("tut1.pdf").link.unwrap();
            (l.id, l.read, t.chapters, r.item("lecture1 notes.txt").note_of, r.text(l1))
        };
        let before = whole(&mut r);
        assert_eq!(before, (Some(l1), true, vec![l1], vec![l1], Some("要背的".into())));

        // 拖到桌面，面板照常刷新；再从桌面拖回来，放到同一个或别的子文件夹
        for back in ["A/lecture", "A/lecture/week 1"] {
            let here = r.item("lecture1.pdf").path;
            let out = desk.join("lecture1.pdf");
            fs::rename(&here, &out).unwrap();
            for _ in 0..2 {
                assert!(r.items().iter().all(|i| i.name != "lecture1.pdf"));
            }
            fs::create_dir_all(r.0.join(back)).unwrap();
            assert!(matches!(files::put(&out, &r.0.join(back), false).unwrap(), files::Dropped::Done(_)));
            assert_eq!(whole(&mut r), before, "{back}");
        }
        // 拖去别的盘是复制，绕一圈回来的是另一个文件，也认得
        let here = r.item("lecture1.pdf").path;
        let (bytes, time) = (fs::read(&here).unwrap(), fs::metadata(&here).unwrap().modified().unwrap());
        fs::remove_file(&here).unwrap();
        r.items();
        let again = r.file("A/lecture/lecture1.pdf", std::str::from_utf8(&bytes).unwrap());
        fs::File::options().write(true).open(&again).unwrap().set_modified(time).unwrap();
        assert_eq!(whole(&mut r), before);
        let _ = fs::remove_dir_all(&desk);
    }

    #[test]
    fn never_writes_over_what_someone_else_wrote() {
        let mut r = Root::new("conflict");
        let (l1, l2) = (r.item("lecture1.pdf").id.unwrap(), r.item("lecture2.pdf").id.unwrap());
        // 同名的文件早就在那里
        let old = r.file("A/Notes/lecture1 notes.txt", "以前手写的");
        let s = r.save(l1, "新写的", None);
        assert_eq!(fs::read_to_string(&old).unwrap(), "以前手写的");
        assert!(r.exists("A/Notes/lecture1 notes (2).txt"));
        // 用记事本改过：两边都留着，以后写的进新的那份
        fs::write(r.0.join("A/Notes/lecture1 notes (2).txt"), "记事本里改的").unwrap();
        let s2 = r.save(l1, "App 里改的", Some(&s.stamp));
        assert!(s2.message.is_some());
        assert_eq!(fs::read_to_string(r.0.join("A/Notes/lecture1 notes (2).txt")).unwrap(), "记事本里改的");
        assert_eq!(r.text(l1).as_deref(), Some("App 里改的"));
        assert_eq!(r.save(l1, "再改", Some(&s2.stamp)).message, None);
        assert_eq!(r.text(l1).as_deref(), Some("再改"));
        // 内容一样就不动
        assert_eq!(r.save(l1, "再改", None).message, None);
        assert_eq!(r.text(l2), None);
        // Notes 里自己放的文件也列出来，只是还没对应课件
        assert!(r.item("lecture1 notes.txt").note_of.is_empty());
    }

    #[test]
    fn dropped_files_belong_to_a_lecture_and_deleting_only_touches_notes() {
        let mut r = Root::new("drop");
        let (l1, l2) = (r.item("lecture1.pdf").id.unwrap(), r.item("lecture2.pdf").id.unwrap());
        let root = r.0.clone();
        let dir = r.1.note_dir(&root, l1).unwrap();
        assert_eq!(dir, root.join("A/Notes"));
        let photo = r.file("A/Notes/照片.jpg", "x");
        r.1.attach(&root, l1, &[photo.clone()], false).unwrap();
        r.1.attach(&root, l2, &[photo], false).unwrap();
        let n = r.item("照片.jpg");
        assert_eq!((n.note_of.clone(), n.typed, n.preview), (vec![l1, l2], false, None));
        assert!(r.1.delete_note(&root, l1).is_err(), "课件不能当笔记删");
        assert!(r.exists("A/lecture/lecture1.pdf"));
        r.1.delete_note(&root, n.id.unwrap()).unwrap();
        assert!(!r.exists("A/Notes/照片.jpg"));
        // 清空就是把文件放进回收站
        r.save(l1, "x", None);
        r.1.clear_note(&root, l1).unwrap();
        assert_eq!(r.text(l1), None);
        r.1.clear_note(&root, l1).unwrap();
        // 之后还能再写
        r.save(l1, "y", None);
        assert_eq!(r.text(l1).as_deref(), Some("y"));
    }

    #[test]
    fn a_folder_sorted_as_something_else_is_left_alone() {
        let mut r = Root::new("other");
        r.file("A/Notes/老师的.pdf", "x");
        let l1 = r.item("lecture1.pdf").id.unwrap();
        let course = r.1.study(&r.0.clone()).unwrap()[0].id;
        r.1.set_folder_role(course, "Notes", Role::Extra).unwrap();
        assert_eq!(r.item("老师的.pdf").role, Role::Extra);
        r.save(l1, "x", None);
        assert!(r.exists("A/My notes/lecture1 notes.txt") && !r.exists("A/Notes/lecture1 notes.txt"));
    }
}

//! 读取学习文件夹：每个子文件夹是一门课。文件夹是唯一的真相，数据库只记「读过没有」和你改过的分类。
//! 改名、移动或替换文件后，靠磁盘给文件的编号认出它还是同一个，已读记录不会丢。
use crate::{
    db::{err, Db, Result},
    files::{hidden, mtime, Entry},
    matching::{self, Decision, Link},
    names::{check_folder_name, folder_role, folder_span, natural, role_of, span, Role, Span},
    notes, work,
};
use rusqlite::params;
use serde::Serialize;
use std::{
    collections::{HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
};

/// 一门课最多读这么多文件，防止选错文件夹时把整个硬盘扫一遍
const MAX_FILES: usize = 2000;
const MAX_DEPTH: u32 = 4;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Item {
    /// 课件、Tutorial 和 Lab 才有编号，用来记已读
    pub id: Option<i64>,
    pub name: String,
    pub path: PathBuf,
    pub role: Role,
    /// 在课程文件夹下的哪个子文件夹里，直接放在课程下时为空
    pub folder: String,
    pub dir: bool,
    pub read: bool,
    #[serde(skip)]
    rel: String,
    #[serde(skip)]
    size: i64,
    #[serde(skip)]
    mtime: i64,
    #[serde(skip)]
    pub(crate) span: Option<Span>,
    /// 只有 Tutorial 和 Lab 有：对应哪些课件
    pub link: Option<Link>,
    /// 只有笔记有：是哪些课件的
    pub note_of: Vec<i64>,
    /// 在 App 里写的那份
    pub typed: bool,
    pub preview: Option<String>,
    /// 只有 Tutorial 和 Lab 有：自己交过的
    pub work: Vec<Entry>,
    /// 在 `My work` 里
    #[serde(skip)]
    pub(crate) mine: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Course {
    pub id: i64,
    pub name: String,
    pub path: PathBuf,
    /// 已经有的子文件夹和它的分类
    pub folders: Vec<(String, Role)>,
    pub items: Vec<Item>,
    /// Tutorial 1 和 Lab 1 从第几章开始算，0 表示第 1 章
    pub offsets: Offsets,
    /// 手动配对的几个都差同样多，问要不要整门课都这样
    pub offer: Option<(Role, i32)>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize)]
pub struct Offsets {
    pub tutorial: i32,
    pub lab: i32,
}

impl Offsets {
    pub fn of(&self, role: Role) -> i32 {
        if role == Role::Lab { self.lab } else { self.tutorial }
    }
}

/// 磁盘给文件或文件夹的编号，改名和同盘移动后不变。
pub(crate) fn disk_id(path: &Path) -> Option<String> {
    #[cfg(windows)]
    return crate::win32::disk_id(path);
    #[cfg(not(windows))]
    {
        use std::os::unix::fs::MetadataExt;
        fs::symlink_metadata(path).ok().map(|m| format!("{}:{}", m.dev(), m.ino()))
    }
}

fn half_downloaded(name: &str) -> bool {
    let ext = Path::new(name).extension().unwrap_or_default().to_ascii_lowercase();
    ["crdownload", "part", "partial", "tmp", "download"].iter().any(|e| ext == *e)
}

struct Found {
    name: String,
    path: PathBuf,
    dir: bool,
    size: i64,
    mtime: i64,
}

/// 一层文件夹里看得见的东西。链接不跟进去，免得绕圈。
fn entries(dir: &Path) -> io::Result<Vec<Found>> {
    Ok(fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let m = e.metadata().ok()?;
            let skip = hidden(&name, &m) || half_downloaded(&name) || m.file_type().is_symlink();
            (!skip).then(|| Found { name, path: e.path(), dir: m.is_dir(), size: m.len() as i64, mtime: mtime(&m) })
        })
        .collect())
}

struct Walk<'a> {
    /// 第一层子文件夹的名字
    folder: &'a str,
    role: Role,
    /// `Week 3` 这样的文件夹里什么都可能有，里面的文件各自看名字
    mixed: bool,
    span: Option<Span>,
    mine: bool,
}

fn add(out: &mut Vec<Item>, root: &Path, f: Found, w: &Walk) {
    let role = if w.mixed { role_of(&f.name).unwrap_or(w.role) } else { w.role };
    let rel = f.path.strip_prefix(root).unwrap_or(&f.path).to_string_lossy().replace('\\', "/");
    out.push(Item {
        id: None,
        // 按次分的文件夹说了算：Week 3 里的 part 2 仍是第 3 周
        span: w.span.or_else(|| span(&f.name)),
        link: None,
        note_of: vec![],
        typed: false,
        preview: None,
        work: vec![],
        mine: w.mine,
        name: f.name,
        path: f.path,
        role,
        folder: w.folder.into(),
        dir: f.dir,
        read: false,
        rel,
        size: f.size,
        mtime: f.mtime,
    });
}

fn walk(out: &mut Vec<Item>, root: &Path, dir: &Path, w: &Walk, depth: u32) {
    for f in entries(dir).unwrap_or_default() {
        if out.len() >= MAX_FILES {
            return;
        }
        // 作业、笔记和其他资料只列第一层，子文件夹整个当一项
        let whole = matches!(w.role, Role::Assignment | Role::Note | Role::Extra) && !w.mixed;
        let mine = f.dir && depth == 1 && !w.mixed && matches!(w.role, Role::Tutorial | Role::Lab) && work::is_mine(&f.name);
        if !f.dir || whole {
            add(out, root, f, w);
        } else if mine {
            walk(out, root, &f.path, &Walk { role: Role::Extra, span: None, mine, ..*w }, depth + 1);
        } else if depth < MAX_DEPTH {
            let span = w.span.or_else(|| folder_span(&f.name));
            walk(out, root, &f.path, &Walk { span, ..*w }, depth + 1);
        }
    }
}

/// 读一门课的文件夹。`chosen` 是用户手动改过的分类。
fn read_course(dir: &Path, chosen: &HashMap<String, Role>) -> io::Result<(Vec<(String, Role)>, Vec<Item>)> {
    let (mut folders, mut items) = (vec![], vec![]);
    let loose = Walk { folder: "", role: Role::Chapter, mixed: true, span: None, mine: false };
    for f in entries(dir)? {
        if !f.dir {
            add(&mut items, dir, f, &loose);
            continue;
        }
        let span = folder_span(&f.name);
        let guess = folder_role(&f.name).or(span.map(|_| Role::Chapter));
        let manual = chosen.get(&f.name).copied();
        let role = manual.or(guess).unwrap_or(Role::Extra);
        // Week 3、Lecture 3 是「第三次课的全部东西」，Tutorials 则整个都是 Tutorial
        let mixed = manual.is_none() && span.is_some() && role == Role::Chapter;
        walk(&mut items, dir, &f.path, &Walk { folder: &f.name, role, mixed, span, mine: false }, 1);
        folders.push((f.name, role));
    }
    folders.sort_by(|a, b| natural(&a.0, &b.0));
    items.sort_by(|a, b| {
        let num = |i: &Item| i.span.map_or((true, 0), |s| (false, s.from));
        num(a).cmp(&num(b)).then_with(|| natural(&a.name, &b.name)).then_with(|| a.rel.cmp(&b.rel))
    });
    Ok((folders, items))
}

struct Row {
    id: i64,
    course: i64,
    rel: String,
    disk: Option<String>,
    size: i64,
    mtime: i64,
    read: bool,
    sem: i64,
}

/// 只有这些有编号，用来记已读、配对和笔记
fn tracked(i: &Item) -> bool {
    !i.dir && matches!(i.role, Role::Chapter | Role::Tutorial | Role::Lab | Role::Note)
}

impl Db {
    /// 读一遍整个学习文件夹，并把已读记录对上。
    pub fn study(&mut self, root: &Path) -> Result<Vec<Course>> {
        let mut dirs: Vec<Found> =
            entries(root).map_err(|e| format!("读不了学习文件夹：{e}"))?.into_iter().filter(|f| f.dir).collect();
        dirs.sort_by(|a, b| natural(&a.name, &b.name));
        let sem = self.sem_at(root)?;
        let ids = self.match_courses(sem, &dirs)?;
        let mut chosen: HashMap<i64, HashMap<String, Role>> = HashMap::new();
        {
            let mut st = self.0.prepare("SELECT course, folder, role FROM folder_role").map_err(err)?;
            let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get::<_, String>(2)?))).map_err(err)?;
            for (course, folder, role) in rows.collect::<rusqlite::Result<Vec<(i64, String, String)>>>().map_err(err)? {
                if let Some(role) = Role::parse(&role) {
                    chosen.entry(course).or_default().insert(folder, role);
                }
            }
        }
        let mut courses = vec![];
        for (d, id) in dirs.into_iter().zip(ids) {
            let empty = HashMap::new();
            // 某一门课读不了时，其他课照常显示
            let (folders, items) = read_course(&d.path, chosen.get(&id).unwrap_or(&empty)).unwrap_or_default();
            courses.push(Course { id, name: d.name, path: d.path, folders, items, offsets: Offsets::default(), offer: None });
        }
        self.match_files(sem, &mut courses)?;
        self.link(&mut courses)?;
        self.fill_notes(&mut courses)?;
        self.fill_work(&mut courses)?;
        Ok(courses)
    }

    fn match_courses(&mut self, sem: i64, dirs: &[Found]) -> Result<Vec<i64>> {
        struct Known {
            id: i64,
            name: String,
            disk: Option<String>,
            sem: i64,
            folder: Option<String>,
        }
        let known: Vec<Known> = {
            let mut st = self.0.prepare("SELECT c.id, c.name, c.disk_id, c.sem, s.folder FROM course c JOIN sem s ON s.id = c.sem").map_err(err)?;
            let rows = st
                .query_map([], |r| Ok(Known { id: r.get(0)?, name: r.get(1)?, disk: r.get(2)?, sem: r.get(3)?, folder: r.get(4)? }))
                .map_err(err)?;
            rows.collect::<rusqlite::Result<_>>().map_err(err)?
        };
        let here: HashSet<&str> = dirs.iter().map(|d| d.name.as_str()).collect();
        let mut out = vec![];
        for d in dirs {
            if let Some(k) = known.iter().find(|k| k.sem == sem && k.name == d.name) {
                out.push(k.id);
                continue;
            }
            let disk = disk_id(&d.path);
            // 文件夹改了名，或者整个搬到了另一个学期：原来的位置不在了，编号却对得上
            let gone = |k: &Known| {
                if k.sem == sem {
                    !here.contains(k.name.as_str())
                } else {
                    k.folder.as_ref().is_none_or(|f| !Path::new(f).join(&k.name).is_dir())
                }
            };
            let renamed = known.iter().find(|k| k.disk.is_some() && k.disk == disk && !out.contains(&k.id) && gone(k));
            let tx = self.0.transaction().map_err(err)?;
            if let Some(k) = renamed {
                tx.execute("UPDATE course SET name = ?2, sem = ?3 WHERE id = ?1", params![k.id, d.name, sem]).map_err(err)?;
                for table in ["exam", "assignment"] {
                    tx.execute(&format!("UPDATE {table} SET course = ?2 WHERE course = ?1 AND sem = ?3"), params![k.name, d.name, k.sem])
                        .map_err(err)?;
                }
                out.push(k.id);
            } else {
                tx.execute("INSERT INTO course (sem, name, disk_id) VALUES (?1, ?2, ?3)", params![sem, d.name, disk]).map_err(err)?;
                out.push(tx.last_insert_rowid());
            }
            tx.commit().map_err(err)?;
        }
        Ok(out)
    }

    fn match_files(&mut self, sem: i64, courses: &mut [Course]) -> Result<()> {
        let rows: Vec<Row> = {
            let mut st =
                self.0.prepare("SELECT f.id, f.course, f.rel_path, f.disk_id, f.size, f.mtime, f.read_at IS NOT NULL, c.sem FROM file f JOIN course c ON c.id = f.course").map_err(err)?;
            let rows = st
                .query_map([], |r| {
                    Ok(Row { id: r.get(0)?, course: r.get(1)?, rel: r.get(2)?, disk: r.get(3)?, size: r.get(4)?, mtime: r.get(5)?, read: r.get(6)?, sem: r.get(7)? })
                })
                .map_err(err)?;
            rows.collect::<rusqlite::Result<_>>().map_err(err)?
        };
        let by_path: HashMap<(i64, &str), usize> = rows.iter().enumerate().map(|(i, r)| ((r.course, r.rel.as_str()), i)).collect();
        let here: HashSet<(i64, String)> =
            courses.iter().flat_map(|c| c.items.iter().filter(|i| tracked(i)).map(|i| (c.id, i.rel.clone()))).collect();
        // 别的学期的文件，要去它原来的地方看一眼才知道是不是真的搬走了。
        // 那个学期的文件夹整个打不开时（例如硬盘没接上），一律当作还在
        let elsewhere: HashMap<i64, PathBuf> = {
            let mut st = self.0.prepare("SELECT c.id, s.folder, c.name FROM course c JOIN sem s ON s.id = c.sem WHERE s.id <> ?1 AND s.folder IS NOT NULL").map_err(err)?;
            let rows = st.query_map([sem], |r| Ok((r.get(0)?, r.get::<_, String>(1)?, r.get::<_, String>(2)?))).map_err(err)?;
            let rows: Vec<(i64, String, String)> = rows.collect::<rusqlite::Result<_>>().map_err(err)?;
            rows.into_iter().filter(|(_, f, _)| Path::new(f).is_dir()).map(|(id, f, name)| (id, Path::new(&f).join(name))).collect()
        };
        let gone = |r: &Row| {
            if r.sem == sem {
                !here.contains(&(r.course, r.rel.clone()))
            } else {
                elsewhere.get(&r.course).is_some_and(|dir| !dir.join(&r.rel).exists())
            }
        };

        let mut used = HashSet::new();
        let mut fresh: Vec<(i64, &mut Item, Option<String>)> = vec![];
        for c in courses.iter_mut() {
            for item in c.items.iter_mut().filter(|i| tracked(i)) {
                match by_path.get(&(c.id, item.rel.as_str())).map(|i| &rows[*i]) {
                    // 绝大多数文件没动过，不用再去问磁盘
                    Some(r) if (r.size, r.mtime) == (item.size, item.mtime) => {
                        used.insert(r.id);
                        (item.id, item.read) = (Some(r.id), r.read);
                    }
                    _ => {
                        let disk = disk_id(&item.path);
                        fresh.push((c.id, item, disk));
                    }
                }
            }
        }
        if fresh.is_empty() {
            return Ok(());
        }

        let tx = self.0.transaction().map_err(err)?;
        // 依次试：改名或移动过、原地换了内容、从别的盘搬回来的同一个文件
        for pass in 0..3 {
            for (course, item, disk) in fresh.iter_mut().filter(|(_, i, _)| i.id.is_none()) {
                let mut hits = rows.iter().filter(|r| {
                    !used.contains(&r.id)
                        && match pass {
                            0 => disk.is_some() && r.disk == *disk && gone(r),
                            1 => r.course == *course && r.rel == item.rel,
                            _ => {
                                let name = r.rel.rsplit('/').next();
                                (r.size, r.mtime) == (item.size, item.mtime) && name == Some(&item.name) && gone(r)
                            }
                        }
                });
                let Some(r) = hits.next() else { continue };
                // 最后一种只是像，有两个候选就不猜
                if pass == 2 && hits.next().is_some() {
                    continue;
                }
                used.insert(r.id);
                (item.id, item.read) = (Some(r.id), r.read);
            }
        }
        // 先让出旧路径，两个文件互换名字时才不会撞上唯一约束
        for (_, item, _) in fresh.iter().filter(|(_, i, _)| i.id.is_some()) {
            tx.execute("UPDATE file SET rel_path = '?' || id WHERE id = ?1", [item.id]).map_err(err)?;
        }
        for (course, item, disk) in fresh {
            // 这个位置原来的文件已经不在了，把它的旧记录挪开，但不删
            tx.execute("UPDATE file SET rel_path = '?' || id WHERE course = ?1 AND rel_path = ?2 AND id IS NOT ?3", params![course, item.rel, item.id])
                .map_err(err)?;
            tx.execute(
                "INSERT INTO file (id, course, rel_path, disk_id, size, mtime) VALUES (?1, ?2, ?3, ?4, ?5, ?6)
                 ON CONFLICT(id) DO UPDATE SET course = ?2, rel_path = ?3, disk_id = ?4, size = ?5, mtime = ?6",
                params![item.id, course, item.rel, disk, item.size, item.mtime],
            )
            .map_err(err)?;
            item.id.get_or_insert(tx.last_insert_rowid());
        }
        tx.commit().map_err(err)
    }

    /// 给每个 Tutorial 和 Lab 配上课件。自动配的每次现算，只有你的决定存在数据库里。
    fn link(&self, courses: &mut [Course]) -> Result<()> {
        let mut decisions: HashMap<i64, Vec<Decision>> = HashMap::new();
        let mut st = self.0.prepare("SELECT practice, chapter, yes FROM link").map_err(err)?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, Decision { chapter: r.get(1)?, yes: r.get(2)? }))).map_err(err)?;
        for row in rows {
            let (practice, d) = row.map_err(err)?;
            decisions.entry(practice).or_default().push(d);
        }
        for c in courses {
            let (offsets, declined) = self
                .0
                .query_row("SELECT tut_offset, lab_offset, tut_declined, lab_declined FROM course WHERE id = ?1", [c.id], |r| {
                    Ok((Offsets { tutorial: r.get(0)?, lab: r.get(1)? }, (r.get::<_, Option<i32>>(2)?, r.get::<_, Option<i32>>(3)?)))
                })
                .map_err(err)?;
            c.offsets = offsets;
            matching::link_all(&mut c.items, &decisions, offsets);
            c.offer = matching::offer(&c.items, offsets).filter(|(role, by)| {
                Some(*by) != if *role == Role::Lab { declined.1 } else { declined.0 }
            });
        }
        Ok(())
    }

    fn fill_notes(&self, courses: &mut [Course]) -> Result<()> {
        let mut of: HashMap<i64, (Vec<i64>, bool)> = HashMap::new();
        let mut st = self.0.prepare("SELECT file, chapter, typed FROM note ORDER BY chapter").map_err(err)?;
        let rows = st.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?, r.get::<_, bool>(2)?))).map_err(err)?;
        for row in rows {
            let (file, chapter, typed) = row.map_err(err)?;
            let n = of.entry(file).or_default();
            n.0.push(chapter);
            n.1 |= typed;
        }
        for i in courses.iter_mut().flat_map(|c| &mut c.items).filter(|i| i.role == Role::Note) {
            if let Some((chapters, typed)) = i.id.and_then(|id| of.remove(&id)) {
                (i.note_of, i.typed) = (chapters, typed);
                i.preview = if typed { notes::preview(&i.path) } else { None };
            }
        }
        Ok(())
    }

    /// 你手动选的配对。空列表表示不对应任何课件，直接进待办。
    pub fn set_link(&mut self, practice: i64, chapters: &[i64]) -> Result<()> {
        let tx = self.0.transaction().map_err(err)?;
        tx.execute("DELETE FROM link WHERE practice = ?1", [practice]).map_err(err)?;
        let rows: Vec<Option<i64>> = if chapters.is_empty() { vec![None] } else { chapters.iter().copied().map(Some).collect() };
        for chapter in rows {
            tx.execute("INSERT INTO link VALUES (?1, ?2, 1)", params![practice, chapter]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    /// 忘掉手动的决定，恢复自动配对。
    pub fn clear_link(&self, practice: i64) -> Result<()> {
        self.0.execute("DELETE FROM link WHERE practice = ?1", [practice]).map_err(err)?;
        Ok(())
    }

    /// 「这不是对应的课件」，以后不再建议。
    pub fn reject_link(&mut self, practice: i64, chapters: &[i64]) -> Result<()> {
        let tx = self.0.transaction().map_err(err)?;
        for chapter in chapters {
            tx.execute("INSERT OR REPLACE INTO link VALUES (?1, ?2, 0)", params![practice, chapter]).map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    /// 整门课的 Tutorial 或 Lab 都错开几章。
    pub fn set_offset(&self, course: i64, role: Role, by: i32) -> Result<()> {
        let column = if role == Role::Lab { "lab_offset" } else { "tut_offset" };
        self.0.execute(&format!("UPDATE course SET {column} = ?2 WHERE id = ?1"), params![course, by]).map_err(err)?;
        Ok(())
    }

    /// 不用整门课都这样，同样的错开不再问。
    pub fn decline_offset(&self, course: i64, role: Role, by: i32) -> Result<()> {
        let column = if role == Role::Lab { "lab_declined" } else { "tut_declined" };
        self.0.execute(&format!("UPDATE course SET {column} = ?2 WHERE id = ?1"), params![course, by]).map_err(err)?;
        Ok(())
    }

    pub fn mark_read(&self, file: i64, on: bool) -> Result<()> {
        self.0
            .execute("UPDATE file SET read_at = CASE WHEN ?2 THEN datetime('now') END WHERE id = ?1", params![file, on])
            .map_err(err)?;
        // 你自己动过这个勾，撤销提交时就不再管它
        self.0.execute("UPDATE file_op SET ticked = NULL WHERE ticked = ?1", [file]).map_err(err)?;
        Ok(())
    }

    /// 交了就算做完。本来就勾着的返回假。
    pub fn tick_for_work(&self, file: i64) -> Result<bool> {
        let n = self.0.execute("UPDATE file SET read_at = datetime('now') WHERE id = ?1 AND read_at IS NULL", [file]).map_err(err)?;
        Ok(n > 0)
    }

    pub fn untick_after_undo(&self, file: i64) -> Result<()> {
        self.0.execute("UPDATE file SET read_at = NULL WHERE id = ?1", [file]).map_err(err)?;
        Ok(())
    }

    pub fn set_folder_role(&self, course: i64, folder: &str, role: Role) -> Result<()> {
        self.0
            .execute(
                "INSERT INTO folder_role VALUES (?1, ?2, ?3) ON CONFLICT DO UPDATE SET role = ?3",
                params![course, folder, role.as_str()],
            )
            .map_err(err)?;
        Ok(())
    }
}

/// 填考试和作业时用来选的课程名，读不了就当没有。
pub fn course_names(root: &Path) -> Vec<String> {
    let mut names: Vec<String> = entries(root).unwrap_or_default().into_iter().filter(|f| f.dir).map(|f| f.name).collect();
    names.sort_by(|a, b| natural(a, b));
    names
}

/// 某一类文件该放进课程的哪里：已有的文件夹优先，没有就用标准名字新建。
pub fn folder_for(course: &Course, role: Role) -> PathBuf {
    // 整个文件夹都是这一类的才算，Week 3 不算
    let own = course.folders.iter().find(|(name, r)| *r == role && folder_span(name).is_none());
    if let Some((name, _)) = own {
        return course.path.join(name);
    }
    // 名叫 Notes 的文件夹被你归到了别的类，就不往里面放
    if role == Role::Note && course.folders.iter().any(|(name, _)| name.eq_ignore_ascii_case(role.folder())) {
        return course.path.join("My notes");
    }
    // 课件一直直接放在课程下面的，就继续放在那里
    let loose = role == Role::Chapter && course.items.iter().any(|i| i.role == role && i.folder.is_empty());
    if loose {
        course.path.clone()
    } else {
        course.path.join(role.folder())
    }
}

/// 建课程文件夹和里面的子文件夹。已经有的一概不动，同义的（如 Tut）直接沿用。
pub fn create_course(root: &Path, name: &str, tutorial: bool, lab: bool) -> Result<PathBuf> {
    let name = name.trim();
    check_folder_name(name)?;
    let dir = root.join(name);
    if dir.exists() && !dir.is_dir() {
        return Err("已经有一个同名的文件".into());
    }
    let make = |p: &Path| fs::create_dir_all(p).map_err(|e| format!("建不了文件夹：{e}"));
    make(&dir)?;
    let (folders, items) = read_course(&dir, &HashMap::new()).map_err(err)?;
    let course = Course { id: 0, name: name.into(), path: dir.clone(), folders, items, offsets: Offsets::default(), offer: None };
    let wanted = [(Role::Chapter, true), (Role::Tutorial, tutorial), (Role::Lab, lab), (Role::Assignment, true), (Role::Extra, true)];
    for (role, _) in wanted.into_iter().filter(|(_, on)| *on) {
        make(&folder_for(&course, role))?;
    }
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Root(PathBuf, Db);
    impl Root {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("gd-study-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(&root).unwrap();
            Root(root, Db::memory().unwrap())
        }
        fn file(&self, p: &str, text: &str) {
            let p = self.0.join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
        }
        fn mv(&self, a: &str, b: &str) {
            fs::rename(self.0.join(a), self.0.join(b)).unwrap();
        }
        fn scan(&mut self) -> Vec<Course> {
            self.1.study(&self.0).unwrap()
        }
        fn read(&mut self, name: &str) {
            let id = self.item(name).id.unwrap();
            self.1.mark_read(id, true).unwrap();
        }
        fn item(&mut self, name: &str) -> Item {
            self.scan().into_iter().flat_map(|c| c.items).find(|i| i.name == name).unwrap_or_else(|| panic!("{name}"))
        }
        fn read_names(&mut self) -> Vec<String> {
            self.scan().into_iter().flat_map(|c| c.items).filter(|i| i.read).map(|i| i.name).collect()
        }
    }
    impl Drop for Root {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn names(c: &Course, role: Role) -> Vec<&str> {
        c.items.iter().filter(|i| i.role == role).map(|i| i.name.as_str()).collect()
    }

    #[test]
    fn sorts_a_real_looking_course_into_place() {
        let mut r = Root::new("layout");
        for f in ["lecture10.pdf", "lecture2.pdf", "lecture1.pdf", "Tut 1.pdf", "Syllabus.pdf", "~$lecture1.docx", "x.pdf.crdownload"] {
            r.file(&format!("数据结构/{f}"), f);
        }
        r.file("数据结构/Labs/week2.docx", "");
        r.file("数据结构/Assignments/A2/main.c", "");
        r.file("数据结构/Assignments/A1.pdf", "");
        r.file("数据结构/Past papers/2024.pdf", "");
        r.file("数据结构/Week 3/slides.pptx", "");
        r.file("数据结构/Week 3/tutorial.pdf", "");
        r.file("readme.txt", "不是课程");
        let all = r.scan();
        assert_eq!(all.len(), 1);
        let c = &all[0];
        assert_eq!(names(c, Role::Chapter), ["lecture1.pdf", "lecture2.pdf", "slides.pptx", "lecture10.pdf"]);
        assert_eq!(names(c, Role::Tutorial), ["Tut 1.pdf", "tutorial.pdf"]);
        assert_eq!(names(c, Role::Lab), ["week2.docx"]);
        assert_eq!(names(c, Role::Assignment), ["A1.pdf", "A2"]);
        assert_eq!(names(c, Role::Extra), ["2024.pdf", "Syllabus.pdf"]);
        assert!(c.items.iter().all(|i| i.id.is_some() == matches!(i.role, Role::Chapter | Role::Tutorial | Role::Lab)));
        // 手动改分类
        r.1.set_folder_role(c.id, "Past papers", Role::Tutorial).unwrap();
        assert!(names(&r.scan()[0], Role::Tutorial).contains(&"2024.pdf"));
    }

    #[test]
    fn read_marks_survive_rename_move_replace_and_course_rename() {
        let mut r = Root::new("rename");
        r.file("A/lecture1.pdf", "one");
        r.file("A/lecture2.pdf", "two");
        r.file("B/lecture1.pdf", "other course");
        r.read("lecture2.pdf");
        assert_eq!(r.read_names(), ["lecture2.pdf"]);
        r.mv("A/lecture2.pdf", "A/第二章.pdf");
        assert_eq!(r.read_names(), ["第二章.pdf"]);
        // 移到子文件夹，再移到另一门课
        fs::create_dir(r.0.join("A/Lectures")).unwrap();
        r.mv("A/第二章.pdf", "A/Lectures/ch2.pdf");
        assert_eq!(r.read_names(), ["ch2.pdf"]);
        // 用新版覆盖
        fs::remove_file(r.0.join("A/Lectures/ch2.pdf")).unwrap();
        r.file("A/Lectures/ch2.pdf", "two, version 2");
        assert_eq!(r.read_names(), ["ch2.pdf"]);
        // 删掉，过一会儿又放回来
        fs::remove_file(r.0.join("A/Lectures/ch2.pdf")).unwrap();
        assert!(r.read_names().is_empty());
        r.file("A/Lectures/ch2.pdf", "downloaded again");
        assert_eq!(r.read_names(), ["ch2.pdf"]);
        // 课程文件夹改名，考试里填的课程名也跟着改
        r.1.save_exam(&crate::db::Exam { id: None, course: "A".into(), kind: "quiz".into(), date: "2027-01-01".into(), time: None, location: String::new(), note: String::new(), reminded_on: None }, 1).unwrap();
        r.mv("A", "Algorithms");
        assert_eq!(r.read_names(), ["ch2.pdf"]);
        assert_eq!(r.1.exams(1).unwrap()[0].course, "Algorithms");
        assert_eq!(r.scan().len(), 2);
    }

    #[test]
    fn same_names_in_different_courses_never_mix() {
        let mut r = Root::new("same");
        for c in ["A", "B", "C"] {
            r.file(&format!("{c}/week1.pdf"), "same bytes");
        }
        let all = r.scan();
        r.1.mark_read(all[1].items[0].id.unwrap(), true).unwrap();
        let read: Vec<bool> = r.scan().iter().map(|c| c.items[0].read).collect();
        assert_eq!(read, [false, true, false]);
        // B 的读过，把它删掉后，A、C 不会冒领
        fs::remove_file(r.0.join("B/week1.pdf")).unwrap();
        assert!(r.read_names().is_empty());
    }

    #[test]
    fn swapping_two_names_swaps_the_marks_too() {
        let mut r = Root::new("swap");
        r.file("A/lecture1.pdf", "one");
        r.file("A/lecture2.pdf", "second");
        r.read("lecture1.pdf");
        r.mv("A/lecture1.pdf", "A/t");
        r.mv("A/lecture2.pdf", "A/lecture1.pdf");
        r.mv("A/t", "A/lecture2.pdf");
        // 两个名字都还在，只能按路径认；换名后读过的是哪一个以名字为准，不报错、不多出记录
        assert_eq!(r.read_names().len(), 1);
        assert_eq!(r.scan()[0].items.len(), 2);
        // 1 被删掉，2 改名成 1：已读跟着文件内容走
        let mut r = Root::new("take");
        r.file("A/lecture1.pdf", "one");
        r.file("A/lecture2.pdf", "second");
        r.read("lecture1.pdf");
        fs::remove_file(r.0.join("A/lecture1.pdf")).unwrap();
        r.mv("A/lecture2.pdf", "A/lecture1.pdf");
        assert!(r.read_names().is_empty());
    }

    #[test]
    fn creates_a_course_and_only_fills_gaps() {
        let mut r = Root::new("create");
        create_course(&r.0, " 线性代数 ", true, false).unwrap();
        let c = r.scan().remove(0);
        assert_eq!(c.name, "线性代数");
        let got: Vec<_> = c.folders.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(got, ["Assignments", "Lectures", "Reference", "Tutorials"]);
        // 已有的课：沿用 Tut，课件直接放在外面的不硬塞 Lectures
        r.file("OS/Tut/t1.pdf", "");
        r.file("OS/lecture1.pdf", "keep me");
        create_course(&r.0, "OS", true, true).unwrap();
        let c = r.scan().into_iter().find(|c| c.name == "OS").unwrap();
        let got: Vec<_> = c.folders.iter().map(|f| f.0.as_str()).collect();
        assert_eq!(got, ["Assignments", "Labs", "Reference", "Tut"]);
        assert_eq!(fs::read_to_string(r.0.join("OS/lecture1.pdf")).unwrap(), "keep me");
        assert_eq!(folder_for(&c, Role::Chapter), c.path);
        assert_eq!(folder_for(&c, Role::Tutorial), c.path.join("Tut"));
        assert!(create_course(&r.0, "a:b", true, true).is_err());
        r.file("file", "");
        assert!(create_course(&r.0, "file", true, true).is_err());
    }

    /// 用户每门课里真实的文件夹名，前面带不带短横都一样
    #[test]
    fn uses_the_folders_that_are_already_there() {
        for dash in ["", "-"] {
            let mut r = Root::new(&format!("own{}", dash.len()));
            for (dir, file) in [("lecture", "lecture1.pptx"), ("lab", "1.pdf"), ("tutorial", "week1.pdf"), ("ass", "brief.pdf"), ("others", "x.pdf")] {
                r.file(&format!("CS/{dash}{dir}/{file}"), file);
            }
            let dirs = |r: &Root| {
                let mut all: Vec<String> = fs::read_dir(r.0.join("CS")).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
                all.sort();
                all
            };
            let mine: Vec<String> = ["ass", "lab", "lecture", "others", "tutorial"].iter().map(|d| format!("{dash}{d}")).collect();
            let c = r.scan().remove(0);
            let roles = [Role::Chapter, Role::Lab, Role::Tutorial, Role::Assignment, Role::Extra];
            let names: Vec<_> = roles.iter().map(|x| names(&c, *x)).collect();
            assert_eq!(names, [["lecture1.pptx"], ["1.pdf"], ["week1.pdf"], ["brief.pdf"], ["x.pdf"]]);
            // 只是打开课程，不会建任何东西；拖文件进来就放进原有的文件夹
            assert_eq!(dirs(&r), mine);
            for (role, dir) in roles.iter().zip(["lecture", "lab", "tutorial", "ass", "others"]) {
                assert_eq!(folder_for(&c, *role), r.0.join(format!("CS/{dash}{dir}")));
            }
            // 新建同名课程：四类都已经有了，一个也不多建
            create_course(&r.0, "CS", true, true).unwrap();
            assert_eq!(dirs(&r), mine);
            // 作业在原有的 ass 里有自己的子文件夹
            r.1.save_assignment(&crate::db::Assignment {
                id: None, course: "CS".into(), name: "Assignment 1".into(), due_date: None, due_time: None, kind: "individual".into(), note: String::new(), submitted: false,
            }, 1).unwrap();
            let id = r.1.assignments(1).unwrap()[0].id.unwrap();
            let root = r.0.clone();
            assert_eq!(r.1.homework_area(&root, id, crate::homework::Area::Work).unwrap(), root.join(format!("CS/{dash}ass/Assignment 1/My work")));
            assert_eq!(dirs(&r), mine);
            assert!(root.join(format!("CS/{dash}ass/brief.pdf")).exists());
        }
        // 缺哪类只补哪类
        let mut r = Root::new("missing");
        r.file("CS/lecture/lecture1.pptx", "x");
        create_course(&r.0, "CS", true, false).unwrap();
        let folders: Vec<String> = r.scan().remove(0).folders.into_iter().map(|(n, _)| n).collect();
        assert_eq!(folders, ["Assignments", "lecture", "Reference", "Tutorials"]);
    }

    #[test]
    fn two_confirmations_settle_the_rest() {
        let mut r = Root::new("trust");
        for n in 1..=4 {
            r.file(&format!("A/Lectures/lecture{n}.pdf"), &format!("l{n}"));
            r.file(&format!("A/Tutorials/week{n}.pdf"), &format!("t{n}"));
        }
        let how = |r: &mut Root, n: i32| r.item(&format!("week{n}.pdf")).link.unwrap().how;
        assert_eq!(how(&mut r, 1), matching::How::Guess);
        for n in 1..=2 {
            assert_eq!(how(&mut r, 4), matching::How::Guess);
            let t = r.item(&format!("week{n}.pdf"));
            r.1.set_link(t.id.unwrap(), &t.link.unwrap().chapters).unwrap();
        }
        assert_eq!(how(&mut r, 4), matching::How::Auto);
        // 否认过一次，就继续问
        let t = r.item("week3.pdf");
        r.1.reject_link(t.id.unwrap(), &t.link.unwrap().chapters).unwrap();
        assert_eq!(how(&mut r, 3), matching::How::None);
        assert_eq!(how(&mut r, 4), matching::How::Guess);
    }

    #[test]
    fn links_follow_files_and_decisions_stick() {
        let mut r = Root::new("links");
        for f in ["Lectures/lecture1.pdf", "Lectures/lecture2.pdf", "Lectures/lecture3.pdf", "Tutorials/Tut1.pdf", "Tutorials/Tut2.pdf", "Tutorials/extra.pdf"] {
            r.file(&format!("A/{f}"), f);
        }
        r.file("B/lecture1.pdf", "B 的课件不会配给 A");
        let ids = |r: &mut Root, name: &str| r.item(name).link.unwrap();
        let l = |r: &mut Root, name: &str| r.scan()[0].items.iter().find(|i| i.name == name).unwrap().id.unwrap();
        let (l1, l2, l3) = (l(&mut r, "lecture1.pdf"), l(&mut r, "lecture2.pdf"), l(&mut r, "lecture3.pdf"));
        assert_eq!(ids(&mut r, "Tut1.pdf"), Link { how: matching::How::Auto, chapters: vec![l1] });
        assert_eq!(ids(&mut r, "extra.pdf").how, matching::How::None);
        // 手动改成第 2 章，改名、重扫后仍然是第 2 章
        let t1 = r.item("Tut1.pdf").id.unwrap();
        r.1.set_link(t1, &[l2]).unwrap();
        r.mv("A/Tutorials/Tut1.pdf", "A/Tutorials/Tutorial 1 (final).pdf");
        r.mv("A/Lectures/lecture2.pdf", "A/Lectures/graphs.pdf");
        assert_eq!(ids(&mut r, "Tutorial 1 (final).pdf"), Link { how: matching::How::Manual, chapters: vec![l2] });
        r.mv("A/Lectures/graphs.pdf", "A/Lectures/lecture2.pdf");
        // 第二个也差 1，就问要不要整门课都这样
        assert_eq!(r.scan()[0].offer, None);
        let t2 = r.item("Tut2.pdf").id.unwrap();
        r.1.set_link(t2, &[l3]).unwrap();
        assert_eq!(r.scan()[0].offer, Some((Role::Tutorial, 1)));
        r.1.decline_offset(1, Role::Tutorial, 1).unwrap();
        assert_eq!(r.scan()[0].offer, None);
        // 答应之后，没手动配的也跟着错开
        r.1.set_offset(1, Role::Tutorial, 1).unwrap();
        r.1.clear_link(t2).unwrap();
        assert_eq!(ids(&mut r, "Tut2.pdf"), Link { how: matching::How::Auto, chapters: vec![l3] });
        // 直接进待办
        let e = r.item("extra.pdf").id.unwrap();
        r.1.set_link(e, &[]).unwrap();
        assert_eq!(ids(&mut r, "extra.pdf"), Link { how: matching::How::Manual, chapters: vec![] });
    }

    #[test]
    fn a_missing_root_is_an_error_and_forgets_nothing() {
        let mut r = Root::new("root");
        r.file("A/lecture1.pdf", "one");
        r.read("lecture1.pdf");
        assert!(r.1.study(&r.0.join("nope")).is_err());
        assert_eq!(r.read_names(), ["lecture1.pdf"]);
    }
}

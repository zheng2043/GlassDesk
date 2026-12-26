//! 本地 SQLite。每次加功能时在 MIGRATIONS 末尾追加一段，旧数据原样保留。
use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashSet}, fs, path::Path};

pub type Result<T> = std::result::Result<T, String>;

pub(crate) fn err<E: std::fmt::Display>(e: E) -> String {
    e.to_string()
}

const MIGRATIONS: &[&str] = &["
CREATE TABLE setting (key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE term (
  id TEXT PRIMARY KEY, name TEXT NOT NULL,
  start_date TEXT NOT NULL, end_date TEXT NOT NULL,
  week_starts_on INTEGER NOT NULL DEFAULT 1
);
CREATE TABLE term_break (
  id TEXT PRIMARY KEY,
  term_id TEXT NOT NULL REFERENCES term(id) ON DELETE CASCADE,
  label TEXT NOT NULL,
  start_date TEXT NOT NULL, end_date TEXT NOT NULL,
  counts_as_week INTEGER NOT NULL DEFAULT 0
);
", "
CREATE TABLE exam (
  id INTEGER PRIMARY KEY,
  course TEXT NOT NULL,
  kind TEXT NOT NULL CHECK (kind IN ('quiz','test','midterm','final')),
  date TEXT NOT NULL, time TEXT,
  location TEXT NOT NULL DEFAULT '', note TEXT NOT NULL DEFAULT ''
);
CREATE TABLE file_op (
  id INTEGER PRIMARY KEY, batch INTEGER NOT NULL,
  op TEXT NOT NULL CHECK (op IN ('move','copy')),
  src TEXT NOT NULL, dst TEXT NOT NULL,
  dst_size INTEGER NOT NULL, dst_mtime INTEGER NOT NULL,
  created_at TEXT NOT NULL DEFAULT (datetime('now')), undone INTEGER NOT NULL DEFAULT 0
);
", "
CREATE TABLE assignment (
  id INTEGER PRIMARY KEY,
  course TEXT NOT NULL,
  due_date TEXT, due_time TEXT,
  kind TEXT NOT NULL CHECK (kind IN ('individual','group')),
  note TEXT NOT NULL DEFAULT '',
  submitted_at TEXT,
  CHECK (due_date IS NOT NULL OR due_time IS NULL)
);
ALTER TABLE exam ADD COLUMN reminded_on TEXT;
", "
CREATE TABLE course (id INTEGER PRIMARY KEY, name TEXT NOT NULL UNIQUE, disk_id TEXT);
CREATE TABLE file (
  id INTEGER PRIMARY KEY,
  course INTEGER NOT NULL REFERENCES course(id),
  rel_path TEXT NOT NULL,
  disk_id TEXT, size INTEGER NOT NULL, mtime INTEGER NOT NULL,
  read_at TEXT,
  UNIQUE (course, rel_path)
);
CREATE TABLE folder_role (
  course INTEGER NOT NULL REFERENCES course(id),
  folder TEXT NOT NULL, role TEXT NOT NULL,
  PRIMARY KEY (course, folder)
);
", "
CREATE TABLE link (
  practice INTEGER NOT NULL REFERENCES file(id),
  chapter INTEGER REFERENCES file(id),
  yes INTEGER NOT NULL,
  UNIQUE (practice, chapter)
);
ALTER TABLE course ADD COLUMN tut_offset INTEGER NOT NULL DEFAULT 0;
ALTER TABLE course ADD COLUMN lab_offset INTEGER NOT NULL DEFAULT 0;
ALTER TABLE course ADD COLUMN tut_declined INTEGER;
ALTER TABLE course ADD COLUMN lab_declined INTEGER;
ALTER TABLE assignment ADD COLUMN name TEXT NOT NULL DEFAULT '';
ALTER TABLE assignment ADD COLUMN folder_course INTEGER REFERENCES course(id);
ALTER TABLE assignment ADD COLUMN folder TEXT;
ALTER TABLE assignment ADD COLUMN disk_id TEXT;
", "
CREATE TABLE notified (key TEXT PRIMARY KEY, at TEXT NOT NULL DEFAULT (datetime('now')));
CREATE TABLE game (id INTEGER PRIMARY KEY, file TEXT NOT NULL UNIQUE, disk_id TEXT, exe TEXT);
CREATE TABLE play (
  game INTEGER NOT NULL REFERENCES game(id),
  session TEXT NOT NULL, day TEXT NOT NULL, seconds INTEGER NOT NULL,
  PRIMARY KEY (game, session, day)
);
", "
ALTER TABLE game ADD COLUMN icon TEXT;
CREATE TABLE play_day (day TEXT PRIMARY KEY, seconds INTEGER NOT NULL);
INSERT INTO play_day SELECT day, min(sum(seconds), 86400) FROM play WHERE day <> '' GROUP BY day;
", "
CREATE TABLE note (
  file INTEGER NOT NULL REFERENCES file(id),
  chapter INTEGER NOT NULL REFERENCES file(id),
  typed INTEGER NOT NULL,
  PRIMARY KEY (file, chapter)
);
", "
CREATE TABLE app_group (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL);
INSERT INTO app_group (name) VALUES ('社交'), ('音乐'), ('影视');
CREATE TABLE app (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  app_group INTEGER REFERENCES app_group(id),
  name TEXT NOT NULL, listed TEXT, link TEXT
);
", "
ALTER TABLE app ADD COLUMN target TEXT;
"];

const SETTING_KEYS: &[&str] = &[
    "study_root", "games_root", "workspace_root", "clarity", "edge", "pill_pos", "pill_monitor", "bubble", "glass", "theme", "onboarded",
    "notify_exam", "notify_assignment", "notify_ready", "ai", "ai_edge", "folded",
    "shortcut.toggle", "shortcut.study", "shortcut.games", "shortcut.claude",
];

const TERM_ID: &str = "current";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Term {
    pub start_date: String,
    pub end_date: String,
    #[serde(default)]
    pub breaks: Vec<Break>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Break {
    pub label: String,
    pub start_date: String,
    pub end_date: String,
    #[serde(default)]
    pub counts_as_week: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Exam {
    /// 新增时为空
    pub id: Option<i64>,
    pub course: String,
    pub kind: String,
    pub date: String,
    /// 时间还没公布时为空
    pub time: Option<String>,
    #[serde(default)]
    pub location: String,
    #[serde(default)]
    pub note: String,
    /// 上次用气泡提醒是哪一天，只给后台用
    #[serde(skip)]
    pub reminded_on: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Assignment {
    /// 新增时为空
    pub id: Option<i64>,
    pub course: String,
    /// 如 Assignment 1；早先录入的没有名字
    #[serde(default)]
    pub name: String,
    /// 还不知道截止日期时为空
    pub due_date: Option<String>,
    /// 为空时算当天 23:59
    pub due_time: Option<String>,
    pub kind: String,
    #[serde(default)]
    pub note: String,
    #[serde(default)]
    pub submitted: bool,
}

impl Assignment {
    fn check(&self) -> Result<()> {
        if self.course.trim().is_empty() {
            return Err("请填写课程".into());
        }
        if !["individual", "group"].contains(&self.kind.as_str()) {
            return Err("未知的作业类型".into());
        }
        match (&self.due_date, &self.due_time) {
            (None, Some(_)) => Err("填了时间，还要选日期".into()),
            (date, time) => {
                date.as_deref().map(day).transpose()?;
                clock(time.as_deref())
            }
        }
    }
}

impl Exam {
    fn check(&self) -> Result<()> {
        if self.course.trim().is_empty() {
            return Err("请填写课程".into());
        }
        if !["quiz", "test", "midterm", "final"].contains(&self.kind.as_str()) {
            return Err("未知的考试类型".into());
        }
        day(&self.date)?;
        clock(self.time.as_deref())
    }
}

/// 一次拖入里的一个文件或文件夹。
#[derive(Debug, Clone, PartialEq)]
pub struct FileOp {
    pub id: i64,
    pub moved: bool,
    pub src: String,
    pub dst: String,
    pub dst_size: i64,
    pub dst_mtime: i64,
}

pub struct Db(pub(crate) Connection);

fn clock(s: Option<&str>) -> Result<()> {
    match s {
        Some(t) if chrono::NaiveTime::parse_from_str(t, "%H:%M").is_err() => Err("时间格式不对".into()),
        _ => Ok(()),
    }
}

fn day(s: &str) -> Result<chrono::NaiveDate> {
    chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| format!("日期格式不对：{s}"))
}

impl Term {
    pub fn check(&self) -> Result<()> {
        let (start, end) = (day(&self.start_date)?, day(&self.end_date)?);
        if end <= start {
            return Err("学期结束日期要晚于开始日期".into());
        }
        for b in &self.breaks {
            let (s, e) = (day(&b.start_date)?, day(&b.end_date)?);
            if b.label.trim().is_empty() {
                return Err("假期需要一个名称".into());
            }
            if e < s {
                return Err(format!("「{}」的结束日期早于开始日期", b.label));
            }
            if s < start || e > end {
                return Err(format!("「{}」不在学期范围内", b.label));
            }
        }
        Ok(())
    }
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        Self::init(Connection::open(path).map_err(err)?)
    }

    pub fn memory() -> Result<Db> {
        Self::init(Connection::open_in_memory().map_err(err)?)
    }

    pub(crate) fn init(mut c: Connection) -> Result<Db> {
        c.pragma_update(None, "foreign_keys", true).map_err(err)?;
        c.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(())).map_err(err)?;
        let done: usize = c.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(err)?;
        if done > MIGRATIONS.len() {
            return Err("数据文件来自更新版本的 GlassDesk，请先更新程序".into());
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(done) {
            let tx = c.transaction().map_err(err)?;
            tx.execute_batch(sql).map_err(err)?;
            tx.pragma_update(None, "user_version", i + 1).map_err(err)?;
            tx.commit().map_err(err)?;
        }
        Ok(Db(c))
    }

    pub fn settings(&self) -> Result<BTreeMap<String, String>> {
        let mut st = self.0.prepare("SELECT key, value FROM setting").map_err(err)?;
        let rows = st.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn get(&self, key: &str) -> Option<String> {
        self.0
            .query_row("SELECT value FROM setting WHERE key = ?1", [key], |r| r.get(0))
            .optional()
            .ok()
            .flatten()
    }

    pub fn set(&self, key: &str, value: &str) -> Result<()> {
        if !SETTING_KEYS.contains(&key) {
            return Err(format!("未知的设置项：{key}"));
        }
        self.0
            .execute(
                "INSERT INTO setting VALUES (?1, ?2) ON CONFLICT(key) DO UPDATE SET value = ?2",
                [key, value],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn term(&self) -> Result<Option<Term>> {
        let head = self
            .0
            .query_row("SELECT start_date, end_date FROM term WHERE id = ?1", [TERM_ID], |r| {
                Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
            })
            .optional()
            .map_err(err)?;
        let Some((start_date, end_date)) = head else { return Ok(None) };
        let mut st = self
            .0
            .prepare("SELECT label, start_date, end_date, counts_as_week FROM term_break WHERE term_id = ?1 ORDER BY start_date")
            .map_err(err)?;
        let breaks = st
            .query_map([TERM_ID], |r| {
                Ok(Break { label: r.get(0)?, start_date: r.get(1)?, end_date: r.get(2)?, counts_as_week: r.get(3)? })
            })
            .map_err(err)?
            .collect::<rusqlite::Result<_>>()
            .map_err(err)?;
        Ok(Some(Term { start_date, end_date, breaks }))
    }

    /// 传 None 清空学期。写入在一个事务里，失败时旧数据不变。
    pub fn save_term(&mut self, term: Option<&Term>) -> Result<()> {
        if let Some(t) = term {
            t.check()?;
        }
        let tx = self.0.transaction().map_err(err)?;
        tx.execute("DELETE FROM term WHERE id = ?1", [TERM_ID]).map_err(err)?;
        if let Some(t) = term {
            tx.execute(
                "INSERT INTO term (id, name, start_date, end_date) VALUES (?1, '本学期', ?2, ?3)",
                params![TERM_ID, t.start_date, t.end_date],
            )
            .map_err(err)?;
            for (i, b) in t.breaks.iter().enumerate() {
                tx.execute(
                    "INSERT INTO term_break VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                    params![format!("{TERM_ID}-{i}"), TERM_ID, b.label.trim(), b.start_date, b.end_date, b.counts_as_week],
                )
                .map_err(err)?;
            }
        }
        tx.commit().map_err(err)
    }

    pub fn exams(&self) -> Result<Vec<Exam>> {
        let mut st = self
            .0
            .prepare("SELECT id, course, kind, date, time, location, note, reminded_on FROM exam ORDER BY date, time IS NULL, time")
            .map_err(err)?;
        let rows = st
            .query_map([], |r| {
                Ok(Exam {
                    id: r.get(0)?,
                    course: r.get(1)?,
                    kind: r.get(2)?,
                    date: r.get(3)?,
                    time: r.get(4)?,
                    location: r.get(5)?,
                    note: r.get(6)?,
                    reminded_on: r.get(7)?,
                })
            })
            .map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn save_exam(&self, e: &Exam) -> Result<()> {
        e.check()?;
        self.0
            .execute(
                "INSERT INTO exam (id, course, kind, date, time, location, note) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7) ON CONFLICT(id) DO UPDATE SET
                 course = ?2, kind = ?3, date = ?4, time = ?5, location = ?6, note = ?7",
                params![e.id, e.course.trim(), e.kind, e.date, e.time, e.location.trim(), e.note.trim()],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn delete_exam(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM exam WHERE id = ?1", [id]).map_err(err)?;
        Ok(())
    }

    pub fn mark_reminded(&self, exam: i64, today: &str) -> Result<()> {
        self.0.execute("UPDATE exam SET reminded_on = ?2 WHERE id = ?1", params![exam, today]).map_err(err)?;
        Ok(())
    }

    /// 已经弹过、或不用再弹的 Windows 通知
    pub fn notified(&self) -> Result<HashSet<String>> {
        let mut st = self.0.prepare("SELECT key FROM notified").map_err(err)?;
        let rows = st.query_map([], |r| r.get(0)).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn mark_notified<'a>(&mut self, keys: impl Iterator<Item = &'a str>) -> Result<()> {
        let tx = self.0.transaction().map_err(err)?;
        for key in keys {
            tx.execute("INSERT OR IGNORE INTO notified (key) VALUES (?1)", [key]).map_err(err)?;
        }
        tx.execute("DELETE FROM notified WHERE at < datetime('now', '-400 days')", []).map_err(err)?;
        tx.commit().map_err(err)
    }

    /// 先截止的在前，没填日期的在最后。
    pub fn assignments(&self) -> Result<Vec<Assignment>> {
        let mut st = self
            .0
            .prepare(
                "SELECT id, course, due_date, due_time, kind, note, submitted_at IS NOT NULL, name FROM assignment
                 ORDER BY due_date IS NULL, due_date, coalesce(due_time, '23:59'), id",
            )
            .map_err(err)?;
        let rows = st
            .query_map([], |r| {
                Ok(Assignment {
                    id: r.get(0)?,
                    course: r.get(1)?,
                    due_date: r.get(2)?,
                    due_time: r.get(3)?,
                    kind: r.get(4)?,
                    note: r.get(5)?,
                    submitted: r.get(6)?,
                    name: r.get(7)?,
                })
            })
            .map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    /// 是否已提交不在这里改，见 `submit_assignment`。
    pub fn save_assignment(&self, a: &Assignment) -> Result<()> {
        a.check()?;
        self.0
            .execute(
                "INSERT INTO assignment (id, course, due_date, due_time, kind, note, name) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
                 ON CONFLICT(id) DO UPDATE SET course = ?2, due_date = ?3, due_time = ?4, kind = ?5, note = ?6, name = ?7",
                params![a.id, a.course.trim(), a.due_date, a.due_time, a.kind, a.note.trim(), a.name.trim()],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn submit_assignment(&self, id: i64, on: bool) -> Result<()> {
        self.0
            .execute(
                "UPDATE assignment SET submitted_at = CASE WHEN ?2 THEN datetime('now') END WHERE id = ?1",
                params![id, on],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn delete_assignment(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM assignment WHERE id = ?1", [id]).map_err(err)?;
        Ok(())
    }

    /// 记下一次拖入，保留最近 50 次供撤销。
    pub fn log_ops(&mut self, ops: &[FileOp]) -> Result<()> {
        let tx = self.0.transaction().map_err(err)?;
        let batch: i64 =
            tx.query_row("SELECT coalesce(max(batch), 0) + 1 FROM file_op", [], |r| r.get(0)).map_err(err)?;
        for o in ops {
            tx.execute(
                "INSERT INTO file_op (batch, op, src, dst, dst_size, dst_mtime) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![batch, if o.moved { "move" } else { "copy" }, o.src, o.dst, o.dst_size, o.dst_mtime],
            )
            .map_err(err)?;
        }
        tx.execute("DELETE FROM file_op WHERE batch <= ?1 - 50", [batch]).map_err(err)?;
        tx.commit().map_err(err)
    }

    /// 最近一次还没撤销的拖入，后放的在前。
    pub fn last_ops(&self) -> Result<Vec<FileOp>> {
        let mut st = self
            .0
            .prepare(
                "SELECT id, op = 'move', src, dst, dst_size, dst_mtime FROM file_op WHERE undone = 0
                 AND batch = (SELECT max(batch) FROM file_op WHERE undone = 0) ORDER BY id DESC",
            )
            .map_err(err)?;
        let rows = st
            .query_map([], |r| {
                Ok(FileOp { id: r.get(0)?, moved: r.get(1)?, src: r.get(2)?, dst: r.get(3)?, dst_size: r.get(4)?, dst_mtime: r.get(5)? })
            })
            .map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn mark_undone(&self, id: i64) -> Result<()> {
        self.0.execute("UPDATE file_op SET undone = 1 WHERE id = ?1", [id]).map_err(err)?;
        Ok(())
    }

    /// 每天第一次启动时备份一份，保留最近 7 份。
    pub fn backup_daily(&self, dir: &Path, today: &str) -> Result<()> {
        fs::create_dir_all(dir).map_err(err)?;
        let file = dir.join(format!("glassdesk-{today}.db"));
        if !file.exists() {
            self.0.execute("VACUUM INTO ?1", [file.to_string_lossy()]).map_err(err)?;
        }
        let mut old: Vec<_> = fs::read_dir(dir)
            .map_err(err)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| {
                p.file_name()
                    .and_then(|n| n.to_str())
                    .is_some_and(|n| n.starts_with("glassdesk-") && n.ends_with(".db"))
            })
            .collect();
        old.sort();
        let extra = old.len().saturating_sub(7);
        for p in &old[..extra] {
            fs::remove_file(p).map_err(err)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn term() -> Term {
        Term {
            start_date: "2027-01-11".into(),
            end_date: "2027-05-08".into(),
            breaks: vec![Break {
                label: "Recess Week".into(),
                start_date: "2027-02-22".into(),
                end_date: "2027-02-28".into(),
                counts_as_week: false,
            }],
        }
    }

    #[test]
    fn settings_round_trip_and_reject_unknown_keys() {
        let db = Db::memory().unwrap();
        assert_eq!(db.get("edge"), None);
        db.set("edge", "left").unwrap();
        db.set("edge", "right").unwrap();
        db.set("study_root", r"D:\课程\Year 1").unwrap();
        assert_eq!(db.get("edge").as_deref(), Some("right"));
        assert_eq!(db.settings().unwrap().len(), 2);
        assert!(db.set("nope", "1").is_err());
    }

    #[test]
    fn term_round_trip_replace_and_clear() {
        let mut db = Db::memory().unwrap();
        assert_eq!(db.term().unwrap(), None);
        db.save_term(Some(&term())).unwrap();
        db.save_term(Some(&term())).unwrap();
        assert_eq!(db.term().unwrap(), Some(term()));
        db.save_term(None).unwrap();
        assert_eq!(db.term().unwrap(), None);
    }

    #[test]
    fn bad_term_is_refused_and_old_one_kept() {
        let mut db = Db::memory().unwrap();
        db.save_term(Some(&term())).unwrap();
        let mut t = term();
        t.end_date = t.start_date.clone();
        assert!(db.save_term(Some(&t)).is_err());
        let mut t = term();
        t.breaks[0].end_date = "2027-06-30".into();
        assert!(db.save_term(Some(&t)).is_err());
        let mut t = term();
        t.start_date = "2027-13-40".into();
        assert!(db.save_term(Some(&t)).is_err());
        assert_eq!(db.term().unwrap(), Some(term()));
    }

    fn exam(course: &str, kind: &str, date: &str, time: Option<&str>) -> Exam {
        Exam { id: None, course: course.into(), kind: kind.into(), date: date.into(), time: time.map(Into::into), location: String::new(), note: String::new(), reminded_on: None }
    }

    #[test]
    fn exams_sort_edit_and_validate() {
        let db = Db::memory().unwrap();
        db.save_exam(&exam("B", "quiz", "2027-01-08", None)).unwrap();
        db.save_exam(&exam("A", "final", "2027-01-08", Some("09:00"))).unwrap();
        db.save_exam(&exam("C", "test", "2027-01-02", Some("14:00"))).unwrap();
        let mut all = db.exams().unwrap();
        assert_eq!(all.iter().map(|e| e.course.as_str()).collect::<String>(), "CAB");
        all[0].kind = "midterm".into();
        db.save_exam(&all[0]).unwrap();
        assert_eq!(db.exams().unwrap()[0].kind, "midterm");
        assert_eq!(db.exams().unwrap().len(), 3);
        db.delete_exam(all[0].id.unwrap()).unwrap();
        assert_eq!(db.exams().unwrap().len(), 2);
        for bad in [exam(" ", "quiz", "2027-01-08", None), exam("A", "essay", "2027-01-08", None), exam("A", "quiz", "8/1", None), exam("A", "quiz", "2027-01-08", Some("25:00"))] {
            assert!(db.save_exam(&bad).is_err());
        }
    }

    #[test]
    fn assignments_sort_submit_and_validate() {
        let db = Db::memory().unwrap();
        let a = |course: &str, date: Option<&str>, time: Option<&str>, kind: &str| Assignment {
            id: None, course: course.into(), name: String::new(), due_date: date.map(Into::into), due_time: time.map(Into::into), kind: kind.into(), note: String::new(), submitted: false,
        };
        db.save_assignment(&a("D", None, None, "group")).unwrap();
        db.save_assignment(&a("C", Some("2027-01-08"), None, "group")).unwrap();
        db.save_assignment(&a("B", Some("2027-01-08"), Some("17:00"), "individual")).unwrap();
        db.save_assignment(&a("A", Some("2027-01-02"), None, "individual")).unwrap();
        let all = db.assignments().unwrap();
        assert_eq!(all.iter().map(|a| a.course.as_str()).collect::<String>(), "ABCD");
        // 改内容不会动「已提交」
        db.submit_assignment(all[0].id.unwrap(), true).unwrap();
        db.save_assignment(&Assignment { note: "x".into(), ..all[0].clone() }).unwrap();
        assert!(db.assignments().unwrap()[0].submitted);
        db.submit_assignment(all[0].id.unwrap(), false).unwrap();
        assert!(!db.assignments().unwrap()[0].submitted);
        db.delete_assignment(all[0].id.unwrap()).unwrap();
        assert_eq!(db.assignments().unwrap().len(), 3);
        for bad in [a("", None, None, "group"), a("A", None, Some("10:00"), "group"), a("A", Some("x"), None, "group"), a("A", None, None, "team")] {
            assert!(db.save_assignment(&bad).is_err());
        }
    }

    #[test]
    fn version_two_exams_survive_and_editing_keeps_the_reminder_day() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(MIGRATIONS[0]).unwrap();
        c.execute_batch(MIGRATIONS[1]).unwrap();
        c.execute_batch("PRAGMA user_version = 2; INSERT INTO exam VALUES (7, '数据结构', 'final', '2027-01-08', '14:00', 'LT 3', '');").unwrap();
        let db = Db::init(c).unwrap();
        let e = db.exams().unwrap().remove(0);
        assert_eq!((e.id, e.location.as_str(), &e.reminded_on), (Some(7), "LT 3", &None));
        db.mark_reminded(7, "2027-01-02").unwrap();
        db.save_exam(&e).unwrap();
        assert_eq!(db.exams().unwrap()[0].reminded_on.as_deref(), Some("2027-01-02"));
    }

    #[test]
    fn version_four_assignments_survive() {
        let c = Connection::open_in_memory().unwrap();
        for m in &MIGRATIONS[..4] {
            c.execute_batch(m).unwrap();
        }
        c.execute_batch(
            "PRAGMA user_version = 4;
             INSERT INTO assignment VALUES (3, '概率论', '2027-01-08', '17:00', 'group', '交到 Canvas', '2027-01-01');
             INSERT INTO course VALUES (1, '概率论', NULL); INSERT INTO file VALUES (5, 1, 'lecture1.pdf', NULL, 1, 1, '2027-01-01');",
        )
        .unwrap();
        let db = Db::init(c).unwrap();
        let a = db.assignments().unwrap().remove(0);
        assert_eq!((a.id, a.name.as_str(), a.note.as_str(), a.submitted), (Some(3), "", "交到 Canvas", true));
        let read: bool = db.0.query_row("SELECT read_at IS NOT NULL FROM file WHERE id = 5", [], |r| r.get(0)).unwrap();
        assert!(read);
    }

    #[test]
    fn play_time_from_the_first_game_page_counts_towards_the_day() {
        let c = Connection::open_in_memory().unwrap();
        for m in &MIGRATIONS[..6] {
            c.execute_batch(m).unwrap();
        }
        c.execute_batch(
            "PRAGMA user_version = 6;
             INSERT INTO game (id, file) VALUES (1, 'a.lnk'), (2, 'b.lnk');
             INSERT INTO play VALUES (1, 's1', '2026-12-26', 600), (2, 's2', '2026-12-26', 60), (1, 'manual x', '', 7200);",
        )
        .unwrap();
        let db = Db::init(c).unwrap();
        assert_eq!((db.play_day("2026-12-26").unwrap(), db.play_day("").unwrap()), (660, 0));
    }

    #[test]
    fn phase_one_database_upgrades_without_losing_anything() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(MIGRATIONS[0]).unwrap();
        c.execute_batch(
            "PRAGMA user_version = 1;
             INSERT INTO setting VALUES ('study_root', 'C:\\Users\\me\\Year 1'), ('onboarded', '1');
             INSERT INTO term VALUES ('current', '本学期', '2026-09-21', '2027-01-03', 1);",
        )
        .unwrap();
        let db = Db::init(c).unwrap();
        assert_eq!(db.get("study_root").as_deref(), Some(r"C:\Users\me\Year 1"));
        assert_eq!(db.term().unwrap().unwrap().start_date, "2026-09-21");
        assert!(db.exams().unwrap().is_empty());
        db.set("workspace_root", "D:\\code").unwrap();
    }

    #[test]
    fn survives_reopen_and_keeps_seven_backups() {
        let dir = std::env::temp_dir().join(format!("glassdesk-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("glassdesk.db");
        {
            let mut db = Db::open(&path).unwrap();
            db.set("edge", "left").unwrap();
            db.save_term(Some(&term())).unwrap();
        }
        let db = Db::open(&path).unwrap();
        assert_eq!(db.get("edge").as_deref(), Some("left"));
        let backups = dir.join("backups");
        for d in 1..=10 {
            db.backup_daily(&backups, &format!("2027-01-{d:02}")).unwrap();
        }
        db.backup_daily(&backups, "2027-01-10").unwrap();
        let mut names: Vec<_> = fs::read_dir(&backups).unwrap().flatten().map(|e| e.file_name().into_string().unwrap()).collect();
        names.sort();
        assert_eq!(names.len(), 7);
        assert_eq!(names[0], "glassdesk-2027-01-04.db");
        let copy = Db::open(&backups.join("glassdesk-2027-01-10.db")).unwrap();
        assert_eq!(copy.term().unwrap(), Some(term()));
        drop((db, copy));
        fs::remove_dir_all(&dir).unwrap();
    }
}

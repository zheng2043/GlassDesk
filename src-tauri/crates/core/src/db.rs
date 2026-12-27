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
", "
CREATE TABLE sem (
  id INTEGER PRIMARY KEY AUTOINCREMENT,
  year INTEGER, num INTEGER, folder TEXT,
  start_date TEXT, weeks INTEGER, review INTEGER NOT NULL DEFAULT 0, exam INTEGER NOT NULL DEFAULT 0, end_date TEXT,
  teach_to TEXT, review_from TEXT, review_to TEXT, exam_from TEXT, exam_to TEXT,
  holiday_weeks INTEGER, holiday_from TEXT, holiday_to TEXT,
  UNIQUE (year, num)
);
CREATE TABLE sem_break (
  sem INTEGER NOT NULL REFERENCES sem(id) ON DELETE CASCADE,
  label TEXT NOT NULL, start_date TEXT NOT NULL, end_date TEXT NOT NULL,
  counts_as_week INTEGER NOT NULL DEFAULT 0
);
INSERT INTO sem (id, folder, start_date, end_date) SELECT 1,
  (SELECT value FROM setting WHERE key = 'study_root'),
  (SELECT start_date FROM term WHERE id = 'current'),
  (SELECT end_date FROM term WHERE id = 'current');
INSERT INTO sem_break SELECT 1, label, start_date, end_date, counts_as_week FROM term_break WHERE term_id = 'current';
INSERT INTO setting VALUES ('sem_now', '1');
DELETE FROM setting WHERE key = 'study_root';
DROP TABLE term_break;
DROP TABLE term;
CREATE TABLE course_new (
  id INTEGER PRIMARY KEY,
  sem INTEGER NOT NULL REFERENCES sem(id),
  name TEXT NOT NULL, disk_id TEXT,
  tut_offset INTEGER NOT NULL DEFAULT 0, lab_offset INTEGER NOT NULL DEFAULT 0,
  tut_declined INTEGER, lab_declined INTEGER,
  UNIQUE (sem, name)
);
INSERT INTO course_new SELECT id, 1, name, disk_id, tut_offset, lab_offset, tut_declined, lab_declined FROM course;
DROP TABLE course;
ALTER TABLE course_new RENAME TO course;
ALTER TABLE exam ADD COLUMN sem INTEGER REFERENCES sem(id);
UPDATE exam SET sem = 1;
ALTER TABLE assignment ADD COLUMN sem INTEGER REFERENCES sem(id);
UPDATE assignment SET sem = 1;
", "
CREATE TABLE memo (id INTEGER PRIMARY KEY AUTOINCREMENT, title TEXT NOT NULL, date TEXT NOT NULL, time TEXT);
", "
CREATE TABLE work (
  file INTEGER PRIMARY KEY REFERENCES file(id),
  course INTEGER NOT NULL REFERENCES course(id),
  folder TEXT NOT NULL, disk_id TEXT
);
ALTER TABLE file_op ADD COLUMN ticked INTEGER REFERENCES file(id);
", "
ALTER TABLE app ADD COLUMN file TEXT;
ALTER TABLE app_group ADD COLUMN folder TEXT;
ALTER TABLE app_group ADD COLUMN disk_id TEXT;
"];

/// 有这么多段的数据库都是以前的版本，升级前先留一份
const BEFORE_SEMS: usize = 10;

const SETTING_KEYS: &[&str] = &[
    "sem_now", "sem_next", "school_root", "school_sems", "school_asked", "games_root", "workspace_root", "life_root", "home_root", "shelf_life", "shelf_work", "clarity", "hints", "edge", "pill_pos", "pill_monitor", "bubble", "glass", "theme", "onboarded",
    "notify_exam", "notify_assignment", "notify_memo", "notify_ready", "ai", "ai_edge", "folded",
    "shortcut.toggle", "shortcut.study", "shortcut.games", "shortcut.claude",
];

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
                date.as_deref().map(crate::term::day).transpose()?;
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
        crate::term::day(&self.date)?;
        clock(self.time.as_deref())
    }
}

/// 考试和作业以外的事，例如交学费。不属于哪个学期。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Memo {
    pub id: Option<i64>,
    pub title: String,
    pub date: String,
    pub time: Option<String>,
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
    /// 这次提交顺便勾上的 Tutorial 或 Lab，撤销时要取消
    pub ticked: Option<i64>,
}

pub struct Db(pub(crate) Connection);

fn clock(s: Option<&str>) -> Result<()> {
    match s {
        Some(t) if chrono::NaiveTime::parse_from_str(t, "%H:%M").is_err() => Err("时间格式不对".into()),
        _ => Ok(()),
    }
}

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(err)?;
        }
        let c = Connection::open(path).map_err(err)?;
        let done: usize = c.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(err)?;
        if (1..=BEFORE_SEMS).contains(&done) {
            Self::keep_old(&c, path)?;
        }
        Self::init(c)
    }

    /// 这次升级要重排课程和学期，先把整个数据库原样留一份，不会被每天的备份挤掉。
    fn keep_old(c: &Connection, path: &Path) -> Result<()> {
        let dir = path.with_file_name("backups");
        fs::create_dir_all(&dir).map_err(err)?;
        let copy = dir.join("before-0.16.0.db");
        if !copy.exists() {
            let half = dir.join("before-0.16.0.tmp");
            let _ = fs::remove_file(&half);
            c.execute("VACUUM INTO ?1", [half.to_string_lossy()]).map_err(|e| format!("升级前备份数据没有成功，先没有升级：{e}"))?;
            fs::rename(&half, &copy).map_err(err)?;
        }
        Ok(())
    }

    pub fn memory() -> Result<Db> {
        Self::init(Connection::open_in_memory().map_err(err)?)
    }

    pub(crate) fn init(mut c: Connection) -> Result<Db> {
        // 升级时要重建表，建好、查过以后再打开外键检查
        c.pragma_update(None, "foreign_keys", false).map_err(err)?;
        c.query_row("PRAGMA journal_mode = WAL", [], |_| Ok(())).map_err(err)?;
        let done: usize = c.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(err)?;
        if done > MIGRATIONS.len() {
            return Err("数据文件来自更新版本的 GlassDesk，请先更新程序".into());
        }
        for (i, sql) in MIGRATIONS.iter().enumerate().skip(done) {
            let tx = c.transaction().map_err(err)?;
            tx.execute_batch(sql).map_err(err)?;
            let broken: Option<String> = tx.query_row("PRAGMA foreign_key_check", [], |r| r.get(0)).optional().map_err(err)?;
            if let Some(table) = broken {
                return Err(format!("升级数据时 {table} 对不上，没有改动"));
            }
            tx.pragma_update(None, "user_version", i + 1).map_err(err)?;
            tx.commit().map_err(err)?;
        }
        c.pragma_update(None, "foreign_keys", true).map_err(err)?;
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

    /// 一个学期的考试，按时间排好。
    pub fn exams(&self, sem: i64) -> Result<Vec<Exam>> {
        let mut st = self
            .0
            .prepare("SELECT id, course, kind, date, time, location, note, reminded_on FROM exam WHERE sem = ?1 ORDER BY date, time IS NULL, time")
            .map_err(err)?;
        let rows = st
            .query_map([sem], |r| {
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

    /// `sem` 只对新加的有用，修改时留在原来的学期。
    pub fn save_exam(&self, e: &Exam, sem: i64) -> Result<()> {
        e.check()?;
        self.0
            .execute(
                "INSERT INTO exam (id, course, kind, date, time, location, note, sem) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8) ON CONFLICT(id) DO UPDATE SET
                 course = ?2, kind = ?3, date = ?4, time = ?5, location = ?6, note = ?7",
                params![e.id, e.course.trim(), e.kind, e.date, e.time, e.location.trim(), e.note.trim(), sem],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn delete_exam(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM exam WHERE id = ?1", [id]).map_err(err)?;
        Ok(())
    }

    pub fn memos(&self) -> Result<Vec<Memo>> {
        let mut st = self.0.prepare("SELECT id, title, date, time FROM memo ORDER BY date, time IS NULL, time").map_err(err)?;
        let rows = st.query_map([], |r| Ok(Memo { id: r.get(0)?, title: r.get(1)?, date: r.get(2)?, time: r.get(3)? })).map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    pub fn save_memo(&self, m: &Memo) -> Result<()> {
        if m.title.trim().is_empty() {
            return Err("写一下要提醒什么".into());
        }
        crate::term::day(&m.date)?;
        clock(m.time.as_deref())?;
        self.0
            .execute(
                "INSERT INTO memo (id, title, date, time) VALUES (?1, ?2, ?3, ?4) ON CONFLICT(id) DO UPDATE SET title = ?2, date = ?3, time = ?4",
                params![m.id, m.title.trim(), m.date, m.time],
            )
            .map_err(err)?;
        Ok(())
    }

    pub fn delete_memo(&self, id: i64) -> Result<()> {
        self.0.execute("DELETE FROM memo WHERE id = ?1", [id]).map_err(err)?;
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
    pub fn assignments(&self, sem: i64) -> Result<Vec<Assignment>> {
        let mut st = self
            .0
            .prepare(
                "SELECT id, course, due_date, due_time, kind, note, submitted_at IS NOT NULL, name FROM assignment WHERE sem = ?1
                 ORDER BY due_date IS NULL, due_date, coalesce(due_time, '23:59'), id",
            )
            .map_err(err)?;
        let rows = st
            .query_map([sem], |r| {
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
    pub fn save_assignment(&self, a: &Assignment, sem: i64) -> Result<()> {
        a.check()?;
        self.0
            .execute(
                "INSERT INTO assignment (id, course, due_date, due_time, kind, note, name, sem) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(id) DO UPDATE SET course = ?2, due_date = ?3, due_time = ?4, kind = ?5, note = ?6, name = ?7",
                params![a.id, a.course.trim(), a.due_date, a.due_time, a.kind, a.note.trim(), a.name.trim(), sem],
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
                "INSERT INTO file_op (batch, op, src, dst, dst_size, dst_mtime, ticked) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![batch, if o.moved { "move" } else { "copy" }, o.src, o.dst, o.dst_size, o.dst_mtime, o.ticked],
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
                "SELECT id, op = 'move', src, dst, dst_size, dst_mtime, ticked FROM file_op WHERE undone = 0
                 AND batch = (SELECT max(batch) FROM file_op WHERE undone = 0) ORDER BY id DESC",
            )
            .map_err(err)?;
        let rows = st
            .query_map([], |r| {
                Ok(FileOp { id: r.get(0)?, moved: r.get(1)?, src: r.get(2)?, dst: r.get(3)?, dst_size: r.get(4)?, dst_mtime: r.get(5)?, ticked: r.get(6)? })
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
pub(crate) mod tests {
    use super::*;
    use crate::term::{Break, Plan};

    /// 停在第 `n` 段的旧数据库
    pub fn old_database(path: &Path, n: usize) -> Connection {
        let c = Connection::open(path).unwrap();
        for m in &MIGRATIONS[..n] {
            c.execute_batch(m).unwrap();
        }
        c.pragma_update(None, "user_version", n).unwrap();
        c
    }

    pub fn copy_table(from: &Connection, to: &Connection, table: &str, columns: &str) {
        let n = columns.split(',').count();
        let marks = vec!["?"; n].join(", ");
        let mut st = from.prepare(&format!("SELECT {columns} FROM {table}")).unwrap();
        let rows = st.query_map([], |r| (0..n).map(|i| r.get::<_, rusqlite::types::Value>(i)).collect::<rusqlite::Result<Vec<_>>>()).unwrap();
        for row in rows {
            to.execute(&format!("INSERT INTO {table} ({columns}) VALUES ({marks})"), rusqlite::params_from_iter(row.unwrap())).unwrap();
        }
    }

    fn term() -> Plan {
        Plan {
            start_date: "2027-01-11".into(),
            weeks: Some(14),
            review: 1,
            exam: 2,
            holiday_weeks: Some(3),
            breaks: vec![Break { label: "Recess Week".into(), start_date: "2027-02-22".into(), end_date: "2027-02-28".into(), counts_as_week: false }],
            ..Plan::default()
        }
    }

    #[test]
    fn settings_round_trip_and_reject_unknown_keys() {
        let db = Db::memory().unwrap();
        assert_eq!(db.get("edge"), None);
        db.set("edge", "left").unwrap();
        db.set("edge", "right").unwrap();
        db.set("games_root", r"D:\课程\Year 1").unwrap();
        assert_eq!(db.get("edge").as_deref(), Some("right"));
        // 另外一个是「现在是哪个学期」
        assert_eq!(db.settings().unwrap().len(), 3);
        assert!(db.set("nope", "1").is_err());
    }

    #[test]
    fn plan_round_trip_replace_and_clear() {
        let mut db = Db::memory().unwrap();
        assert_eq!(db.sem(1).unwrap().plan, None);
        db.save_plan(1, Some(&term())).unwrap();
        db.save_plan(1, Some(&term())).unwrap();
        assert_eq!(db.sem(1).unwrap().plan, Some(term()));
        // 不合理的不存，旧的留着
        for bad in [Plan { weeks: Some(0), ..term() }, Plan { start_date: "2027-13-40".into(), ..term() }, Plan { start_date: "2027-03-01".into(), ..term() }] {
            assert!(db.save_plan(1, Some(&bad)).is_err());
        }
        assert_eq!(db.sem(1).unwrap().plan, Some(term()));
        // 改成按日期填
        let some = |s: &str| Some(s.to_string());
        let dated = Plan { teach_to: some("2027-04-16"), review_from: some("2027-04-19"), review_to: some("2027-04-23"), exam_from: some("2027-04-26"), exam_to: some("2027-05-07"), ..term() };
        db.save_plan(1, Some(&dated)).unwrap();
        assert_eq!(db.sem(1).unwrap().plan, Some(dated));
        db.save_plan(1, None).unwrap();
        assert_eq!(db.sem(1).unwrap().plan, None);
    }

    #[test]
    fn memos_are_kept_in_order_and_checked() {
        let db = Db::memory().unwrap();
        let memo = |title: &str, date: &str, time: Option<&str>| Memo { id: None, title: title.into(), date: date.into(), time: time.map(Into::into) };
        db.save_memo(&memo("还书", "2027-01-05", None)).unwrap();
        db.save_memo(&memo(" 交学费 ", "2027-01-05", Some("17:00"))).unwrap();
        db.save_memo(&memo("办签证", "2027-01-02", None)).unwrap();
        for bad in [memo(" ", "2027-01-05", None), memo("a", "", None), memo("a", "2027-01-05", Some("25:00"))] {
            assert!(db.save_memo(&bad).is_err());
        }
        let all = db.memos().unwrap();
        assert_eq!(all.iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), ["办签证", "交学费", "还书"]);
        db.save_memo(&Memo { date: "2027-01-01".into(), ..all[2].clone() }).unwrap();
        db.delete_memo(all[0].id.unwrap()).unwrap();
        assert_eq!(db.memos().unwrap().iter().map(|m| m.title.as_str()).collect::<Vec<_>>(), ["还书", "交学费"]);
    }

    fn exam(course: &str, kind: &str, date: &str, time: Option<&str>) -> Exam {
        Exam { id: None, course: course.into(), kind: kind.into(), date: date.into(), time: time.map(Into::into), location: String::new(), note: String::new(), reminded_on: None }
    }

    #[test]
    fn exams_sort_edit_and_validate() {
        let db = Db::memory().unwrap();
        db.save_exam(&exam("B", "quiz", "2027-01-08", None), 1).unwrap();
        db.save_exam(&exam("A", "final", "2027-01-08", Some("09:00")), 1).unwrap();
        db.save_exam(&exam("C", "test", "2027-01-02", Some("14:00")), 1).unwrap();
        let mut all = db.exams(1).unwrap();
        assert_eq!(all.iter().map(|e| e.course.as_str()).collect::<String>(), "CAB");
        all[0].kind = "midterm".into();
        db.save_exam(&all[0], 1).unwrap();
        assert_eq!(db.exams(1).unwrap()[0].kind, "midterm");
        assert_eq!(db.exams(1).unwrap().len(), 3);
        db.delete_exam(all[0].id.unwrap()).unwrap();
        assert_eq!(db.exams(1).unwrap().len(), 2);
        for bad in [exam(" ", "quiz", "2027-01-08", None), exam("A", "essay", "2027-01-08", None), exam("A", "quiz", "8/1", None), exam("A", "quiz", "2027-01-08", Some("25:00"))] {
            assert!(db.save_exam(&bad, 1).is_err());
        }
    }

    #[test]
    fn assignments_sort_submit_and_validate() {
        let db = Db::memory().unwrap();
        let a = |course: &str, date: Option<&str>, time: Option<&str>, kind: &str| Assignment {
            id: None, course: course.into(), name: String::new(), due_date: date.map(Into::into), due_time: time.map(Into::into), kind: kind.into(), note: String::new(), submitted: false,
        };
        db.save_assignment(&a("D", None, None, "group"), 1).unwrap();
        db.save_assignment(&a("C", Some("2027-01-08"), None, "group"), 1).unwrap();
        db.save_assignment(&a("B", Some("2027-01-08"), Some("17:00"), "individual"), 1).unwrap();
        db.save_assignment(&a("A", Some("2027-01-02"), None, "individual"), 1).unwrap();
        let all = db.assignments(1).unwrap();
        assert_eq!(all.iter().map(|a| a.course.as_str()).collect::<String>(), "ABCD");
        // 改内容不会动「已提交」
        db.submit_assignment(all[0].id.unwrap(), true).unwrap();
        db.save_assignment(&Assignment { note: "x".into(), ..all[0].clone() }, 1).unwrap();
        assert!(db.assignments(1).unwrap()[0].submitted);
        db.submit_assignment(all[0].id.unwrap(), false).unwrap();
        assert!(!db.assignments(1).unwrap()[0].submitted);
        db.delete_assignment(all[0].id.unwrap()).unwrap();
        assert_eq!(db.assignments(1).unwrap().len(), 3);
        for bad in [a("", None, None, "group"), a("A", None, Some("10:00"), "group"), a("A", Some("x"), None, "group"), a("A", None, None, "team")] {
            assert!(db.save_assignment(&bad, 1).is_err());
        }
    }

    #[test]
    fn version_two_exams_survive_and_editing_keeps_the_reminder_day() {
        let c = Connection::open_in_memory().unwrap();
        c.execute_batch(MIGRATIONS[0]).unwrap();
        c.execute_batch(MIGRATIONS[1]).unwrap();
        c.execute_batch("PRAGMA user_version = 2; INSERT INTO exam VALUES (7, '数据结构', 'final', '2027-01-08', '14:00', 'LT 3', '');").unwrap();
        let db = Db::init(c).unwrap();
        let e = db.exams(1).unwrap().remove(0);
        assert_eq!((e.id, e.location.as_str(), &e.reminded_on), (Some(7), "LT 3", &None));
        db.mark_reminded(7, "2027-01-02").unwrap();
        db.save_exam(&e, 1).unwrap();
        assert_eq!(db.exams(1).unwrap()[0].reminded_on.as_deref(), Some("2027-01-02"));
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
        let a = db.assignments(1).unwrap().remove(0);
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
        let sem = db.sem(1).unwrap();
        assert_eq!(sem.folder.as_deref(), Some(r"C:\Users\me\Year 1"));
        assert_eq!(sem.plan.unwrap().start_date, "2026-09-21");
        assert!(db.exams(1).unwrap().is_empty());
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
            db.save_plan(1, Some(&term())).unwrap();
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
        assert_eq!(copy.sem(1).unwrap().plan, Some(term()));
        drop((db, copy));
        fs::remove_dir_all(&dir).unwrap();
    }
}

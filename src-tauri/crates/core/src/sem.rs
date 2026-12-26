//! 学期：现在是哪一个、下一个是哪一个、课程在哪个文件夹。每个学期各有自己的课程、考试和作业。
use crate::{
    db::{err, Db, Exam, Result},
    school,
    term::{Break, Dates, Plan},
};
use chrono::NaiveDateTime;
use rusqlite::{params, OptionalExtension};
use serde::Serialize;
use std::path::{Path, PathBuf};

const NOW: &str = "sem_now";
const NEXT: &str = "sem_next";
const ROOT: &str = "school_root";
const SEMS: &str = "school_sems";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Sem {
    pub id: i64,
    /// 按学年管理时才有
    pub year: Option<u32>,
    pub num: Option<u32>,
    pub label: String,
    pub folder: Option<String>,
    pub plan: Option<Plan>,
    pub dates: Option<Dates>,
    pub ends_at: Option<NaiveDateTime>,
}

impl Sem {
    fn started(&self, now: NaiveDateTime) -> bool {
        self.dates.as_ref().is_some_and(|d| d.start <= now.date())
    }
    fn ended(&self, now: NaiveDateTime) -> bool {
        self.ends_at.is_some_and(|t| t <= now)
    }
}

/// 此刻的学期。
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// 现在的；假期里是刚结束的那个
    pub sem: Sem,
    /// 已经添加、还没开学的
    pub next: Option<Sem>,
    /// 学习、待办和作业用哪一个。假期里没有
    pub active: Option<i64>,
}

impl Place {
    fn get(&self, id: i64) -> &Sem {
        self.next.as_ref().filter(|n| n.id == id).unwrap_or(&self.sem)
    }
    pub fn active(&self) -> Option<&Sem> {
        self.active.map(|id| self.get(id))
    }
    /// 考试算在哪个学期里：这个学期没完就是它，完了就是下一个。
    pub fn exams_in(&self) -> i64 {
        self.active.unwrap_or(self.sem.id)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct School {
    pub root: String,
    pub sems: Vec<u32>,
}

type Row = (i64, Option<u32>, Option<u32>, Option<String>, Option<Plan>);

impl Db {
    fn sem_rows(&self) -> Result<Vec<Row>> {
        let mut st = self
            .0
            .prepare("SELECT id, year, num, folder, start_date, weeks, review, exam, end_date, holiday_weeks, holiday_from, holiday_to,
                      teach_to, review_from, review_to, exam_from, exam_to FROM sem ORDER BY id")
            .map_err(err)?;
        let rows = st
            .query_map([], |r| {
                let start: Option<String> = r.get(4)?;
                let plan = match start {
                    None => None,
                    Some(start_date) => Some(Plan {
                        start_date,
                        weeks: r.get(5)?,
                        review: r.get(6)?,
                        exam: r.get(7)?,
                        end_date: r.get(8)?,
                        breaks: vec![],
                        holiday_weeks: r.get(9)?,
                        holiday_from: r.get(10)?,
                        holiday_to: r.get(11)?,
                        teach_to: r.get(12)?,
                        review_from: r.get(13)?,
                        review_to: r.get(14)?,
                        exam_from: r.get(15)?,
                        exam_to: r.get(16)?,
                    }),
                };
                Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?, plan))
            })
            .map_err(err)?;
        rows.collect::<rusqlite::Result<_>>().map_err(err)
    }

    fn full(&self, (id, year, num, folder, mut plan): Row) -> Result<Sem> {
        if let Some(p) = &mut plan {
            let mut st = self
                .0
                .prepare("SELECT label, start_date, end_date, counts_as_week FROM sem_break WHERE sem = ?1 ORDER BY start_date")
                .map_err(err)?;
            p.breaks = st
                .query_map([id], |r| Ok(Break { label: r.get(0)?, start_date: r.get(1)?, end_date: r.get(2)?, counts_as_week: r.get(3)? }))
                .map_err(err)?
                .collect::<rusqlite::Result<_>>()
                .map_err(err)?;
        }
        // 存的时候都检查过；万一有不合理的，当作还没填日期，照样能打开和修改
        let dates = plan.as_ref().and_then(|p| p.dates().ok());
        let exams: Vec<Exam> = if dates.is_some() { self.exams(id)? } else { vec![] };
        let ends_at = dates.as_ref().map(|d| d.ends_at(&exams));
        let label = match (year, num, &folder) {
            (Some(y), Some(n), _) => format!("Year {y} · sem{n}"),
            (_, _, Some(f)) => Path::new(f).file_name().map_or_else(|| f.clone(), |n| n.to_string_lossy().into_owned()),
            _ => "本学期".into(),
        };
        Ok(Sem { id, year, num, label, folder, plan, dates, ends_at })
    }

    pub fn sem(&self, id: i64) -> Result<Sem> {
        let row = self.sem_rows()?.into_iter().find(|r| r.0 == id).ok_or("找不到这个学期")?;
        self.full(row)
    }

    fn pointer(&self, key: &str) -> Option<i64> {
        self.get(key)?.parse().ok()
    }

    fn point(&self, key: &str, id: Option<i64>) -> Result<()> {
        match id {
            Some(id) => self.set(key, &id.to_string()),
            None => self.0.execute("DELETE FROM setting WHERE key = ?1", [key]).map(|_| ()).map_err(err),
        }
    }

    /// 现在是哪个学期。下一个到了开学那天，就成为现在的。
    pub fn place(&self, now: NaiveDateTime) -> Result<Place> {
        let mut next = self.pointer(NEXT).and_then(|id| self.sem(id).ok());
        let current = self.pointer(NOW).and_then(|id| self.sem(id).ok());
        let sem = match (current, next.take()) {
            // 现在的还没填日期，不知道什么时候结束，下一个直接接上
            (cur, Some(n)) if n.started(now) || cur.as_ref().is_none_or(|c| c.dates.is_none()) => {
                self.point(NOW, Some(n.id))?;
                self.point(NEXT, None)?;
                n
            }
            (Some(cur), n) => {
                next = n;
                cur
            }
            (None, _) => {
                let id = match self.sem_rows()?.last() {
                    Some(r) => r.0,
                    None => self.new_sem(None, None)?,
                };
                self.point(NOW, Some(id))?;
                self.sem(id)?
            }
        };
        let active = if sem.ended(now) { next.as_ref().map(|n| n.id) } else { Some(sem.id) };
        Ok(Place { sem, next, active })
    }

    fn new_sem(&self, at: Option<(u32, u32)>, folder: Option<&str>) -> Result<i64> {
        self.0
            .execute("INSERT INTO sem (year, num, folder) VALUES (?1, ?2, ?3)", params![at.map(|a| a.0), at.map(|a| a.1), folder])
            .map_err(err)?;
        Ok(self.0.last_insert_rowid())
    }

    /// 第几年第几个学期的记录，没有就加一条。
    fn sem_for(&self, year: u32, num: u32, folder: &Path) -> Result<i64> {
        let folder = folder.to_string_lossy();
        let id = self.0.query_row("SELECT id FROM sem WHERE year = ?1 AND num = ?2", [year, num], |r| r.get(0)).optional().map_err(err)?;
        match id {
            Some(id) => {
                self.set_folder(id, &folder)?;
                Ok(id)
            }
            None => self.new_sem(Some((year, num)), Some(&folder)),
        }
    }

    fn set_folder(&self, id: i64, folder: &str) -> Result<()> {
        self.0.execute("UPDATE sem SET folder = ?2 WHERE id = ?1", params![id, folder]).map_err(err)?;
        Ok(())
    }

    /// 传 None 清掉日期。写入在一个事务里，不合理的不存，旧的不变。
    pub fn save_plan(&mut self, id: i64, plan: Option<&Plan>) -> Result<()> {
        if let Some(p) = plan {
            p.dates()?;
        }
        let blank = Plan::default();
        let p = plan.unwrap_or(&blank);
        let tx = self.0.transaction().map_err(err)?;
        tx.execute(
            "UPDATE sem SET start_date = ?2, weeks = ?3, review = ?4, exam = ?5, end_date = ?6, holiday_weeks = ?7, holiday_from = ?8, holiday_to = ?9,
             teach_to = ?10, review_from = ?11, review_to = ?12, exam_from = ?13, exam_to = ?14 WHERE id = ?1",
            params![
                id, plan.map(|p| &p.start_date), p.weeks, p.review, p.exam, p.end_date, p.holiday_weeks, p.holiday_from, p.holiday_to,
                p.teach_to, p.review_from, p.review_to, p.exam_from, p.exam_to
            ],
        )
        .map_err(err)?;
        tx.execute("DELETE FROM sem_break WHERE sem = ?1", [id]).map_err(err)?;
        for b in &p.breaks {
            tx.execute("INSERT INTO sem_break VALUES (?1, ?2, ?3, ?4, ?5)", params![id, b.label.trim(), b.start_date, b.end_date, b.counts_as_week])
                .map_err(err)?;
        }
        tx.commit().map_err(err)
    }

    /// 添加新学期。到了开学那天自动换过去；现在的学期先结束了，假期里就先用它。
    pub fn add_sem(&mut self, at: Option<(u32, u32)>, folder: &Path, plan: &Plan, now: NaiveDateTime) -> Result<()> {
        let dates = plan.dates()?;
        let place = self.place(now)?;
        if let Some(cur) = &place.sem.dates {
            if dates.start <= cur.last() {
                return Err(format!("这个学期要到 {} 才结束，新学期的开学日期要在它后面", cur.last().format("%-m/%-d")));
            }
        }
        let same = |s: &Sem| match at {
            Some((y, n)) => (s.year, s.num) == (Some(y), Some(n)),
            None => s.folder.as_deref().is_some_and(|f| same_path(Path::new(f), folder)),
        };
        if same(&place.sem) {
            return Err(format!("{} 就是现在的学期", place.sem.label));
        }
        let known = match at {
            Some((y, n)) => Some(self.sem_for(y, n, folder)?),
            None => self.sem_rows()?.into_iter().rev().find(|r| r.3.as_deref().is_some_and(|f| same_path(Path::new(f), folder))).map(|r| r.0),
        };
        let id = match known {
            Some(id) => id,
            None => self.new_sem(None, Some(&folder.to_string_lossy()))?,
        };
        self.save_plan(id, Some(plan))?;
        self.point(NEXT, Some(id))
    }

    /// 不要已经添加、还没开学的那个。里面的课程和文件都不动。
    pub fn cancel_next(&mut self) -> Result<()> {
        if let Some(id) = self.pointer(NEXT) {
            self.save_plan(id, None)?;
            self.point(NEXT, None)?;
        }
        Ok(())
    }

    pub fn school(&self) -> Option<School> {
        let root = self.get(ROOT)?;
        let sems: Vec<u32> = self.get(SEMS)?.split(',').filter_map(|n| n.parse().ok()).collect();
        (!sems.is_empty()).then_some(School { root, sems })
    }

    /// 改成按学年管理，或改动学校文件夹、年数和现在的位置。缺的文件夹会建好。
    pub fn save_school(&mut self, root: &Path, sems: &[u32], year: u32, num: u32, now: NaiveDateTime) -> Result<()> {
        if !sems.get((year as usize).wrapping_sub(1)).is_some_and(|n| (1..=*n).contains(&num)) {
            return Err("先选好现在是第几年第几个学期".into());
        }
        school::create(root, sems)?;
        let folder = school::find(root, year, num).ok_or("建好的文件夹又不见了，再试一次")?;
        self.set(ROOT, &root.to_string_lossy())?;
        self.set(SEMS, &sems.iter().map(u32::to_string).collect::<Vec<_>>().join(","))?;
        // 学校文件夹搬了家，以前的学期也跟着指到新地方
        for (id, y, n, old, _) in self.sem_rows()? {
            let (Some(y), Some(n)) = (y, n) else { continue };
            if let Some(f) = school::find(root, y, n).filter(|f| old.as_deref() != Some(&*f.to_string_lossy())) {
                self.set_folder(id, &f.to_string_lossy())?;
            }
        }
        let place = self.place(now)?;
        let base = place.active().unwrap_or(&place.sem);
        if (base.year, base.num) == (Some(year), Some(num)) {
            return Ok(());
        }
        let taken: Option<i64> =
            self.0.query_row("SELECT id FROM sem WHERE year = ?1 AND num = ?2", [year, num], |r| r.get(0)).optional().map_err(err)?;
        if base.year.is_none() && taken.is_none() {
            // 一直在用的普通文件夹就是这个学期，记录全部留在原处
            self.0
                .execute("UPDATE sem SET year = ?2, num = ?3, folder = ?4 WHERE id = ?1", params![base.id, year, num, folder.to_string_lossy()])
                .map_err(err)?;
            return Ok(());
        }
        let id = self.sem_for(year, num, &folder)?;
        let used: bool = self
            .0
            .query_row(
                "SELECT (SELECT start_date FROM sem WHERE id = ?1) IS NOT NULL OR EXISTS (SELECT 1 FROM exam WHERE sem = ?1) OR EXISTS (SELECT 1 FROM assignment WHERE sem = ?1)",
                [id],
                |r| r.get(0),
            )
            .map_err(err)?;
        if !used {
            // 之前选错了：日期、考试和作业跟着换到对的学期
            self.save_plan(id, base.plan.as_ref())?;
            self.save_plan(base.id, None)?;
            for table in ["exam", "assignment"] {
                self.0.execute(&format!("UPDATE {table} SET sem = ?2 WHERE sem = ?1"), [base.id, id]).map_err(err)?;
            }
        }
        self.point(if base.id == place.sem.id { NOW } else { NEXT }, Some(id))
    }

    /// 不按学年管理时，现在的课程放在哪里。
    pub fn set_study_root(&self, path: &str, now: NaiveDateTime) -> Result<()> {
        let place = self.place(now)?;
        self.set_folder(place.active().unwrap_or(&place.sem).id, path)
    }

    /// 现在的学习文件夹看着就在一个学校文件夹里：学校文件夹、第几年、第几个学期。
    pub fn school_fit(&self, place: &Place) -> Option<(PathBuf, u32, u32)> {
        if self.school().is_some() {
            return None;
        }
        school::locate(Path::new(place.active().unwrap_or(&place.sem).folder.as_ref()?))
    }

    /// 这个学期的文件夹。改了大小写、空格之类的名字时，按第几年第几个学期重新找。
    pub fn sem_folder(&self, id: i64) -> Result<PathBuf> {
        let sem = self.sem(id)?;
        let folder = PathBuf::from(sem.folder.ok_or("还没有选择学习文件夹")?);
        if folder.is_dir() {
            return Ok(folder);
        }
        if let (Some(school), Some(y), Some(n)) = (self.school(), sem.year, sem.num) {
            if let Some(found) = school::find(Path::new(&school.root), y, n) {
                self.set_folder(id, &found.to_string_lossy())?;
                return Ok(found);
            }
        }
        Err("找不到学习文件夹，可能被移动或改名了".into())
    }

    /// 能翻看课程的学期，新的在前。学校文件夹里已经有的学期都算。
    pub fn all_sems(&self, now: NaiveDateTime) -> Result<Vec<Sem>> {
        if let Some(s) = self.school() {
            let root = Path::new(&s.root);
            for y in school::scan(root).unwrap_or_default() {
                for n in &y.sems {
                    self.sem_for(y.n, n.n, &root.join(&y.name).join(&n.name))?;
                }
            }
        }
        // 没有文件夹的、已经不在的不列
        let place = self.place(now)?;
        let mut out = vec![];
        for row in self.sem_rows()? {
            if row.3.as_deref().is_some_and(|f| Path::new(f).is_dir()) {
                out.push(self.full(row)?);
            }
        }
        let ahead = |s: &Sem| (s.year, s.num) > (place.get(place.exams_in()).year, place.get(place.exams_in()).num);
        // 还没读到的空学期不用列出来
        out.retain(|s| s.year.is_none() || !ahead(s) || Path::new(s.folder.as_deref().unwrap_or_default()).read_dir().is_ok_and(|mut d| d.next().is_some()));
        out.sort_by_key(|s| std::cmp::Reverse((s.year, s.num, s.id)));
        Ok(out)
    }

    /// 正在读的这个文件夹是哪个学期的；都不是就记成一个新的。
    pub(crate) fn sem_at(&self, root: &Path) -> Result<i64> {
        let rows = self.sem_rows()?;
        let current = [self.pointer(NOW), self.pointer(NEXT)];
        let here = |r: &&Row| r.3.as_deref().is_some_and(|f| Path::new(f) == root);
        if let Some(r) = rows.iter().filter(here).max_by_key(|r| current.contains(&Some(r.0))) {
            return Ok(r.0);
        }
        let folder = root.to_string_lossy();
        match rows.iter().find(|r| Some(r.0) == current[0] && r.3.is_none()) {
            Some(r) => self.set_folder(r.0, &folder).map(|()| r.0),
            None => self.new_sem(None, Some(&folder)),
        }
    }

    fn folder_by(&self, sql: &str, id: i64) -> Result<PathBuf> {
        let sem: Option<i64> = self.0.query_row(sql, [id], |r| r.get(0)).optional().map_err(err)?;
        self.sem_folder(sem.ok_or("找不到它，可能刚被移走了")?)
    }

    /// 一门课、一个文件所在学期的文件夹。翻看以前的学期时也对。
    pub fn folder_of_course(&self, id: i64) -> Result<PathBuf> {
        self.folder_by("SELECT sem FROM course WHERE id = ?1", id)
    }
    pub fn folder_of_file(&self, id: i64) -> Result<PathBuf> {
        self.folder_by("SELECT c.sem FROM file f JOIN course c ON c.id = f.course WHERE f.id = ?1", id)
    }

    /// 所有学期的文件夹，用来判断一个文件能不能打开。
    pub fn all_folders(&self) -> Result<Vec<PathBuf>> {
        Ok(self.sem_rows()?.into_iter().filter_map(|r| r.3.map(PathBuf::from)).collect())
    }
}

fn same_path(a: &Path, b: &Path) -> bool {
    a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{db::Assignment, study::Item};
    use std::fs;

    struct School(PathBuf, Db);
    impl School {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("gd-sem-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("XMU")).unwrap();
            School(root, Db::memory().unwrap())
        }
        fn file(&self, p: &str, text: &str) {
            let p = self.0.join("XMU").join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(p, text).unwrap();
        }
        fn dir(&self, p: &str) -> PathBuf {
            self.0.join("XMU").join(p)
        }
        fn setup(&mut self, sems: &[u32], year: u32, num: u32, now: &str) {
            let root = self.0.join("XMU");
            self.1.save_school(&root, sems, year, num, at(now)).unwrap();
        }
        fn items(&mut self, folder: &str) -> Vec<Item> {
            let dir = self.dir(folder);
            self.1.study(&dir).unwrap().into_iter().flat_map(|c| c.items).collect()
        }
        fn read(&mut self, folder: &str) -> Vec<String> {
            self.items(folder).into_iter().filter(|i| i.read).map(|i| i.name).collect()
        }
        fn tick(&mut self, folder: &str, name: &str) {
            let id = self.items(folder).into_iter().find(|i| i.name == name).unwrap().id.unwrap();
            self.1.mark_read(id, true).unwrap();
        }
        fn place(&self, now: &str) -> Place {
            self.1.place(at(now)).unwrap()
        }
    }
    impl Drop for School {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn at(s: &str) -> NaiveDateTime {
        format!("{s}:00").parse().unwrap()
    }
    fn plan(start: &str) -> Plan {
        Plan { start_date: start.into(), weeks: Some(14), review: 1, exam: 2, holiday_weeks: Some(4), ..Plan::default() }
    }
    fn exam(date: &str, time: Option<&str>) -> Exam {
        Exam { id: None, course: "A".into(), kind: "final".into(), date: date.into(), time: time.map(Into::into), location: String::new(), note: String::new(), reminded_on: None }
    }
    fn homework(name: &str) -> Assignment {
        Assignment { id: None, course: "A".into(), name: name.into(), due_date: Some("2027-01-20".into()), due_time: None, kind: "group".into(), note: String::new(), submitted: false }
    }

    #[test]
    fn a_term_a_holiday_and_the_next_term() {
        let mut s = School::new("year");
        s.setup(&[2, 2], 1, 1, "2026-09-01T10:00");
        s.1.save_plan(1, Some(&plan("2026-09-21"))).unwrap();
        s.1.save_exam(&exam("2027-01-12", Some("14:00")), 1).unwrap();
        s.1.save_assignment(&homework("H1"), 1).unwrap();
        for (now, active) in [
            ("2026-09-20T23:59", Some(1)),
            ("2026-09-21T00:00", Some(1)),
            ("2027-01-12T16:59", Some(1)),
            ("2027-01-12T17:00", None),
            ("2027-02-20T10:00", None),
        ] {
            assert_eq!(s.place(now).active, active, "{now}");
        }
        // 没交的作业还在，只是不显示
        assert_eq!(s.1.assignments(1).unwrap().len(), 1);

        // 假期里提前添加：先用新的文件夹，到开学那天自动换过去
        let now = at("2027-01-30T10:00");
        let dir = s.dir("Year 1/sem2");
        assert!(s.1.add_sem(Some((1, 2)), &dir, &plan("2027-01-11"), now).unwrap_err().contains("1/17"));
        assert!(s.1.add_sem(Some((1, 1)), &s.dir("Year 1/sem1"), &plan("2027-02-15"), now).is_err());
        s.1.add_sem(Some((1, 2)), &dir, &plan("2027-02-15"), now).unwrap();
        let p = s.place("2027-01-30T10:00");
        let next = p.active().unwrap().clone();
        assert_eq!((p.sem.id, next.label.as_str(), next.folder.as_deref()), (1, "Year 1 · sem2", dir.to_str()));
        assert_eq!(p.exams_in(), next.id);
        assert_eq!(s.place("2027-02-14T23:59").sem.id, 1);
        let p = s.place("2027-02-15T00:00");
        assert_eq!((p.sem.id, p.next, p.active), (next.id, None, Some(next.id)));
        assert!(s.1.assignments(next.id).unwrap().is_empty() && s.1.exams(next.id).unwrap().is_empty());
        // 从前的还在
        assert_eq!(s.1.exams(1).unwrap().len(), 1);
    }

    #[test]
    fn adding_ahead_does_not_cut_the_current_term_short() {
        let mut s = School::new("ahead");
        s.setup(&[2], 1, 1, "2026-09-01T10:00");
        s.1.save_plan(1, Some(&plan("2026-09-21"))).unwrap();
        let now = "2026-12-01T10:00";
        let dir = s.dir("Year 1/sem2");
        s.1.add_sem(Some((1, 2)), &dir, &plan("2027-02-15"), at(now)).unwrap();
        assert_eq!(s.place(now).active, Some(1));
        s.1.cancel_next().unwrap();
        assert_eq!(s.place("2027-03-01T10:00").next, None);
        assert_eq!(s.place("2027-03-01T10:00").active, None);
    }

    #[test]
    fn same_named_courses_in_two_terms_stay_apart() {
        let mut s = School::new("apart");
        // 两个学期有同名的课，里面的文件名、大小也一样
        s.file("Year 1/sem1/Maths/Lectures/lecture1.pdf", "one");
        s.file("Year 1/sem2/Maths/Lectures/lecture1.pdf", "two");
        s.setup(&[2], 1, 1, "2026-09-01T10:00");
        s.tick("Year 1/sem1", "lecture1.pdf");
        assert_eq!(s.read("Year 1/sem2"), Vec::<String>::new());
        assert_eq!(s.read("Year 1/sem1"), ["lecture1.pdf"]);
        // 复制过去的课件不会把旧学期的已读带走
        let (a, b) = (s.dir("Year 1/sem1/Maths/Lectures/lecture1.pdf"), s.dir("Year 1/sem2/Maths/Lectures/copy"));
        fs::create_dir_all(&b).unwrap();
        fs::copy(&a, b.join("lecture1.pdf")).unwrap();
        let time = fs::metadata(&a).unwrap().modified().unwrap();
        fs::File::options().write(true).open(b.join("lecture1.pdf")).unwrap().set_modified(time).unwrap();
        assert!(s.read("Year 1/sem2").is_empty());
        assert_eq!(s.read("Year 1/sem1"), ["lecture1.pdf"]);
        // 真的搬过去了，已读跟着走
        fs::rename(&a, s.dir("Year 1/sem2/Maths/Lectures/moved.pdf")).unwrap();
        assert_eq!(s.read("Year 1/sem2"), ["moved.pdf"]);
        // 整门课搬过去也一样
        s.file("Year 1/sem1/Physics/Lectures/w1.pdf", "p");
        s.tick("Year 1/sem1", "w1.pdf");
        fs::rename(s.dir("Year 1/sem1/Physics"), s.dir("Year 1/sem2/Physics")).unwrap();
        assert_eq!(s.read("Year 1/sem2"), ["moved.pdf", "w1.pdf"]);
    }

    #[test]
    fn a_missing_drive_is_not_a_move() {
        let mut s = School::new("drive");
        s.file("Year 1/sem1/Maths/lecture1.pdf", "same");
        s.setup(&[2], 1, 1, "2026-09-01T10:00");
        s.tick("Year 1/sem1", "lecture1.pdf");
        let time = fs::metadata(s.dir("Year 1/sem1/Maths/lecture1.pdf")).unwrap().modified().unwrap();
        fs::rename(s.dir("Year 1/sem1"), s.0.join("unplugged")).unwrap();
        s.file("Year 1/sem2/Maths/lecture1.pdf", "same");
        fs::File::options().write(true).open(s.dir("Year 1/sem2/Maths/lecture1.pdf")).unwrap().set_modified(time).unwrap();
        assert!(s.read("Year 1/sem2").is_empty());
        fs::rename(s.0.join("unplugged"), s.dir("Year 1/sem1")).unwrap();
        assert_eq!(s.read("Year 1/sem1"), ["lecture1.pdf"]);
    }

    #[test]
    fn choosing_the_wrong_term_can_be_put_right() {
        let mut s = School::new("wrong");
        s.setup(&[2, 2], 1, 1, "2026-09-01T10:00");
        s.1.save_plan(1, Some(&plan("2026-09-21"))).unwrap();
        s.1.save_exam(&exam("2027-01-12", None), 1).unwrap();
        s.1.save_assignment(&homework("H1"), 1).unwrap();
        s.setup(&[2, 2], 2, 1, "2026-10-01T10:00");
        let p = s.place("2026-10-01T10:00");
        assert_eq!((p.sem.label.as_str(), p.active), ("Year 2 · sem1", Some(p.sem.id)));
        assert_eq!(p.sem.plan, Some(plan("2026-09-21")));
        assert_eq!((s.1.exams(p.sem.id).unwrap().len(), s.1.assignments(p.sem.id).unwrap().len()), (1, 1));
        assert!(s.1.save_school(&s.0.join("XMU"), &[2, 2], 2, 3, at("2026-10-01T10:00")).is_err());
        assert!(s.1.save_school(&s.0.join("XMU"), &[2, 2], 0, 1, at("2026-10-01T10:00")).is_err());
        // 换到已经有记录的学期，各归各的
        s.1.save_exam(&exam("2026-11-01", None), 1).unwrap();
        s.setup(&[2, 2], 1, 1, "2026-10-01T10:00");
        assert_eq!(s.1.exams(1).unwrap().len(), 1);
        assert_eq!(s.1.exams(p.sem.id).unwrap().len(), 1);
    }

    #[test]
    fn lists_terms_and_follows_a_moved_or_renamed_school() {
        let mut s = School::new("list");
        s.file("Year 1/sem1/Maths/lecture1.pdf", "x");
        s.setup(&[2, 2], 2, 1, "2026-09-01T10:00");
        let labels = |s: &School| s.1.all_sems(at("2026-10-01T10:00")).unwrap().into_iter().map(|x| x.label).collect::<Vec<_>>();
        assert_eq!(labels(&s), ["Year 2 · sem1", "Year 1 · sem2", "Year 1 · sem1"]);
        s.tick("Year 1/sem1", "lecture1.pdf");
        // 学期文件夹改了写法
        fs::rename(s.dir("Year 2/sem1"), s.dir("Year 2/Sem 1")).unwrap();
        assert_eq!(s.1.sem_folder(1).unwrap(), s.dir("Year 2/Sem 1"));
        // 整个学校文件夹搬走，再选一次新地方
        fs::rename(s.0.join("XMU"), s.0.join("大学")).unwrap();
        assert!(s.1.sem_folder(1).is_err());
        let root = s.0.join("大学");
        s.1.save_school(&root, &[2, 2], 2, 1, at("2026-10-01T10:00")).unwrap();
        assert_eq!(s.1.sem_folder(1).unwrap(), root.join("Year 2/Sem 1"));
        let items: Vec<Item> = s.1.study(&root.join("Year 1/sem1")).unwrap().into_iter().flat_map(|c| c.items).collect();
        assert!(items[0].read);
        assert_eq!(s.1.folder_of_file(items[0].id.unwrap()).unwrap(), root.join("Year 1/sem1"));
    }

    #[test]
    fn a_plain_folder_still_works() {
        let mut s = School::new("plain");
        s.file("课程/A/lecture1.pdf", "x");
        s.file("新课程/A/lecture1.pdf", "y");
        let now = at("2026-10-01T10:00");
        s.1.set_study_root(s.dir("课程").to_str().unwrap(), now).unwrap();
        s.tick("课程", "lecture1.pdf");
        let p = s.1.place(now).unwrap();
        assert_eq!((p.sem.label.as_str(), p.active), ("课程", Some(1)));
        assert_eq!(s.1.school_fit(&p), None);
        s.1.save_plan(1, Some(&plan("2026-09-21"))).unwrap();
        s.1.add_sem(None, &s.dir("新课程").clone(), &plan("2027-02-15"), now).unwrap();
        let p = s.place("2027-02-15T10:00");
        assert_eq!(p.sem.label, "新课程");
        assert!(s.read("新课程").is_empty());
        assert_eq!(s.1.all_sems(at("2027-02-15T10:00")).unwrap().len(), 2);
        assert_eq!(s.read("课程"), ["lecture1.pdf"]);
    }

    /// 从 0.15.1 升上来：学习文件夹直接指着 XMU/Year 2/sem1，已读、笔记、配对、作业和考试都不能少。
    #[test]
    fn upgrading_keeps_everything_and_leaves_a_copy() {
        let mut s = School::new("upgrade");
        s.file("Year 2/sem1/Maths/Lectures/lecture1.pdf", "l1");
        s.file("Year 2/sem1/Maths/Lectures/lecture2.pdf", "l2");
        s.file("Year 2/sem1/Maths/Tutorials/Tut1.pdf", "t1");
        s.file("Year 1/sem2/Maths/Lectures/lecture1.pdf", "old");
        let root = s.dir("Year 2/sem1");
        let path = s.0.join("data").join("glassdesk.db");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        {
            // 先用现在的程序把文件认一遍，再倒回旧版本的表
            let mut db = Db::memory().unwrap();
            db.set_study_root(root.to_str().unwrap(), at("2026-12-01T10:00")).unwrap();
            let items: Vec<Item> = db.study(&root).unwrap().into_iter().flat_map(|c| c.items).collect();
            let id = |n: &str| items.iter().find(|i| i.name == n).unwrap().id.unwrap();
            db.mark_read(id("lecture1.pdf"), true).unwrap();
            db.mark_read(id("Tut1.pdf"), true).unwrap();
            db.set_link(id("Tut1.pdf"), &[id("lecture2.pdf")]).unwrap();
            db.save_note(&root, id("lecture1.pdf"), "我的笔记", None).unwrap();
            db.set_offset(1, crate::names::Role::Tutorial, 1).unwrap();
            let old = crate::db::tests::old_database(&path, 10);
            for (table, columns) in [
                ("course", "id, name, disk_id, tut_offset, lab_offset, tut_declined, lab_declined"),
                ("file", "id, course, rel_path, disk_id, size, mtime, read_at"),
                ("link", "practice, chapter, yes"),
                ("note", "file, chapter, typed"),
            ] {
                crate::db::tests::copy_table(&db.0, &old, table, columns);
            }
            old.execute_batch(&format!(
                "INSERT INTO setting VALUES ('study_root', '{}'), ('onboarded', '1'), ('theme', 'dark');
                 INSERT INTO term VALUES ('current', '本学期', '2026-09-21', '2027-01-17', 1);
                 INSERT INTO term_break VALUES ('current-0', 'current', 'Recess', '2026-11-02', '2026-11-08', 0);
                 INSERT INTO exam (id, course, kind, date, reminded_on) VALUES (4, 'Maths', 'final', '2027-01-12', '2026-12-01');
                 INSERT INTO assignment (id, course, kind, name, due_date, folder_course, folder) VALUES (9, 'Maths', 'group', 'A1', '2026-12-20', 1, 'Assignments/A1');
                 INSERT INTO play_day VALUES ('2026-12-01', 60);",
                root.display()
            ))
            .unwrap();
        }
        s.file("Year 2/sem1/Maths/Assignments/A1/Questions/q.pdf", "q");

        s.1 = Db::open(&path).unwrap();
        let now = at("2026-12-26T10:00");
        let p = s.1.place(now).unwrap();
        let old = Plan {
            start_date: "2026-09-21".into(),
            end_date: Some("2027-01-17".into()),
            breaks: vec![Break { label: "Recess".into(), start_date: "2026-11-02".into(), end_date: "2026-11-08".into(), counts_as_week: false }],
            ..Plan::default()
        };
        assert_eq!((p.sem.id, p.active, p.sem.plan.clone()), (1, Some(1), Some(old.clone())));
        assert_eq!(s.1.school_fit(&p), Some((s.0.join("XMU"), 2, 1)));
        assert_eq!((s.1.get("onboarded").as_deref(), s.1.get("theme").as_deref(), s.1.get("study_root")), (Some("1"), Some("dark"), None));

        let check = |s: &mut School| {
            let items = s.items("Year 2/sem1");
            let get = |n: &str| items.iter().find(|i| i.name == n).unwrap();
            assert!(get("lecture1.pdf").read && get("Tut1.pdf").read && !get("lecture2.pdf").read);
            assert_eq!(get("Tut1.pdf").link.as_ref().unwrap().chapters, [get("lecture2.pdf").id.unwrap()]);
            let note = items.iter().find(|i| i.typed).unwrap();
            assert_eq!((note.note_of.as_slice(), note.preview.as_deref()), ([get("lecture1.pdf").id.unwrap()].as_slice(), Some("我的笔记")));
            let root = s.dir("Year 2/sem1");
            assert_eq!(s.1.study(&root).unwrap()[0].offsets.tutorial, 1);
            let exams = s.1.exams(1).unwrap();
            assert_eq!((exams.len(), exams[0].id, exams[0].reminded_on.as_deref()), (1, Some(4), Some("2026-12-01")));
            assert_eq!(s.1.assignments(1).unwrap()[0].id, Some(9));
            assert_eq!(s.1.homework(&root, 9).unwrap().questions[0].name, "q.pdf");
            assert_eq!(s.1.play_day("2026-12-01").unwrap(), 60);
        };
        check(&mut s);

        // 确认按学年管理，再确认周数
        s.setup(&[2, 2, 2, 2], 2, 1, "2026-12-26T10:00");
        s.1.save_plan(1, Some(&Plan { weeks: Some(13), review: 1, exam: 2, end_date: None, ..old })).unwrap();
        let p = s.1.place(now).unwrap();
        assert_eq!((p.sem.label.as_str(), p.sem.dates.unwrap().last().to_string().as_str()), ("Year 2 · sem1", "2027-01-17"));
        check(&mut s);
        // 去看以前的学期，再回来
        assert!(s.read("Year 1/sem2").is_empty());
        s.tick("Year 1/sem2", "lecture1.pdf");
        check(&mut s);
        // 换到新学期以后，旧的照样都在
        let dir = s.dir("Year 2/sem2");
        s.1.add_sem(Some((2, 2)), &dir, &plan("2027-02-15"), now).unwrap();
        assert_ne!(s.place("2027-02-20T10:00").sem.id, 1);
        check(&mut s);

        // 升级前的那份还是旧版本的样子
        let copy = rusqlite::Connection::open(path.with_file_name("backups").join("before-0.16.0.db")).unwrap();
        let (version, root): (i64, String) = (
            copy.query_row("PRAGMA user_version", [], |r| r.get(0)).unwrap(),
            copy.query_row("SELECT value FROM setting WHERE key = 'study_root'", [], |r| r.get(0)).unwrap(),
        );
        assert_eq!((version, root.as_str()), (10, s.dir("Year 2/sem1").to_str().unwrap()));
        // 再打开一次不会再升级
        s.1 = Db::memory().unwrap();
        s.1 = Db::open(&path).unwrap();
        check(&mut s);
    }
}

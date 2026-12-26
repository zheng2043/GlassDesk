//! 一个学期怎么排：上课、复习、考试各几周，中间哪几周放假，放完假是哪天。只算日期，不碰数据库。
use crate::db::Exam;
use chrono::{Datelike, Days, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use serde::{Deserialize, Serialize};

type Result<T> = std::result::Result<T, String>;

const MAX_WEEKS: u32 = 40;
const MAX_EXTRA: u32 = 8;
const MAX_HOLIDAY: u32 = 30;
/// 开考这么久以后算考完，和界面上的考试提醒一致
const EXAM_HOURS: i64 = 3;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Break {
    pub label: String,
    pub start_date: String,
    pub end_date: String,
    #[serde(default)]
    pub counts_as_week: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Plan {
    pub start_date: String,
    /// 上课周，不包括复习周和考试周。从旧版本带过来、还没确认过的为空，那时看 `end_date`
    pub weeks: Option<u32>,
    #[serde(default)]
    pub review: u32,
    #[serde(default)]
    pub exam: u32,
    #[serde(default)]
    pub end_date: Option<String>,
    #[serde(default)]
    pub breaks: Vec<Break>,
    /// 不填周数，直接填从哪天到哪天。有 `teach_to` 就按日期算，开始是 `start_date`，周数一律不看
    #[serde(default)]
    pub teach_to: Option<String>,
    #[serde(default)]
    pub review_from: Option<String>,
    #[serde(default)]
    pub review_to: Option<String>,
    #[serde(default)]
    pub exam_from: Option<String>,
    #[serde(default)]
    pub exam_to: Option<String>,
    /// 假期也一样，填周数，或者填从哪天到哪天
    #[serde(default)]
    pub holiday_weeks: Option<u32>,
    #[serde(default)]
    pub holiday_from: Option<String>,
    #[serde(default)]
    pub holiday_to: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Teach,
    Review,
    Exam,
    Break,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Week {
    pub monday: NaiveDate,
    pub kind: Kind,
    /// 第几个上课周、复习周或考试周，放假的周是 0
    pub n: u32,
    pub label: String,
}

/// 每一段都包括头尾两天。
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Dates {
    pub start: NaiveDate,
    pub teach_end: NaiveDate,
    pub review: Option<Span>,
    pub exam: Option<Span>,
    pub holiday: (NaiveDate, Option<NaiveDate>),
    pub weeks: Vec<Week>,
}

pub(crate) fn day(s: &str) -> Result<NaiveDate> {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").map_err(|_| format!("日期格式不对：{s}"))
}

type Span = (NaiveDate, NaiveDate);
/// 上课、复习、考试从哪天到哪天，最后一天是哪天，和每一周是什么
struct Laid {
    teach: Span,
    review: Option<Span>,
    exam: Option<Span>,
    end: NaiveDate,
    weeks: Vec<Week>,
}

fn monday_of(d: NaiveDate) -> NaiveDate {
    d - Days::new(d.weekday().num_days_from_monday().into())
}

impl Plan {
    fn breaks(&self) -> Result<Vec<(&Break, NaiveDate, NaiveDate)>> {
        let mut out = vec![];
        for b in &self.breaks {
            let (s, e) = (day(&b.start_date)?, day(&b.end_date)?);
            if b.label.trim().is_empty() {
                return Err("假期周需要一个名称".into());
            }
            if e < s {
                return Err(format!("「{}」的结束日期早于开始日期", b.label));
            }
            out.push((b, s, e));
        }
        Ok(out)
    }

    /// 日期都是填好的，只要看看顺序对不对，再分到每一周。
    fn by_dates(&self, start: NaiveDate, teach_to: &str) -> Result<Laid> {
        let teach = (start, day(teach_to)?);
        if teach.1 <= start {
            return Err("上课的结束日期要晚于开学日期".into());
        }
        let span = |name: &str, from: &Option<String>, to: &Option<String>, after: NaiveDate| match (from, to) {
            (None, None) => Ok(None),
            (Some(a), Some(b)) => {
                let (a, b) = (day(a)?, day(b)?);
                if a <= after {
                    Err(format!("{name}要在前一段结束之后开始"))
                } else if b < a {
                    Err(format!("{name}的结束日期早于开始日期"))
                } else {
                    Ok(Some((a, b)))
                }
            }
            _ => Err(format!("{name}的开始和结束日期要一起填")),
        };
        let review = span("复习周", &self.review_from, &self.review_to, teach.1)?;
        let exam = span("考试周", &self.exam_from, &self.exam_to, review.map_or(teach.1, |r| r.1))?;
        let end = exam.or(review).unwrap_or(teach).1;
        if (end - start).num_weeks() > 120 {
            return Err("学期太长了，看看日期有没有填错".into());
        }
        let breaks = self.breaks()?;
        let (mut weeks, mut counts, mut monday) = (vec![], [0; 3], monday_of(start));
        while monday <= end {
            let off = off_week(&breaks, monday);
            // 一周里有三个工作日以上在哪一段，就算哪一段；前一段已经过完的，这周开始就算
            let begun = |s: Option<Span>| {
                let before = [Some(teach), review].into_iter().flatten().filter(|b| s.is_some_and(|s| b.1 < s.0)).map(|b| b.1).max();
                let late = before.is_some_and(|end| end < monday);
                s.is_some_and(|s| s.0 <= monday + Days::new(if late { 6 } else { 2 }))
            };
            let (i, kind, to) = match (exam, review) {
                (Some(e), _) if begun(exam) => (2, Kind::Exam, e.1),
                (_, Some(r)) if begun(review) => (1, Kind::Review, r.1),
                _ => (0, Kind::Teach, teach.1),
            };
            weeks.push(match off {
                Some(b) => Week { monday, kind: Kind::Break, n: 0, label: b.label.trim().into() },
                // 两段之间空出来的整周
                None if monday > to => Week { monday, kind: Kind::Break, n: 0, label: "没有课".into() },
                None => {
                    counts[i] += 1;
                    Week { monday, kind, n: counts[i], label: String::new() }
                }
            });
            monday = monday + Days::new(7);
        }
        Ok(Laid { teach, review, exam, end, weeks })
    }

    pub fn dates(&self) -> Result<Dates> {
        let start = day(&self.start_date)?;
        let Laid { teach, review, exam, end, weeks } = match &self.teach_to {
            Some(to) => self.by_dates(start, to)?,
            None => self.by_weeks(start)?,
        };
        if let Some((b, ..)) = self.breaks()?.iter().find(|(_, s, e)| *s < start || *e > end) {
            return Err(format!("「{}」不在学期范围内", b.label));
        }
        let from = self.holiday_from.as_deref().map(day).transpose()?.unwrap_or(end + Days::new(1));
        let to = match (&self.holiday_to, self.holiday_weeks) {
            (Some(to), _) => Some(day(to)?),
            (None, Some(n)) if n > MAX_HOLIDAY => return Err(format!("假期最多 {MAX_HOLIDAY} 周")),
            (None, Some(n)) if n > 0 => Some(from + Days::new(u64::from(n) * 7 - 1)),
            _ => None,
        };
        if from <= teach.1 {
            return Err("假期要在上课周之后开始".into());
        }
        if to.is_some_and(|to| to < from) {
            return Err("假期的结束日期早于开始日期".into());
        }
        if to.is_some_and(|to| to <= end) {
            return Err("假期要在考试周之后结束".into());
        }
        Ok(Dates { start, teach_end: teach.1, review, exam, holiday: (from, to), weeks })
    }

    fn by_weeks(&self, start: NaiveDate) -> Result<Laid> {
        let old_end = self.end_date.as_deref().map(day).transpose()?;
        let teach = match (self.weeks, old_end) {
            (Some(n), _) if (1..=MAX_WEEKS).contains(&n) => n,
            (Some(_), _) => return Err(format!("上课周数要在 1 到 {MAX_WEEKS} 之间")),
            (None, Some(end)) if end <= start => return Err("学期结束日期要晚于开始日期".into()),
            (None, Some(_)) => u32::MAX,
            (None, None) => return Err("还没填上课几周".into()),
        };
        if self.review > MAX_EXTRA || self.exam > MAX_EXTRA {
            return Err(format!("复习周和考试周最多各 {MAX_EXTRA} 周"));
        }
        let breaks = self.breaks()?;
        let mut weeks: Vec<Week> = vec![];
        let mut spans: [Option<Span>; 3] = [None; 3];
        let mut monday = monday_of(start);
        let parts = [(Kind::Teach, teach), (Kind::Review, self.review), (Kind::Exam, self.exam)];
        for (i, (kind, count)) in parts.into_iter().enumerate() {
            // 周数还没确认的旧学期只有上课这一段，到结束日期为止
            if self.weeks.is_none() && i > 0 {
                break;
            }
            let mut n = 0;
            while n < count && (self.weeks.is_some() || old_end.is_some_and(|end| monday <= end)) {
                if weeks.len() > 120 {
                    return Err("假期周太长了，看看日期有没有填错".into());
                }
                match off_week(&breaks, monday) {
                    Some(b) => weeks.push(Week { monday, kind: Kind::Break, n: 0, label: b.label.trim().into() }),
                    None => {
                        n += 1;
                        weeks.push(Week { monday, kind, n, label: String::new() });
                        let sunday = monday + Days::new(6);
                        spans[i] = Some((spans[i].map_or(monday.max(start), |s| s.0), sunday));
                    }
                }
                monday = monday + Days::new(7);
            }
        }
        let end = match (self.weeks, old_end) {
            (None, Some(end)) => end,
            _ => monday - Days::new(1),
        };
        let teach_end = if self.weeks.is_none() { end } else { spans[0].map_or(end, |s| s.1) };
        Ok(Laid { teach: (start, teach_end), review: spans[1], exam: spans[2], end, weeks })
    }
}

/// 周一到周五全部放假才算假期周，只放两三天的那一周照常计数。
fn off_week<'a>(breaks: &[(&'a Break, NaiveDate, NaiveDate)], monday: NaiveDate) -> Option<&'a Break> {
    breaks.iter().find(|(b, s, e)| !b.counts_as_week && *s <= monday && *e >= monday + Days::new(4)).map(|b| b.0)
}

impl Dates {
    /// 按安排，学期的最后一天。
    pub fn last(&self) -> NaiveDate {
        self.exam.or(self.review).map_or(self.teach_end, |s| s.1)
    }

    /// 学期真正结束的那一刻：考试周以来填过的考试全部考完；一场都没填就是考试周过完。
    /// 平时的 Quiz 和期中考完不算；排在考试周之后的考试会把学期往后留。
    pub fn ends_at(&self, exams: &[Exam]) -> NaiveDateTime {
        let begin = self.exam.map_or(self.last() + Days::new(1), |s| s.0);
        let counts = |d: NaiveDate| d >= begin && self.holiday.1.is_none_or(|to| d <= to);
        let over = |e: &Exam| {
            let date = day(&e.date).ok().filter(|d| counts(*d))?;
            let time = e.time.as_deref().and_then(|t| NaiveTime::parse_from_str(t, "%H:%M").ok());
            Some(time.map_or(midnight_after(date), |t| date.and_time(t) + Duration::hours(EXAM_HOURS)))
        };
        exams.iter().filter_map(over).max().unwrap_or(midnight_after(self.last()))
    }
}

fn midnight_after(d: NaiveDate) -> NaiveDateTime {
    (d + Days::new(1)).and_time(NaiveTime::MIN)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn long() -> Plan {
        Plan { start_date: "2026-09-21".into(), weeks: Some(14), review: 1, exam: 2, holiday_weeks: Some(4), ..Plan::default() }
    }
    fn short() -> Plan {
        Plan { start_date: "2026-04-06".into(), weeks: Some(7), review: 0, exam: 1, ..Plan::default() }
    }
    fn d(s: &str) -> NaiveDate {
        s.parse().unwrap()
    }
    fn exam(kind: &str, date: &str, time: Option<&str>) -> Exam {
        Exam { id: None, course: "A".into(), kind: kind.into(), date: date.into(), time: time.map(Into::into), location: String::new(), note: String::new(), reminded_on: None }
    }

    #[test]
    fn long_and_short_terms() {
        let t = long().dates().unwrap();
        assert_eq!((t.start, t.teach_end), (d("2026-09-21"), d("2026-12-27")));
        assert_eq!(t.review, Some((d("2026-12-28"), d("2027-01-03"))));
        assert_eq!(t.exam, Some((d("2027-01-04"), d("2027-01-17"))));
        assert_eq!(t.holiday, (d("2027-01-18"), Some(d("2027-02-14"))));
        assert_eq!((t.weeks.len(), t.last()), (17, d("2027-01-17")));
        let t = short().dates().unwrap();
        assert_eq!((t.teach_end, t.review), (d("2026-05-24"), None));
        assert_eq!(t.exam, Some((d("2026-05-25"), d("2026-05-31"))));
        assert_eq!(t.holiday, (d("2026-06-01"), None));
        // 没有考试周
        let t = Plan { exam: 0, ..short() }.dates().unwrap();
        assert_eq!((t.exam, t.last()), (None, d("2026-05-24")));
    }

    #[test]
    fn a_break_pushes_everything_back_and_keeps_the_count() {
        let rest = |label: &str, a: &str, b: &str, counts| Break { label: label.into(), start_date: a.into(), end_date: b.into(), counts_as_week: counts };
        let p = Plan { breaks: vec![rest("Recess", "2026-11-02", "2026-11-08", false)], ..long() };
        let t = p.dates().unwrap();
        assert_eq!((t.teach_end, t.last()), (d("2027-01-03"), d("2027-01-24")));
        let w = &t.weeks[6];
        assert_eq!((w.monday, w.kind, w.n, w.label.as_str()), (d("2026-11-02"), Kind::Break, 0, "Recess"));
        assert_eq!((t.weeks[5].n, t.weeks[7].n), (6, 7));
        // 算进周数的，和只放几天的，都不往后推
        for b in [rest("Recess", "2026-11-02", "2026-11-08", true), rest("Recess", "2026-11-04", "2026-11-08", false)] {
            assert_eq!(Plan { breaks: vec![b], ..long() }.dates().unwrap().last(), d("2027-01-17"));
        }
        // 假期周落在复习周和考试周之间
        let t = Plan { breaks: vec![rest("CNY", "2027-01-04", "2027-01-10", false)], ..long() }.dates().unwrap();
        assert_eq!(t.exam, Some((d("2027-01-11"), d("2027-01-24"))));
    }

    #[test]
    fn starts_midweek() {
        let t = Plan { start_date: "2026-09-23".into(), ..long() }.dates().unwrap();
        assert_eq!((t.start, t.weeks[0].monday, t.teach_end), (d("2026-09-23"), d("2026-09-21"), d("2026-12-27")));
    }

    #[test]
    fn a_term_from_the_old_version_keeps_its_end_date() {
        let p = Plan { start_date: "2026-11-16".into(), end_date: Some("2027-03-12".into()), ..Plan::default() };
        let t = p.dates().unwrap();
        assert_eq!((t.teach_end, t.last(), t.weeks.len()), (d("2027-03-12"), d("2027-03-12"), 17));
        assert_eq!((t.review, t.exam, t.holiday), (None, None, (d("2027-03-13"), None)));
        assert_eq!(t.ends_at(&[]).to_string(), "2027-03-13 00:00:00");
        // 确认周数以后就不看原来的结束日期了
        assert_eq!(Plan { weeks: Some(14), review: 1, exam: 2, ..p }.dates().unwrap().last(), d("2027-03-14"));
    }

    #[test]
    fn a_term_by_dates() {
        let some = |s: &str| Some(s.to_string());
        let p = Plan {
            start_date: "2026-09-21".into(),
            teach_to: some("2026-12-25"),
            review_from: some("2026-12-28"),
            review_to: some("2027-01-01"),
            exam_from: some("2027-01-04"),
            exam_to: some("2027-01-15"),
            holiday_weeks: Some(4),
            // 周数留着也不看
            weeks: Some(3),
            ..Plan::default()
        };
        let t = p.dates().unwrap();
        assert_eq!((t.start, t.teach_end), (d("2026-09-21"), d("2026-12-25")));
        assert_eq!((t.review, t.exam), (Some((d("2026-12-28"), d("2027-01-01"))), Some((d("2027-01-04"), d("2027-01-15")))));
        assert_eq!(t.holiday, (d("2027-01-16"), Some(d("2027-02-12"))));
        assert_eq!(t.ends_at(&[]).to_string(), "2027-01-16 00:00:00");
        // 每一周和按周数填的一样
        assert_eq!(t.weeks, long().dates().unwrap().weeks);
        // 中间的假期周不往后推，周数照样跳过它
        let off = Break { label: "Recess".into(), start_date: "2026-11-02".into(), end_date: "2026-11-08".into(), counts_as_week: false };
        let t = Plan { breaks: vec![off], ..p.clone() }.dates().unwrap();
        assert_eq!((t.last(), t.weeks[6].kind, t.weeks[7].n), (d("2027-01-15"), Kind::Break, 7));
        // 没有复习周；考试从周四开始，那一周前面还在上课的算上课，没有课的算考试
        for (teach_to, kind, n, next) in [("2026-12-30", Kind::Teach, 15, 1), ("2026-12-25", Kind::Exam, 1, 2)] {
            let t = Plan { teach_to: some(teach_to), review_from: None, review_to: None, exam_from: some("2026-12-31"), ..p.clone() }.dates().unwrap();
            assert_eq!((t.review, t.weeks[14].kind, t.weeks[14].n, t.weeks[15].kind, t.weeks[15].n), (None, kind, n, Kind::Exam, next));
        }
        let t = Plan { review_from: None, review_to: None, ..p.clone() }.dates().unwrap();
        assert_eq!((t.weeks[14].kind, t.weeks[14].label.as_str(), t.weeks[15].n), (Kind::Break, "没有课", 1));
        // 只有上课
        let bare = Plan { review_from: None, review_to: None, exam_from: None, exam_to: None, ..p.clone() };
        assert_eq!(bare.dates().unwrap().last(), d("2026-12-25"));
        for bad in [
            Plan { teach_to: some("2026-09-21"), ..p.clone() },
            Plan { review_to: None, ..p.clone() },
            Plan { review_from: some("2026-12-25"), ..p.clone() },
            Plan { exam_from: some("2027-01-01"), ..p.clone() },
            Plan { exam_to: some("2027-01-03"), ..p.clone() },
            Plan { exam_to: some("2036-01-03"), ..p.clone() },
        ] {
            assert!(bad.dates().is_err(), "{bad:?}");
        }
    }

    #[test]
    fn holiday_by_dates() {
        let p = |from: &str, to: &str| Plan { holiday_weeks: None, holiday_from: Some(from.into()), holiday_to: Some(to.into()), ..long() }.dates();
        assert_eq!(p("2027-01-16", "2027-02-21").unwrap().holiday, (d("2027-01-16"), Some(d("2027-02-21"))));
        assert!(p("2027-02-21", "2027-02-20").is_err());
        assert!(p("2026-12-01", "2027-02-20").is_err());
        assert!(p("2027-01-10", "2027-01-12").is_err());
    }

    #[test]
    fn refuses_what_makes_no_sense() {
        for p in [
            Plan { weeks: Some(0), ..long() },
            Plan { weeks: Some(41), ..long() },
            Plan { weeks: None, ..long() },
            Plan { review: 9, ..long() },
            Plan { holiday_weeks: Some(99), ..long() },
            Plan { start_date: "2027-13-40".into(), ..long() },
            Plan { weeks: None, end_date: Some("2026-09-21".into()), ..long() },
            Plan { breaks: vec![Break { label: "x".into(), start_date: "2027-05-01".into(), end_date: "2027-05-09".into(), counts_as_week: false }], ..long() },
            Plan { breaks: vec![Break { label: " ".into(), start_date: "2026-11-02".into(), end_date: "2026-11-08".into(), counts_as_week: false }], ..long() },
            Plan { breaks: vec![Break { label: "x".into(), start_date: "2026-11-02".into(), end_date: "2036-11-08".into(), counts_as_week: false }], ..long() },
        ] {
            assert!(p.dates().is_err(), "{p:?}");
        }
    }

    #[test]
    fn the_term_ends_after_the_last_exam_or_the_exam_weeks() {
        let t = long().dates().unwrap();
        let ends = |exams: &[Exam]| t.ends_at(exams).to_string();
        // 一场都没填，或者填的都在考试周之前
        assert_eq!(ends(&[]), "2027-01-18 00:00:00");
        assert_eq!(ends(&[exam("quiz", "2026-10-10", None), exam("midterm", "2027-01-03", None)]), "2027-01-18 00:00:00");
        // 考试周里最后一场考完
        let mid = exam("midterm", "2026-11-10", Some("10:00"));
        assert_eq!(ends(&[mid.clone(), exam("final", "2027-01-05", None), exam("final", "2027-01-12", Some("14:00"))]), "2027-01-12 17:00:00");
        assert_eq!(ends(&[exam("final", "2027-01-04", None)]), "2027-01-05 00:00:00");
        // 考试周之后还有一场
        assert_eq!(ends(&[exam("final", "2027-01-12", None), exam("final", "2027-01-20", Some("22:30"))]), "2027-01-21 01:30:00");
        // 假期都过完以后的，不是这个学期的
        assert_eq!(ends(&[exam("test", "2027-06-01", None)]), "2027-01-18 00:00:00");
        // 没有考试周的学期
        let t = Plan { exam: 0, ..short() }.dates().unwrap();
        assert_eq!(t.ends_at(&[exam("final", "2026-05-20", None)]).to_string(), "2026-05-25 00:00:00");
        assert_eq!(t.ends_at(&[exam("final", "2026-05-26", None)]).to_string(), "2026-05-27 00:00:00");
    }
}

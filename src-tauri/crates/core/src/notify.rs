//! 考试、作业和其他提醒该在什么时候弹 Windows 通知、写什么。只算时间，不碰系统接口。
use crate::db::{Assignment, Exam, Memo};
use chrono::{Datelike, Duration, NaiveDate, NaiveDateTime, NaiveTime};
use std::collections::HashSet;

/// Windows 自己会弹的，晚这么久以内都不算错过
const LATE_MINUTES: i64 = 5;
/// 按天提醒的都在早上这个钟点弹
const MORNING: u32 = 9;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stage {
    Days(i64),
    Hours(i64),
}

/// `7d,1d,2h`，写错的忽略。
fn stages(s: &str) -> Vec<(&str, Stage)> {
    s.split(',')
        .filter_map(|p| {
            let n = p.get(..p.len().checked_sub(1)?)?.parse().ok()?;
            Some((p, if p.ends_with('d') { Stage::Days(n) } else if p.ends_with('h') { Stage::Hours(n) } else { return None }))
        })
        .collect()
}

pub const EXAM_STAGES: &str = "7d,1d,2h";
pub const ASSIGNMENT_STAGES: &str = "7d,1d";
pub const MEMO_STAGES: &str = "1d,2h";

#[derive(Debug, Clone, PartialEq)]
pub struct Reminder {
    /// 改了日期就变，这样新日期会重新提醒
    pub key: String,
    /// 同一条通知在 Windows 里的名字
    pub tag: String,
    pub at: NaiveDateTime,
    pub event: NaiveDateTime,
    pub title: String,
    /// 点通知后打开哪一页
    pub page: &'static str,
    has_time: bool,
    tail: String,
}

impl Reminder {
    /// 在 `now` 弹出时的正文。
    pub fn body(&self, now: NaiveDateTime) -> String {
        let days = (self.event.date() - now.date()).num_days();
        let time = if self.has_time { format!(" {}", self.event.format("%H:%M")) } else { String::new() };
        let when = match days {
            1 => format!("明天{time}"),
            0 if self.has_time => {
                let left = (self.event - now).num_minutes();
                if left >= 60 { format!("还有 {} 小时，今天{time}", (left + 30) / 60) } else { format!("还有 {left} 分钟，今天{time}") }
            }
            0 => "今天".into(),
            _ => {
                let week = ["一", "二", "三", "四", "五", "六", "日"][self.event.weekday().num_days_from_monday() as usize];
                format!("还有 {days} 天，{}/{} 周{week}{time}", self.event.month(), self.event.day())
            }
        };
        format!("{when}{}", self.tail)
    }
}

fn moment(date: &str, time: Option<&str>) -> Option<(NaiveDateTime, bool)> {
    let date: NaiveDate = date.parse().ok()?;
    match time.and_then(|t| NaiveTime::parse_from_str(t, "%H:%M").ok()) {
        Some(t) => Some((date.and_time(t), true)),
        None => Some((date.and_hms_opt(23, 59, 0)?, false)),
    }
}

/// 所有的提醒，包括时间已经过去的，按时间排好。`rules` 依次是考试、作业、其他提醒提前多久。
/// 学期在 `until` 结束，之后不再为没交的作业打扰。
pub fn plan(exams: &[Exam], assignments: &[Assignment], memos: &[Memo], rules: [&str; 3], until: Option<NaiveDateTime>) -> Vec<Reminder> {
    let [exam_stages, assignment_stages, memo_stages] = rules;
    let mut out = vec![];
    let mut add = |page: &'static str, id: i64, (event, has_time): (NaiveDateTime, bool), rules: &str, title: String, tail: String| {
        for (name, stage) in stages(rules) {
            let at = match stage {
                Stage::Days(n) => (event.date() - Duration::days(n)).and_hms_opt(MORNING, 0, 0).unwrap(),
                // 没写时间的，不知道几小时前是什么时候
                Stage::Hours(_) if page != "assignments" && !has_time => continue,
                Stage::Hours(n) => event - Duration::hours(n),
            };
            out.push(Reminder {
                key: format!("{page}:{id}:{name}:{event}"),
                tag: format!("{page}-{id}-{name}"),
                at,
                event,
                title: title.clone(),
                page,
                has_time,
                tail: tail.clone(),
            });
        }
    };
    for e in exams {
        let (Some(id), Some(when)) = (e.id, moment(&e.date, e.time.as_deref())) else { continue };
        let kind = match e.kind.as_str() {
            "quiz" => "Quiz",
            "test" => "Test",
            "midterm" => "Midterm",
            _ => "Final",
        };
        let place = if e.location.is_empty() { String::new() } else { format!(" · {}", e.location) };
        add("exams", id, when, exam_stages, format!("{} {kind}", e.course), place);
    }
    for a in assignments.iter().filter(|a| !a.submitted) {
        let Some(date) = &a.due_date else { continue };
        let (Some(id), Some(when)) = (a.id, moment(date, a.due_time.as_deref())) else { continue };
        let name = if a.name.is_empty() { "作业" } else { &a.name };
        add("assignments", id, when, assignment_stages, format!("{} {name}", a.course), " 截止".into());
    }
    for m in memos {
        let (Some(id), Some(when)) = (m.id, moment(&m.date, m.time.as_deref())) else { continue };
        add("memos", id, when, memo_stages, m.title.clone(), String::new());
    }
    out.retain(|r| r.page != "assignments" || until.is_none_or(|t| r.at < t));
    out.sort_by_key(|r| r.at);
    out
}

/// 电脑关着或睡着时错过、现在还来得及的。同一件事只补最近的一条。
pub fn missed<'a>(plan: &'a [Reminder], done: &HashSet<String>, now: NaiveDateTime) -> Vec<&'a Reminder> {
    let past = |r: &&Reminder| r.at <= now && r.event > now && !done.contains(&r.key);
    let mut out: Vec<&Reminder> = vec![];
    for r in plan.iter().filter(past) {
        out.retain(|o| (o.page, o.event, &o.title) != (r.page, r.event, &r.title));
        out.push(r);
    }
    out.retain(|r| now - r.at > Duration::minutes(LATE_MINUTES));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exam(id: i64, date: &str, time: Option<&str>) -> Exam {
        Exam {
            id: Some(id),
            course: "数据结构".into(),
            kind: "quiz".into(),
            date: date.into(),
            time: time.map(Into::into),
            location: "LT 3".into(),
            note: String::new(),
            reminded_on: None,
        }
    }
    fn homework(id: i64, date: Option<&str>, time: Option<&str>, submitted: bool) -> Assignment {
        Assignment {
            id: Some(id),
            course: "概率论".into(),
            name: "A2".into(),
            due_date: date.map(Into::into),
            due_time: time.map(Into::into),
            kind: "group".into(),
            note: String::new(),
            submitted,
        }
    }
    fn at(s: &str) -> NaiveDateTime {
        s.parse().unwrap()
    }

    #[test]
    fn plans_each_stage_and_words_it_for_that_moment() {
        let plan = plan(&[exam(1, "2027-01-12", Some("10:00"))], &[], &[], [EXAM_STAGES, "", ""], None);
        let said: Vec<_> = plan.iter().map(|r| (r.at.to_string(), r.body(r.at))).collect();
        assert_eq!(said[0], ("2027-01-05 09:00:00".into(), "还有 7 天，1/12 周二 10:00 · LT 3".into()));
        assert_eq!(said[1], ("2027-01-11 09:00:00".into(), "明天 10:00 · LT 3".into()));
        assert_eq!(said[2], ("2027-01-12 08:00:00".into(), "还有 2 小时，今天 10:00 · LT 3".into()));
        assert_eq!(plan[0].title, "数据结构 Quiz");
        assert_eq!(plan[2].body(at("2027-01-12T09:30:00")), "还有 30 分钟，今天 10:00 · LT 3");
    }

    #[test]
    fn leaves_out_what_cannot_be_timed() {
        // 没写时间的考试没有「2 小时前」，没填日期和已提交的作业不提醒
        let all = [homework(1, None, None, false), homework(2, Some("2027-01-12"), None, true), homework(3, Some("2027-01-12"), None, false)];
        let plan = plan(&[exam(1, "2027-01-12", None)], &all, &[], [EXAM_STAGES, "1d,2h,坏的,d", ""], None);
        let said: Vec<_> = plan.iter().map(|r| (r.tag.as_str(), r.body(r.at))).collect();
        assert_eq!(
            said,
            [
                ("exams-1-7d", "还有 7 天，1/12 周二 · LT 3".to_string()),
                ("exams-1-1d", "明天 · LT 3".into()),
                ("assignments-3-1d", "明天 截止".into()),
                ("assignments-3-2h", "今天 截止".into()),
            ]
        );
    }

    #[test]
    fn other_things_are_said_plainly() {
        let memo = |id, date: &str, time: Option<&str>| Memo { id: Some(id), title: "交学费".into(), date: date.into(), time: time.map(Into::into) };
        let plan = plan(&[], &[], &[memo(1, "2027-01-05", Some("17:00")), memo(2, "2027-01-06", None)], ["", "", MEMO_STAGES], Some(at("2026-12-01T00:00:00")));
        let said: Vec<_> = plan.iter().map(|r| (r.tag.as_str(), r.at, r.title.as_str(), r.body(r.at))).collect();
        assert_eq!(
            said,
            [
                ("memos-1-1d", at("2027-01-04T09:00:00"), "交学费", "明天 17:00".to_string()),
                ("memos-2-1d", at("2027-01-05T09:00:00"), "交学费", "明天".to_string()),
                ("memos-1-2h", at("2027-01-05T15:00:00"), "交学费", "还有 2 小时，今天 17:00".to_string()),
            ]
        );
    }

    #[test]
    fn stops_with_the_term() {
        let all = [homework(3, Some("2027-01-20"), None, false)];
        let tags = |until: &str| plan(&[exam(1, "2027-01-20", None)], &all, &[], ["1d", "7d,1d", ""], Some(at(until))).iter().map(|r| r.tag.clone()).collect::<Vec<_>>();
        assert_eq!(tags("2027-01-18T00:00:00"), ["assignments-3-7d", "exams-1-1d"]);
        assert_eq!(tags("2027-01-13T09:00:00"), ["exams-1-1d"]);
    }

    #[test]
    fn makes_up_only_the_latest_missed_one() {
        let all = [exam(1, "2027-01-12", Some("10:00")), exam(2, "2027-01-20", Some("10:00"))];
        let plan = plan(&all, &[], &[], [EXAM_STAGES, "", ""], None);
        let mut done = HashSet::new();
        let tags = |now: &str, done: &HashSet<String>| missed(&plan, done, at(now)).iter().map(|r| r.tag.clone()).collect::<Vec<_>>();
        assert_eq!(tags("2027-01-11T12:00:00", &done), ["exams-1-1d"]);
        // 刚到点的由 Windows 弹
        assert!(tags("2027-01-11T09:03:00", &done).is_empty());
        // 考完的不补
        assert!(tags("2027-01-12T10:00:00", &done).is_empty());
        done.extend(plan.iter().map(|r| r.key.clone()));
        assert!(tags("2027-01-11T12:00:00", &done).is_empty());
        // 改了日期，重新提醒
        let moved = super::plan(&[exam(1, "2027-01-13", Some("10:00"))], &[], &[], [EXAM_STAGES, "", ""], None);
        assert_eq!(missed(&moved, &done, at("2027-01-12T12:00:00")).len(), 1);
    }
}

//! 切回桌面时要不要弹气泡、提醒哪一场考试。只看时间，不碰窗口。
use crate::db::Exam;
use chrono::{Duration, NaiveDate, NaiveDateTime, NaiveTime};

/// 考前这么多天开始提醒
const DAYS_AHEAD: i64 = 7;
/// 两个气泡之间至少隔这么久，免得一直打扰
const QUIET_MINUTES: i64 = 30;

/// 每场考试一天最多提醒一次，最近的先提醒。`last` 是上一个气泡出现的时间。
pub fn pick(exams: &[Exam], now: NaiveDateTime, last: Option<NaiveDateTime>) -> Option<&Exam> {
    if last.is_some_and(|t| t <= now && now - t < Duration::minutes(QUIET_MINUTES)) {
        return None;
    }
    let today = now.date();
    let when = |e: &Exam| {
        let date: NaiveDate = e.date.parse().ok()?;
        let time = e.time.as_deref().and_then(|t| NaiveTime::parse_from_str(t, "%H:%M").ok());
        Some((date, time))
    };
    exams
        .iter()
        .filter(|e| e.reminded_on.as_deref() != Some(today.to_string().as_str()))
        .filter_map(|e| when(e).map(|w| (w, e)))
        // 已经开考的不再提醒
        .filter(|((date, time), _)| {
            let days = (*date - today).num_days();
            (0..=DAYS_AHEAD).contains(&days) && (days > 0 || time.is_none_or(|t| t > now.time()))
        })
        .min_by_key(|((date, time), _)| (*date, time.is_none(), *time))
        .map(|(_, e)| e)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exam(id: i64, date: &str, time: Option<&str>, reminded: Option<&str>) -> Exam {
        Exam {
            id: Some(id),
            course: "A".into(),
            kind: "quiz".into(),
            date: date.into(),
            time: time.map(Into::into),
            location: String::new(),
            note: String::new(),
            reminded_on: reminded.map(Into::into),
        }
    }
    fn at(s: &str) -> NaiveDateTime {
        s.parse().unwrap()
    }
    fn picked(exams: &[Exam], now: &str, last: Option<&str>) -> Option<i64> {
        pick(exams, at(now), last.map(at)).and_then(|e| e.id)
    }

    #[test]
    fn nearest_first_then_the_next_one() {
        let mut all = [exam(1, "2027-01-08", None, None), exam(2, "2027-01-04", Some("09:00"), None), exam(3, "2027-01-20", None, None)];
        assert_eq!(picked(&all, "2027-01-02T10:00:00", None), Some(2));
        all[1].reminded_on = Some("2027-01-02".into());
        assert_eq!(picked(&all, "2027-01-02T11:00:00", None), Some(1));
        all[0].reminded_on = Some("2027-01-02".into());
        assert_eq!(picked(&all, "2027-01-02T12:00:00", None), None);
        // 第二天又可以提醒
        assert_eq!(picked(&all, "2027-01-03T08:00:00", None), Some(2));
    }

    #[test]
    fn keeps_quiet_between_bubbles_and_after_the_exam_starts() {
        let all = [exam(1, "2027-01-02", Some("09:00"), None)];
        assert_eq!(picked(&all, "2027-01-02T08:00:00", Some("2027-01-02T07:45:00")), None);
        assert_eq!(picked(&all, "2027-01-02T08:20:00", Some("2027-01-02T07:45:00")), Some(1));
        assert_eq!(picked(&all, "2027-01-02T09:00:00", None), None);
        // 时钟被往回调，不会因此一直沉默
        assert_eq!(picked(&all, "2027-01-02T08:00:00", Some("2027-01-05T07:45:00")), Some(1));
        assert_eq!(picked(&all, "2026-12-25T08:00:00", None), None);
        assert_eq!(picked(&all, "2026-12-26T08:00:00", None), Some(1));
        // 没写时间的，当天整天都算
        assert_eq!(picked(&[exam(4, "2027-01-02", None, None)], "2027-01-02T20:00:00", None), Some(4));
    }
}

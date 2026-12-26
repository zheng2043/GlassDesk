//! 哪个 Tutorial 或 Lab 对应哪几份课件。只在同一门课里配，因为不同课程的文件名会一样。
//! 有把握的直接配上，没把握的只给建议，你手动选过的永远优先。
use crate::{
    names::{folder_span, Axis, Role},
    study::{Item, Offsets},
};
use serde::Serialize;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum How {
    Auto,
    /// 你选的。`chapters` 为空表示不对应课件，直接进待办
    Manual,
    /// 没把握，等你确认
    Guess,
    /// 配不上
    None,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Link {
    pub how: How,
    pub chapters: Vec<i64>,
}

/// 存在数据库里的一条决定。
pub struct Decision {
    pub chapter: Option<i64>,
    pub yes: bool,
}

struct Chapter {
    id: i64,
    folder: String,
    axis: Axis,
    from: u32,
    to: u32,
}

fn is_practice(i: &Item) -> bool {
    matches!(i.role, Role::Tutorial | Role::Lab)
}

pub fn link_all(items: &mut [Item], decisions: &HashMap<i64, Vec<Decision>>, offsets: Offsets) {
    let all: Vec<i64> = items.iter().filter(|i| i.role == Role::Chapter).filter_map(|i| i.id).collect();
    let chapters: Vec<Chapter> = items
        .iter()
        .filter(|i| i.role == Role::Chapter)
        .filter_map(|i| {
            let s = i.span?;
            Some(Chapter { id: i.id?, folder: i.folder.clone(), axis: s.axis, from: s.from, to: s.to })
        })
        .collect();
    let picked = |p: &Item| -> Vec<i64> {
        let mine = p.id.and_then(|id| decisions.get(&id)).map_or(&[][..], |d| d);
        mine.iter().filter(|d| d.yes).filter_map(|d| d.chapter).filter(|c| all.contains(c)).collect()
    };
    // 同一类里你已经确认过两次、又没有否认过，剩下的就不再一个个问
    let trusted = |role: Role| {
        let (mut yes, mut no) = (0, 0);
        for p in items.iter().filter(|i| i.role == role) {
            let Some(d) = p.id.and_then(|id| decisions.get(&id)) else { continue };
            let (How::Guess, mut found) = guess(p, &chapters, offsets.of(role)) else { continue };
            let mut mine = picked(p);
            (mine.sort(), found.sort());
            if mine == found && !mine.is_empty() { yes += 1 } else if !d.is_empty() { no += 1 }
        }
        yes >= 2 && no == 0
    };
    let sure = (trusted(Role::Tutorial), trusted(Role::Lab));
    for p in items.iter_mut().filter(|i| is_practice(i)) {
        let mine = p.id.and_then(|id| decisions.get(&id)).map_or(&[][..], |d| d);
        let chosen = picked(p);
        let loose = mine.iter().any(|d| d.yes && d.chapter.is_none());
        p.link = Some(if loose || !chosen.is_empty() {
            Link { how: How::Manual, chapters: chosen }
        } else {
            let (mut how, mut found) = guess(p, &chapters, offsets.of(p.role));
            if how == How::Guess && if p.role == Role::Lab { sure.1 } else { sure.0 } {
                how = How::Auto;
            }
            found.retain(|c| !mine.iter().any(|d| !d.yes && d.chapter == Some(*c)));
            Link { how: if found.is_empty() { How::None } else { how }, chapters: found }
        });
    }
}

fn guess(p: &Item, chapters: &[Chapter], offset: i32) -> (How, Vec<i64>) {
    // 同在 Week 3 文件夹里，就是一起的
    if folder_span(&p.folder).is_some() {
        let same: Vec<i64> = chapters.iter().filter(|c| c.folder == p.folder).map(|c| c.id).collect();
        if !same.is_empty() {
            return (How::Auto, same);
        }
    }
    let Some(s) = p.span else { return (How::None, vec![]) };
    let has = |axis| chapters.iter().any(|c| c.axis == axis);
    // 只有自己的序号时，跟着这门课的课件走：叫 lecture 就按章，叫 week 就按周
    let (axis, by, how) = match s.axis {
        Axis::Chapter if has(Axis::Chapter) => (Axis::Chapter, 0, How::Auto),
        Axis::Chapter => (Axis::Week, 0, How::Guess),
        Axis::Week if has(Axis::Week) => (Axis::Week, 0, How::Auto),
        Axis::Week => (Axis::Chapter, 0, How::Guess),
        Axis::Own | Axis::Bare => {
            let axis = [Axis::Chapter, Axis::Week].into_iter().find(|a| has(*a));
            let sure = axis.is_some() && s.axis == Axis::Own;
            (axis.unwrap_or(Axis::Bare), offset, if sure { How::Auto } else { How::Guess })
        }
    };
    let mut found = vec![];
    for n in s.from as i32 + by..=s.to as i32 + by {
        let on = |c: &&Chapter| c.axis == axis;
        // 有正好从 n 开始的就用它；没有再看 Ch4-5 这种跨几章的
        let mut hits: Vec<i64> = chapters.iter().filter(on).filter(|c| c.from as i32 == n).map(|c| c.id).collect();
        if hits.is_empty() {
            hits = chapters.iter().filter(on).filter(|c| (c.from as i32..=c.to as i32).contains(&n)).map(|c| c.id).collect();
        }
        found.extend(hits.into_iter().filter(|id| !found.contains(id)).collect::<Vec<_>>());
    }
    (how, found)
}

/// 你手动配的里，有两个以上都错开同样多，而且和现在的设置不同。
pub fn offer(items: &[Item], offsets: Offsets) -> Option<(Role, i32)> {
    let number = |id: i64| items.iter().find(|i| i.id == Some(id)).and_then(|i| i.span).map(|s| s.from as i32);
    [Role::Tutorial, Role::Lab].into_iter().find_map(|role| {
        let mut count: HashMap<i32, usize> = HashMap::new();
        for p in items.iter().filter(|i| i.role == role) {
            let (Some(s), Some(Link { how: How::Manual, chapters })) = (p.span, &p.link) else { continue };
            let own = matches!(s.axis, Axis::Own | Axis::Bare);
            if let (true, [one]) = (own, &chapters[..]) {
                if let Some(n) = number(*one) {
                    *count.entry(n - s.from as i32).or_default() += 1;
                }
            }
        }
        let (by, n) = count.into_iter().max_by_key(|(by, n)| (*n, -by.abs()))?;
        (n >= 2 && by != offsets.of(role)).then_some((role, by))
    })
}

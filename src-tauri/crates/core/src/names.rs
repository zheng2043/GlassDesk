//! 从文件名和文件夹名里看出它是什么、第几章。老师起的名字常常只有 `lecture3` 或 `week3`，
//! 不同课程会重名，所以这里只回答「是什么、第几」，属于哪门课由所在的文件夹决定。
use serde::{Deserialize, Serialize};
use std::cmp::Ordering;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    /// 学习用的课件
    Chapter,
    Tutorial,
    Lab,
    Assignment,
    /// 用户自己的笔记
    Note,
    /// 其他资料，单独折叠
    Extra,
}

impl Role {
    /// 新建课程时用的文件夹名
    pub fn folder(self) -> &'static str {
        match self {
            Role::Chapter => "Lectures",
            Role::Tutorial => "Tutorials",
            Role::Lab => "Labs",
            Role::Assignment => "Assignments",
            Role::Note => "Notes",
            Role::Extra => "Reference",
        }
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Role::Chapter => "chapter",
            Role::Tutorial => "tutorial",
            Role::Lab => "lab",
            Role::Assignment => "assignment",
            Role::Note => "note",
            Role::Extra => "extra",
        }
    }
    pub fn parse(s: &str) -> Option<Role> {
        [Role::Chapter, Role::Tutorial, Role::Lab, Role::Assignment, Role::Note, Role::Extra].into_iter().find(|r| r.as_str() == s)
    }
}

const WORDS: &[(Role, &[&str], &[&str])] = &[
    (Role::Chapter, &["lecture", "lectures", "lec", "slide", "slides", "chapter", "chapters", "ch"], &["课件", "讲义"]),
    (Role::Tutorial, &["tutorial", "tutorials", "tut", "tuts", "exercise", "exercises"], &["习题", "练习"]),
    (Role::Lab, &["lab", "labs", "practical", "practicals", "prac"], &["实验"]),
    (Role::Assignment, &["assignment", "assignments", "ass", "asg", "homework", "hw", "coursework"], &["作业"]),
    (Role::Extra, &["reference", "references", "syllabus", "outline", "textbook", "reading", "readings"], &["参考", "大纲", "教材"]),
];
/// 后面跟着数字时，这个数字就是编号。类型词里的也算，见 `axis_of`
const WEEK: &[&str] = &["week", "weeks", "wk", "w"];
const CHAPTER: &[&str] = &["l", "topic", "unit", "module", "part", "session"];
const OWN: &[&str] = &["t", "a"];

/// 编号说的是什么。`Tut3` 的 3 只是它自己的序号，不一定是第 3 章。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Axis {
    Chapter,
    Week,
    Own,
    /// 只有一个光秃秃的数字
    Bare,
}

/// 编号，`Ch4-5` 是 4 到 5。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub axis: Axis,
    pub from: u32,
    pub to: u32,
}

fn axis_of(word: &str) -> Option<Axis> {
    if WEEK.contains(&word) {
        return Some(Axis::Week);
    }
    if CHAPTER.contains(&word) {
        return Some(Axis::Chapter);
    }
    if OWN.contains(&word) {
        return Some(Axis::Own);
    }
    let role = WORDS.iter().find(|(_, words, _)| words.contains(&word)).map(|(role, ..)| *role)?;
    Some(if role == Role::Chapter { Axis::Chapter } else { Axis::Own })
}

/// 拆成小写单词和数字，附带位置：`CS2040_Lec05` → cs, 2040, lec, 05。
fn tokens(name: &str) -> Vec<(usize, String)> {
    let mut out: Vec<(usize, String)> = vec![];
    let mut last = ' ';
    for (i, c) in name.char_indices() {
        if c.is_ascii_alphanumeric() {
            let joins = last.is_ascii_alphanumeric()
                && last.is_ascii_digit() == c.is_ascii_digit()
                && !(last.is_ascii_lowercase() && c.is_ascii_uppercase());
            if joins {
                out.last_mut().unwrap().1.push(c.to_ascii_lowercase());
            } else {
                out.push((i, c.to_ascii_lowercase().to_string()));
            }
        }
        last = c;
    }
    out
}

/// 名字里最先出现的类型词。看不出来时返回空。
pub fn role_of(name: &str) -> Option<Role> {
    let tokens = tokens(name);
    WORDS
        .iter()
        .filter_map(|(role, words, chinese)| {
            let word = tokens.iter().find(|(_, t)| words.contains(&t.as_str())).map(|(i, _)| *i);
            let han = chinese.iter().filter_map(|w| name.find(w)).min();
            word.into_iter().chain(han).min().map(|at| (at, *role))
        })
        .min_by_key(|(at, _)| *at)
        .map(|(_, role)| role)
}

/// 文件夹是哪一类。只有整个名字就是「笔记」的才算用户的笔记，`Lecture notes` 仍是课件。
pub fn folder_role(name: &str) -> Option<Role> {
    let words: Vec<String> = tokens(name).into_iter().map(|(_, t)| t).collect();
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    let notes = matches!(words[..], ["notes" | "note"] | ["my", "notes" | "note"]) || ["笔记", "我的笔记"].contains(&name.trim_matches(['-', ' ']));
    if notes { Some(Role::Note) } else { role_of(name) }
}

fn chinese_number(s: &str) -> Option<u32> {
    let digit = |c: char| "零一二三四五六七八九".chars().position(|d| d == c).map(|n| n as u32);
    match s.split_once('十') {
        Some((tens, ones)) => {
            let tens = if tens.is_empty() { 1 } else { digit(tens.chars().next()?)? };
            let ones = if ones.is_empty() { 0 } else { digit(ones.chars().next()?)? };
            Some(tens * 10 + ones)
        }
        None => digit(s.chars().next()?),
    }
}

/// 第几章、第几周或第几次。
pub fn span(name: &str) -> Option<Span> {
    // 第三章、第 12 周
    if let Some((_, rest)) = name.split_once('第') {
        let rest: String = rest.chars().filter(|c| !c.is_whitespace()).collect();
        if let Some(at) = rest.find(|c| "章周讲课次节".contains(c)) {
            let inner = &rest[..at];
            let n = (inner.chars().count() <= 3).then(|| inner.parse().ok().or_else(|| chinese_number(inner))).flatten();
            if let Some(n) = n {
                let axis = match rest[at..].chars().next() {
                    Some('周') => Axis::Week,
                    Some('次') => Axis::Own,
                    _ => Axis::Chapter,
                };
                return Some(Span { axis, from: n, to: n });
            }
        }
    }
    let t = tokens(name);
    let digits = |s: &str| s.parse::<u32>().ok().filter(|n| *n < 100);
    for i in 1..t.len() {
        let (Some(axis), Some(from)) = (axis_of(&t[i - 1].1), digits(&t[i].1)) else { continue };
        let end = t[i].0 + t[i].1.len();
        let to = t.get(i + 1).filter(|(at, _)| ["-", "–", "~", " - "].contains(&&name[end..*at])).and_then(|(_, s)| digits(s));
        return Some(Span { axis, from, to: to.filter(|n| *n > from && *n <= from + 10).unwrap_or(from) });
    }
    // 03 Sorting.pdf，或整个名字只有一个数字
    let mut all = t.iter().filter(|(_, s)| s.as_bytes()[0].is_ascii_digit());
    let first = all.next()?;
    let n = (first.0 == 0 || all.next().is_none()).then(|| digits(&first.1)).flatten()?;
    Some(Span { axis: Axis::Bare, from: n, to: n })
}

/// `Week 3`、`Lab 2`、`03 Sorting` 这样按次分的文件夹。`1. Lectures` 里的 1 只是排序用的，不算。
pub fn folder_span(name: &str) -> Option<Span> {
    let leading = name.starts_with(|c: char| c.is_ascii_digit());
    span(name).filter(|s| s.axis != Axis::Bare || (leading && role_of(name).is_none()))
}

/// 按人的习惯比较：lecture2 在 lecture10 前面。
pub fn natural(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (a.chars().peekable(), b.chars().peekable());
    let run = |it: &mut std::iter::Peekable<std::str::Chars>| {
        let mut s = String::new();
        while let Some(c) = it.next_if(char::is_ascii_digit) {
            s.push(c);
        }
        let s = s.trim_start_matches('0').to_string();
        (s.len(), s)
    };
    loop {
        match (a.peek().copied(), b.peek().copied()) {
            (None, None) => return Ordering::Equal,
            (None, _) => return Ordering::Less,
            (_, None) => return Ordering::Greater,
            (Some(x), Some(y)) if x.is_ascii_digit() && y.is_ascii_digit() => match run(&mut a).cmp(&run(&mut b)) {
                Ordering::Equal => {}
                other => return other,
            },
            (Some(x), Some(y)) => match x.to_lowercase().cmp(y.to_lowercase()) {
                Ordering::Equal => {
                    a.next();
                    b.next();
                }
                other => return other,
            },
        }
    }
}

/// 能不能当 Windows 文件夹名。不能时说明原因。
pub fn check_folder_name(name: &str) -> Result<(), String> {
    check_name(name, "课程名")
}

/// `what` 是这个名字叫什么，写在原因里。
pub fn check_name(name: &str, what: &str) -> Result<(), String> {
    if name.is_empty() {
        return Err(format!("请填写{what}"));
    }
    if let Some(c) = name.chars().find(|c| r#"\/:*?"<>|"#.contains(*c) || c.is_control()) {
        return Err(format!("{what}里不能有 {c}"));
    }
    let stem = name.split('.').next().unwrap_or_default().trim_end().to_ascii_uppercase();
    let numbered = |p: &str| stem.strip_prefix(p).is_some_and(|n| n.len() == 1 && n.as_bytes()[0].is_ascii_digit());
    if ["CON", "PRN", "AUX", "NUL"].contains(&stem.as_str()) || numbered("COM") || numbered("LPT") {
        return Err("这个名字被 Windows 保留，请换一个".into());
    }
    if name.ends_with('.') || name.starts_with('.') {
        return Err(format!("{what}不能以句点开头或结尾"));
    }
    if name.chars().count() > 80 {
        return Err(format!("{what}太长了"));
    }
    Ok(())
}

/// 换掉 Windows 文件名里不允许的字符；换完还是不能用，就用 `other`。
pub fn safe_name(name: &str, other: &str) -> String {
    let clean: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) || c.is_control() { '-' } else { c }).take(80).collect();
    let clean = clean.trim_matches(|c: char| c == '.' || c.is_whitespace());
    if clean.is_empty() || check_folder_name(clean).is_err() {
        other.into()
    } else {
        clean.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn knows_what_a_name_is() {
        for (name, role) in [
            ("lecture1.pdf", Some(Role::Chapter)),
            ("Lectures", Some(Role::Chapter)),
            ("CS2040_Lec05_v2.pdf", Some(Role::Chapter)),
            ("week3.pptx", None),
            ("Tut3.pdf", Some(Role::Tutorial)),
            ("TUTORIAL 4 solutions.pdf", Some(Role::Tutorial)),
            ("tutorial_week2.docx", Some(Role::Tutorial)),
            ("Lab_02_final.docx", Some(Role::Lab)),
            ("LabSheet3.pdf", Some(Role::Lab)),
            ("实验三.docx", Some(Role::Lab)),
            ("习题 2.pdf", Some(Role::Tutorial)),
            ("HW1.pdf", Some(Role::Assignment)),
            ("作业", Some(Role::Assignment)),
            ("Syllabus.pdf", Some(Role::Extra)),
            ("Collaboration.pdf", None),
            ("Lecture 2 - Lab safety.pdf", Some(Role::Chapter)),
            ("Random stuff", None),
        ] {
            assert_eq!(role_of(name), role, "{name}");
        }
    }

    #[test]
    fn reads_the_number() {
        for (name, n) in [
            ("lecture1.pdf", Some(1)),
            ("Lecture 10 Graphs.pdf", Some(10)),
            ("week12.pdf", Some(12)),
            ("W4 Slides.pptx", Some(4)),
            ("CS2040_Lec05_v2.pdf", Some(5)),
            ("Ch4-5 Trees.pdf", Some(4)),
            ("第三章 排序.pdf", Some(3)),
            ("第十二周.pdf", Some(12)),
            ("第 7 讲.pdf", Some(7)),
            ("03 Sorting.pdf", Some(3)),
            ("Tut3.pdf", Some(3)),
            ("Sorting notes 2025.pdf", None),
            ("Trees.pdf", None),
        ] {
            assert_eq!(span(name).map(|s| s.from), n, "{name}");
        }
    }

    #[test]
    fn tells_weeks_from_chapters_from_its_own_count() {
        let got = |name: &str| span(name).map(|s| (s.axis, s.from, s.to));
        for (name, want) in [
            ("week3.pdf", (Axis::Week, 3, 3)),
            ("第3周 图.pdf", (Axis::Week, 3, 3)),
            ("lecture3.pdf", (Axis::Chapter, 3, 3)),
            ("Ch4-5 Trees.pdf", (Axis::Chapter, 4, 5)),
            ("Week 1 - 2.pdf", (Axis::Week, 1, 2)),
            ("lecture1-1.pdf", (Axis::Chapter, 1, 1)),
            ("Tut3.pdf", (Axis::Own, 3, 3)),
            ("Tutorial_week2.docx", (Axis::Week, 2, 2)),
            ("Tutorial Ch3.pdf", (Axis::Chapter, 3, 3)),
            ("week1_lecture2.pdf", (Axis::Week, 1, 1)),
            ("03 Sorting.pdf", (Axis::Bare, 3, 3)),
        ] {
            assert_eq!(got(name), Some(want), "{name}");
        }
        assert!(folder_span("Week 3").is_some() && folder_span("03 Sorting").is_some());
        assert!(folder_span("1. Lectures").is_none() && folder_span("Tutorials").is_none() && folder_span("Slides v2").is_none());
    }

    #[test]
    fn sorts_like_a_person() {
        let mut v = ["week10", "Week2", "week1", "week1 extra", "week02b", "a"];
        v.sort_by(|a, b| natural(a, b));
        assert_eq!(v, ["a", "week1", "week1 extra", "Week2", "week02b", "week10"]);
    }

    #[test]
    fn refuses_names_windows_would_refuse() {
        for ok in ["数据结构", "CS2040 Data Structures", "C++", "Console", "COM10"] {
            assert!(check_folder_name(ok).is_ok(), "{ok}");
        }
        for bad in ["", "a/b", "a:b", "what?", "con", "nul.txt", "COM1", "x.", ".x"] {
            assert!(check_folder_name(bad).is_err(), "{bad}");
        }
    }
}

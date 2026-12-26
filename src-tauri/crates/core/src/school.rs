//! 学校文件夹：里面按学年分，学年里面按学期分，如 XMU/Year 2/sem1。
//! 已有的文件夹不管大小写和空格都认得，直接用；只新建缺的，从不改名、移动或删除。
use crate::names::natural;
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
};

type Result<T> = std::result::Result<T, String>;

pub const MAX_YEARS: usize = 8;
pub const MAX_SEMS: u32 = 6;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Folder {
    pub n: u32,
    /// 文件夹原来的名字
    pub name: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Year {
    pub n: u32,
    pub name: String,
    pub sems: Vec<Folder>,
}

const DIGITS: &str = "一二三四五六七八九";

/// `words` 里的一个词加一个数字，中间可以有空格、横线，前面可以有「第」。整个名字都要对上。
fn numbered(name: &str, before: &[&str], after: &[&str]) -> Option<u32> {
    let s: String = name.to_lowercase().chars().filter(|c| !c.is_whitespace() && !"-_.".contains(*c)).collect();
    let number = |s: &str| -> Option<u32> {
        let mut chars = s.chars();
        if let (Some(c), None) = (chars.next(), chars.next()) {
            if let Some(i) = DIGITS.chars().position(|d| d == c) {
                return Some(i as u32 + 1);
            }
        }
        (s.len() <= 2 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse().ok()).flatten().filter(|n| *n > 0)
    };
    let tail = before.iter().filter_map(|w| s.strip_prefix(w)).find_map(number);
    tail.or_else(|| after.iter().filter_map(|w| s.strip_suffix(w)).find_map(|s| number(s.strip_prefix('第').unwrap_or(s))))
}

pub fn year_of(name: &str) -> Option<u32> {
    numbered(name, &["year", "yr", "y", "大"], &["学年", "年级"])
}

pub fn sem_of(name: &str) -> Option<u32> {
    numbered(name, &["semester", "sem", "s", "学期"], &["学期"])
}

/// 这一层里认得出编号的文件夹。两个文件夹编号一样时，用排在前面的那个。
fn folders(dir: &Path, read: fn(&str) -> Option<u32>) -> io::Result<Vec<Folder>> {
    let mut names: Vec<String> = fs::read_dir(dir)?
        .flatten()
        .filter(|e| e.path().is_dir())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort_by(|a, b| natural(a, b));
    let mut out: Vec<Folder> = vec![];
    for name in names {
        if let Some(n) = read(&name).filter(|n| !out.iter().any(|f| f.n == *n)) {
            out.push(Folder { n, name });
        }
    }
    out.sort_by_key(|f| f.n);
    Ok(out)
}

/// 学校文件夹里现有的学年和学期。
pub fn scan(root: &Path) -> Result<Vec<Year>> {
    let name = root.file_name().unwrap_or_default().to_string_lossy();
    if year_of(&name).is_some() || sem_of(&name).is_some() {
        return Err(format!("「{name}」看起来是学年或学期的文件夹，请选它外面放全部学年的那一层"));
    }
    let years = folders(root, year_of).map_err(|e| format!("读不了学校文件夹：{e}"))?;
    Ok(years
        .into_iter()
        .map(|f| Year { sems: folders(&root.join(&f.name), sem_of).unwrap_or_default(), n: f.n, name: f.name })
        .collect())
}

/// 照着旁边已有的名字写：有 `Year 2` 就写 `Year 3`，有 `sem1` 就写 `sem2`。
fn like(others: &[&str], n: u32, standard: &str) -> String {
    let digit = |c: char| c.is_ascii_digit();
    others
        .iter()
        .find_map(|name| {
            let head = name.trim_end_matches(digit);
            (head.len() < name.len()).then(|| format!("{head}{n}"))
        })
        .unwrap_or_else(|| format!("{standard}{n}"))
}

fn check(sems: &[u32]) -> Result<()> {
    if sems.is_empty() || sems.len() > MAX_YEARS {
        return Err(format!("读几年要在 1 到 {MAX_YEARS} 之间"));
    }
    if sems.iter().any(|n| !(1..=MAX_SEMS).contains(n)) {
        return Err(format!("每年的学期数要在 1 到 {MAX_SEMS} 之间"));
    }
    Ok(())
}

/// 还缺哪些文件夹，如 `Year 3`、`Year 3/sem1`，按建的顺序排。`sems` 是每年有几个学期。
pub fn missing(root: &Path, sems: &[u32]) -> Result<Vec<String>> {
    check(sems)?;
    let found = scan(root)?;
    let year_names: Vec<&str> = found.iter().map(|y| y.name.as_str()).collect();
    let all_sems: Vec<&str> = found.iter().flat_map(|y| &y.sems).map(|s| s.name.as_str()).collect();
    let mut out = vec![];
    for (n, count) in (1..).zip(sems) {
        let year = found.iter().find(|y| y.n == n);
        let year_name = year.map_or_else(|| like(&year_names, n, "Year "), |y| y.name.clone());
        if year.is_none() {
            out.push(year_name.clone());
        }
        let here: Vec<&str> = year.iter().flat_map(|y| &y.sems).map(|s| s.name.as_str()).collect();
        for s in 1..=*count {
            if !year.is_some_and(|y| y.sems.iter().any(|x| x.n == s)) {
                let names = if here.is_empty() { &all_sems } else { &here };
                out.push(format!("{year_name}/{}", like(names, s, "sem")));
            }
        }
    }
    Ok(out)
}

/// 建好缺的文件夹，已有的一概不动。
pub fn create(root: &Path, sems: &[u32]) -> Result<()> {
    for rel in missing(root, sems)? {
        match fs::create_dir(root.join(&rel)) {
            Ok(()) => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && root.join(&rel).is_dir() => {}
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Err(format!("建不了 {rel}：那里有一个同名的文件")),
            Err(e) => return Err(format!("建不了 {rel}：{e}")),
        }
    }
    Ok(())
}

/// 第几年第几个学期的文件夹，没有就是空。
pub fn find(root: &Path, year: u32, num: u32) -> Option<PathBuf> {
    let years = folders(root, year_of).ok()?;
    let year = root.join(&years.iter().find(|y| y.n == year)?.name);
    let sems = folders(&year, sem_of).ok()?;
    Some(year.join(&sems.iter().find(|s| s.n == num)?.name))
}

/// 从一个学期文件夹倒推出学校文件夹、第几年、第几个学期。只看名字。
pub fn locate(folder: &Path) -> Option<(PathBuf, u32, u32)> {
    let name = |p: &Path| p.file_name().map(|n| n.to_string_lossy().into_owned());
    let year = folder.parent()?;
    let root = year.parent().filter(|p| p.file_name().is_some())?;
    Some((root.to_path_buf(), year_of(&name(year)?)?, sem_of(&name(folder)?)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dir(PathBuf);
    impl Dir {
        fn new(name: &str, inside: &[&str]) -> Self {
            let root = std::env::temp_dir().join(format!("gd-school-{name}-{}", std::process::id())).join("XMU");
            let _ = fs::remove_dir_all(root.parent().unwrap());
            fs::create_dir_all(&root).unwrap();
            for p in inside {
                fs::create_dir_all(root.join(p)).unwrap();
            }
            Dir(root)
        }
        fn all(&self) -> Vec<String> {
            let mut out = vec![];
            for y in fs::read_dir(&self.0).unwrap().flatten() {
                let name = y.file_name().into_string().unwrap();
                for s in fs::read_dir(y.path()).into_iter().flatten().flatten() {
                    out.push(format!("{name}/{}", s.file_name().into_string().unwrap()));
                }
                out.push(name);
            }
            out.sort();
            out
        }
    }
    impl Drop for Dir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(self.0.parent().unwrap());
        }
    }

    #[test]
    fn reads_the_usual_names() {
        for (name, n) in [("Year 2", 2), ("year2", 2), ("YEAR_2", 2), ("Y3", 3), ("yr 1", 1), ("大二", 2), ("第三学年", 3), ("二年级", 2), ("Year 10", 10)] {
            assert_eq!(year_of(name), Some(n), "{name}");
        }
        for (name, n) in [("sem1", 1), ("Sem 1", 1), ("SEM-2", 2), ("Semester 3", 3), ("S2", 2), ("第一学期", 1), ("学期2", 2)] {
            assert_eq!(sem_of(name), Some(n), "{name}");
        }
        for name in ["Year", "Year 2 backup", "Year 0", "2026", "yearbook", "sem", "seminar 1", "Software", "小学年", "year２"] {
            assert_eq!((year_of(name), sem_of(name)), (None, None), "{name}");
        }
    }

    #[test]
    fn a_new_school_gets_every_folder() {
        let d = Dir::new("new", &["photos"]);
        assert_eq!(missing(&d.0, &[2, 1]).unwrap(), ["Year 1", "Year 1/sem1", "Year 1/sem2", "Year 2", "Year 2/sem1"]);
        create(&d.0, &[2, 1]).unwrap();
        assert_eq!(d.all(), ["Year 1", "Year 1/sem1", "Year 1/sem2", "Year 2", "Year 2/sem1", "photos"]);
        assert!(missing(&d.0, &[2, 1]).unwrap().is_empty());
        create(&d.0, &[2, 1]).unwrap();
        assert_eq!(find(&d.0, 2, 1), Some(d.0.join("Year 2").join("sem1")));
        assert_eq!(find(&d.0, 2, 2), None);
    }

    #[test]
    fn uses_what_is_there_and_copies_its_style() {
        let d = Dir::new("style", &["year2/Sem 1/Algorithms", "YEAR 1"]);
        fs::write(d.0.join("year2/Sem 1/Algorithms/a.pdf"), "x").unwrap();
        create(&d.0, &[1, 2, 1]).unwrap();
        assert_eq!(d.all(), ["YEAR 1", "YEAR 1/Sem 1", "YEAR 3", "YEAR 3/Sem 1", "year2", "year2/Sem 1", "year2/Sem 2"]);
        assert_eq!(fs::read_to_string(d.0.join("year2/Sem 1/Algorithms/a.pdf")).unwrap(), "x");
        assert_eq!(scan(&d.0).unwrap()[1], Year { n: 2, name: "year2".into(), sems: vec![Folder { n: 1, name: "Sem 1".into() }, Folder { n: 2, name: "Sem 2".into() }] });
    }

    #[test]
    fn says_so_when_it_cannot() {
        let d = Dir::new("bad", &["Year 1/sem1"]);
        assert!(missing(&d.0.join("Year 1"), &[1]).unwrap_err().contains("外面"));
        assert!(missing(&d.0.join("nope"), &[1]).is_err());
        assert!(missing(&d.0, &[]).is_err());
        assert!(missing(&d.0, &[7]).is_err());
        assert!(missing(&d.0, &[1; 9]).is_err());
        fs::write(d.0.join("Year 2"), "a file").unwrap();
        assert!(create(&d.0, &[1, 1]).unwrap_err().contains("同名的文件"));
        assert_eq!(fs::read_to_string(d.0.join("Year 2")).unwrap(), "a file");
    }

    #[test]
    fn finds_the_school_from_a_term_folder() {
        let p = Path::new("/home/me/XMU/Year 2/sem1");
        assert_eq!(locate(p), Some((PathBuf::from("/home/me/XMU"), 2, 1)));
        for p in ["/home/me/课程", "/home/me/XMU/Year 2", "/Year 2/sem1", "/home/me/XMU/Year 2/sem1/Algorithms"] {
            assert_eq!(locate(Path::new(p)), None, "{p}");
        }
    }
}

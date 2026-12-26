//! 把拖进来的文件放进文件夹。三条底线：不覆盖、不永久删除、可以撤销。
use crate::db::FileOp;
use serde::Serialize;
use std::{
    fs, io,
    path::{Path, PathBuf},
    time::UNIX_EPOCH,
};

#[cfg(windows)]
use crate::win32::{recycle, rename_new};

/// 只用于在别的系统上跑测试。
#[cfg(not(windows))]
fn rename_new(from: &Path, to: &Path) -> io::Result<()> {
    if to.exists() {
        return Err(io::ErrorKind::AlreadyExists.into());
    }
    fs::rename(from, to)
}
#[cfg(not(windows))]
fn recycle(path: &Path) -> io::Result<()> {
    let bin = std::env::temp_dir().join("glassdesk-bin");
    fs::create_dir_all(&bin)?;
    fs::rename(path, free_name(&bin, path.file_name().unwrap().as_ref()))
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entry {
    pub name: String,
    pub path: PathBuf,
    pub dir: bool,
    pub modified: i64,
}

pub(crate) fn mtime(m: &fs::Metadata) -> i64 {
    m.modified().ok().and_then(|t| t.duration_since(UNIX_EPOCH).ok()).map_or(0, |d| d.as_millis() as i64)
}

pub(crate) fn hidden(name: &str, _m: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        // 隐藏或系统文件
        if _m.file_attributes() & 0b110 != 0 {
            return true;
        }
    }
    name.starts_with('.') || name.starts_with("~$") || name.eq_ignore_ascii_case("desktop.ini")
}

/// 换成这个系统自己的写法。数据库里的相对路径一律用 `/`，拼起来以后 Windows 能读，拖放、资源管理器和回收站却不认。
pub fn native(path: &Path) -> PathBuf {
    path.components().collect()
}

/// 文件夹在前，各自按最近修改排序。
pub fn list(dir: &Path) -> io::Result<Vec<Entry>> {
    let mut all: Vec<Entry> = fs::read_dir(dir)?
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let m = e.metadata().ok()?;
            (!hidden(&name, &m)).then(|| Entry { name, path: e.path(), dir: e.path().is_dir(), modified: mtime(&m) })
        })
        .collect();
    all.sort_by_key(|e| (!e.dir, -e.modified));
    all.truncate(300);
    Ok(all)
}

/// 名字被占用时依次试「名字 (2).扩展名」「名字 (3).扩展名」。
pub fn free_name(dir: &Path, name: &Path) -> PathBuf {
    free(dir, name, false)
}

/// `whole`：文件夹没有扩展名，`v1.2` 里的 2 不能拆开。
fn free(dir: &Path, name: &Path, whole: bool) -> PathBuf {
    let first = dir.join(name);
    if !first.exists() {
        return first;
    }
    let part = |s: Option<&std::ffi::OsStr>| s.map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let (stem, ext) = if whole { (part(name.file_name()), String::new()) } else { (part(name.file_stem()), part(name.extension())) };
    let dot = if ext.is_empty() { "" } else { "." };
    (2..).map(|n| dir.join(format!("{stem} ({n}){dot}{ext}"))).find(|p| !p.exists()).unwrap()
}

fn same_content(a: &Path, b: &Path) -> io::Result<bool> {
    let (ma, mb) = (fs::metadata(a)?, fs::metadata(b)?);
    if !ma.is_file() || !mb.is_file() || ma.len() != mb.len() {
        return Ok(false);
    }
    use io::Read;
    let (mut fa, mut fb) = (fs::File::open(a)?, fs::File::open(b)?);
    let (mut ba, mut bb) = (vec![0; 1 << 16], vec![0; 1 << 16]);
    loop {
        let n = fa.read(&mut ba)?;
        if n == 0 {
            return Ok(true);
        }
        fb.read_exact(&mut bb[..n])?;
        if ba[..n] != bb[..n] {
            return Ok(false);
        }
    }
}

/// 复制到一个还不存在的位置。原来的要收走时（`check`），逐个写到盘上并核对内容。
fn copy_new(from: &Path, to: &Path, check: bool) -> io::Result<()> {
    let kind = fs::symlink_metadata(from)?.file_type();
    if kind.is_symlink() {
        return Err(io::Error::other("里面有指向别处的链接，请用资源管理器放进去"));
    }
    if kind.is_dir() {
        fs::create_dir(to)?;
        for e in fs::read_dir(from)? {
            let e = e?;
            copy_new(&e.path(), &to.join(e.file_name()), check)?;
        }
        return Ok(());
    }
    let mut out = fs::OpenOptions::new().write(true).create_new(true).open(to)?;
    io::copy(&mut fs::File::open(from)?, &mut out)?;
    if !check {
        return Ok(());
    }
    out.sync_all()?;
    drop(out);
    if !same_content(from, to)? {
        return Err(io::Error::other("复制后的内容对不上"));
    }
    Ok(())
}

/// 中途失败时，把写到一半的副本收进回收站，原文件不动。
fn copy_or_clean(from: &Path, to: &Path, check: bool) -> io::Result<()> {
    copy_new(from, to, check).inspect_err(|e| {
        if to.exists() && e.kind() != io::ErrorKind::AlreadyExists {
            let _ = recycle(to);
        }
    })
}

/// 同一个盘直接改名；跨盘先复制并核对，再把原来的放进回收站。
fn move_new(from: &Path, to: &Path) -> io::Result<()> {
    match rename_new(from, to) {
        Err(e) if e.kind() == io::ErrorKind::CrossesDevices => {
            copy_or_clean(from, to, true)?;
            recycle(from)
        }
        other => other,
    }
}

pub fn stamp(p: &Path) -> io::Result<(i64, i64)> {
    let m = fs::metadata(p)?;
    Ok((m.len() as i64, mtime(&m)))
}

/// 改名或移到同一个盘的别处，绝不覆盖。
pub(crate) fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    rename_new(from, to)
}

/// 移到别处，换了盘也行，绝不覆盖。
pub(crate) fn move_far(from: &Path, to: &Path) -> io::Result<()> {
    move_new(from, to)
}

/// 放进回收站，不永久删除。
pub fn to_bin(path: &Path) -> io::Result<()> {
    recycle(path)
}

#[derive(Debug, PartialEq)]
pub enum Dropped {
    Done(FileOp),
    /// 同名且内容相同，两边都不动
    Same,
    /// 本来就在这个文件夹里
    Already,
}

pub fn put(src: &Path, dir: &Path, copy: bool) -> io::Result<Dropped> {
    let name = src.file_name().ok_or_else(|| io::Error::other("不能移动整个磁盘"))?;
    let (real_src, real_dir) = (fs::canonicalize(src)?, fs::canonicalize(dir)?);
    if real_dir.starts_with(&real_src) {
        return Err(io::Error::other("不能把文件夹放进它自己里面"));
    }
    if real_src.parent() == Some(&real_dir) {
        return Ok(Dropped::Already);
    }
    if same_content(src, &dir.join(name)).unwrap_or(false) {
        return Ok(Dropped::Same);
    }
    let dst = free(dir, name.as_ref(), src.is_dir());
    if copy {
        copy_or_clean(src, &dst, false)?;
    } else {
        move_new(src, &dst)?;
    }
    let (dst_size, dst_mtime) = stamp(&dst)?;
    let text = |p: &Path| p.to_string_lossy().into_owned();
    Ok(Dropped::Done(FileOp { id: 0, moved: !copy, src: text(src), dst: text(&dst), dst_size, dst_mtime, ticked: None }))
}

/// 移动的放回原处；复制的放进回收站，但之后改过的副本不动。
pub fn undo(op: &FileOp) -> io::Result<()> {
    let (src, dst) = (Path::new(&op.src), Path::new(&op.dst));
    if !dst.exists() {
        return Err(io::Error::other("文件已经不在那里了"));
    }
    if !op.moved {
        if stamp(dst)? != (op.dst_size, op.dst_mtime) {
            return Err(io::Error::other("副本之后改过，没有动它"));
        }
        return recycle(dst);
    }
    let home = src.parent().ok_or_else(|| io::Error::other("找不到原来的位置"))?;
    if !home.is_dir() {
        return Err(io::Error::other("原来的文件夹已经不在了"));
    }
    move_new(dst, &free(home, src.file_name().unwrap_or_default().as_ref(), dst.is_dir()))
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Dirs(PathBuf);
    impl Dirs {
        fn new(name: &str) -> Self {
            let root = std::env::temp_dir().join(format!("gd-files-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("in")).unwrap();
            fs::create_dir_all(root.join("ws")).unwrap();
            Dirs(root)
        }
        fn file(&self, p: &str, text: &str) -> PathBuf {
            let p = self.0.join(p);
            fs::create_dir_all(p.parent().unwrap()).unwrap();
            fs::write(&p, text).unwrap();
            p
        }
        fn ws(&self) -> PathBuf {
            self.0.join("ws")
        }
        fn read(&self, p: &str) -> Option<String> {
            fs::read_to_string(self.0.join(p)).ok()
        }
    }
    impl Drop for Dirs {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    fn done(d: Dropped) -> FileOp {
        match d {
            Dropped::Done(op) => op,
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn a_whole_project_is_copied_as_it_is() {
        let d = Dirs::new("project");
        d.file("in/calc v1.2/main.py", "import utils");
        d.file("in/calc v1.2/data/a.csv", "1,2");
        fs::create_dir_all(d.0.join("in/calc v1.2/empty")).unwrap();
        let src = d.0.join("in/calc v1.2");
        let op = done(put(&src, &d.ws(), true).unwrap());
        assert_eq!(d.read("ws/calc v1.2/data/a.csv").as_deref(), Some("1,2"));
        assert!(d.0.join("ws/calc v1.2/empty").is_dir() && src.join("main.py").exists());
        // 再交一次，名字里的 .2 不当作扩展名
        done(put(&src, &d.ws(), true).unwrap());
        assert_eq!(d.read("ws/calc v1.2 (2)/main.py").as_deref(), Some("import utils"));
        undo(&op).unwrap();
        assert!(!d.0.join("ws/calc v1.2").exists() && d.0.join("ws/calc v1.2 (2)").exists());
        // 复制到一半失败，不留半份
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink("/tmp", src.join("link")).unwrap();
            assert!(put(&src, &d.ws(), true).is_err());
            assert_eq!(fs::read_dir(d.ws()).unwrap().count(), 1);
            assert!(src.join("main.py").exists());
        }
    }

    #[test]
    fn move_then_undo_puts_it_back() {
        let d = Dirs::new("move");
        let f = d.file("in/算法 笔记.py", "print(1)");
        let op = done(put(&f, &d.ws(), false).unwrap());
        assert!(!f.exists());
        assert_eq!(d.read("ws/算法 笔记.py").as_deref(), Some("print(1)"));
        undo(&op).unwrap();
        assert_eq!(d.read("in/算法 笔记.py").as_deref(), Some("print(1)"));
        assert!(!d.0.join("ws/算法 笔记.py").exists());
        assert!(undo(&op).is_err());
    }

    #[test]
    fn copy_keeps_the_original_and_undo_spares_edited_copies() {
        let d = Dirs::new("copy");
        let f = d.file("in/a.txt", "one");
        let op = done(put(&f, &d.ws(), true).unwrap());
        assert_eq!((d.read("in/a.txt"), d.read("ws/a.txt")), (Some("one".into()), Some("one".into())));
        d.file("ws/a.txt", "one, edited");
        assert!(undo(&op).is_err());
        assert_eq!(d.read("ws/a.txt").as_deref(), Some("one, edited"));
    }

    #[test]
    fn name_clash_keeps_both_and_identical_files_are_left_alone() {
        let d = Dirs::new("clash");
        d.file("ws/a.tar.gz", "old");
        d.file("ws/a.tar (2).gz", "older");
        let op = done(put(&d.file("in/a.tar.gz", "new"), &d.ws(), false).unwrap());
        assert!(op.dst.ends_with("a.tar (3).gz"));
        assert_eq!(d.read("ws/a.tar.gz").as_deref(), Some("old"));
        let same = d.file("in/2/a.tar.gz", "old");
        assert_eq!(put(&same, &d.ws(), false).unwrap(), Dropped::Same);
        assert!(same.exists());
    }

    #[test]
    fn undo_does_not_overwrite_a_new_file_at_the_old_place() {
        let d = Dirs::new("occupied");
        let f = d.file("in/a.txt", "first");
        let op = done(put(&f, &d.ws(), false).unwrap());
        d.file("in/a.txt", "second");
        undo(&op).unwrap();
        assert_eq!(d.read("in/a.txt").as_deref(), Some("second"));
        assert_eq!(d.read("in/a (2).txt").as_deref(), Some("first"));
    }

    #[test]
    fn whole_folders_move_and_impossible_drops_are_refused() {
        let d = Dirs::new("dirs");
        d.file("in/proj/src/main.c", "int main;");
        let proj = d.0.join("in/proj");
        let op = done(put(&proj, &d.ws(), true).unwrap());
        assert_eq!(d.read("ws/proj/src/main.c").as_deref(), Some("int main;"));
        undo(&op).unwrap();
        assert!(!d.0.join("ws/proj").exists());
        assert!(put(&proj, &proj.join("src"), false).is_err());
        assert_eq!(put(&proj.join("src/main.c"), &proj.join("src"), false).unwrap(), Dropped::Already);
        assert!(put(&d.0.join("in/nope"), &d.ws(), false).is_err());
        assert!(d.0.join("in/proj/src/main.c").exists());
    }

    #[test]
    fn listing_puts_folders_first_and_skips_clutter() {
        let d = Dirs::new("list");
        for f in ["ws/b.py", "ws/.git/config", "ws/~$x.docx", "ws/Desktop.ini", "ws/game/main.py"] {
            d.file(f, "");
        }
        let names: Vec<_> = list(&d.ws()).unwrap().into_iter().map(|e| (e.name, e.dir)).collect();
        assert_eq!(names, [("game".into(), true), ("b.py".into(), false)]);
    }
}

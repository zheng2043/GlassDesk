//! 启动游戏、读取图标和快捷方式、查看正在运行的程序。
use crate::{
    games::{self, Proc},
    icon,
};
use std::{ffi::c_void, io, mem::size_of, os::windows::ffi::OsStringExt, path::{Path, PathBuf}};
use windows::{
    core::{w, Interface, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{CloseHandle, FreeLibrary, HANDLE, HMODULE, HWND, LPARAM, SIZE},
        Storage::EnhancedStorage::PKEY_Link_TargetParsingPath,
        Graphics::Gdi::{DeleteObject, GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, HBITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS},
        System::{
            Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, STGM_READ},
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
            },
            Environment::ExpandEnvironmentStringsW,
            LibraryLoader::{
                EnumResourceNamesW, FindResourceW, LoadLibraryExW, LoadResource, LockResource, SizeofResource,
                LOAD_LIBRARY_AS_DATAFILE, LOAD_LIBRARY_AS_IMAGE_RESOURCE,
            },
            Registry::{RegGetValueW, HKEY_CLASSES_ROOT, HKEY_CURRENT_USER, RRF_RT_REG_SZ},
            WindowsProgramming::GetPrivateProfileStringW,
            Threading::{GetProcessId, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION},
        },
        UI::{
            Shell::{
                BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItem2, IShellItemImageFactory, IShellLinkW, SHCreateItemFromIDList,
                SHCreateItemFromParsingName, SHGetKnownFolderItem, SHParseDisplayName, ShellExecuteExW, ShellLink, KF_FLAG_DEFAULT, SEE_MASK_FLAG_NO_UI,
                SEE_MASK_NOASYNC, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING, SIIGBF_ICONONLY,
            },
            WindowsAndMessaging::{
                CreateIconFromResourceEx, DestroyIcon, EnumWindows, GetIconInfo, GetWindow, GetWindowTextW, GetWindowThreadProcessId,
                IsWindowVisible, GW_OWNER, ICONINFO, LR_DEFAULTCOLOR, RT_GROUP_ICON, RT_ICON, SW_SHOWNORMAL,
            },
        },
    },
};

/// 这些接口要占用线程的 COM，所以单开一个线程。
fn with_com<T: Send + 'static>(f: impl FnOnce() -> windows::core::Result<T> + Send + 'static) -> io::Result<T> {
    std::thread::spawn(move || {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        }
        let r = f();
        unsafe { CoUninitialize() };
        r
    })
    .join()
    .map_err(|_| io::Error::other("Windows 没有响应"))?
    .map_err(|e| io::Error::other(e.message()))
}

/// Windows 应用列表里的全部应用：(名字, 编号)。商店装的应用没有普通的程序路径，只有在这里才找得到。
pub fn installed() -> io::Result<Vec<(String, String)>> {
    let mut all = everything()?;
    // 开始菜单里的卸载程序和说明网页不是应用
    all.retain(|(name, id)| !games::is_tool(name) && !id.starts_with("http"));
    all.sort_by(|a, b| crate::names::natural(&a.0, &b.0));
    all.dedup_by(|a, b| a.0 == b.0);
    Ok(all)
}

pub fn listed_ids() -> io::Result<Vec<String>> {
    Ok(everything()?.into_iter().map(|(_, id)| id).collect())
}

/// 应用列表里现在有没有它
pub fn is_listed(id: &str) -> bool {
    let id = listed(id);
    with_com(move || unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(&id, None).map(|_| ()) }).is_ok()
}

/// 它指着哪个程序。商店装的没有。
pub fn listed_target(id: &str) -> Option<PathBuf> {
    let id = listed(id);
    let text = with_com(move || unsafe {
        let item: IShellItem2 = SHCreateItemFromParsingName(&id, None)?;
        let p = item.GetString(&PKEY_Link_TargetParsingPath)?;
        let s = p.to_string().unwrap_or_default();
        CoTaskMemFree(Some(p.0 as *const c_void));
        Ok(s)
    });
    text.ok().map(PathBuf::from).filter(|p| p.is_absolute())
}

fn everything() -> io::Result<Vec<(String, String)>> {
    with_com(|| unsafe {
        let list: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None)?;
        let items: IEnumShellItems = list.BindToHandler(None, &BHID_EnumItems)?;
        let mut out = vec![];
        loop {
            let mut next = [None];
            let mut n = 0;
            items.Next(&mut next, Some(&mut n))?;
            let [Some(item)] = next else { return Ok(out) };
            let text = |kind| {
                let p = item.GetDisplayName(kind).ok()?;
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as *const c_void));
                s
            };
            if let (Some(name), Some(id)) = (text(SIGDN_NORMALDISPLAY), text(SIGDN_PARENTRELATIVEPARSING)) {
                out.push((name, id));
            }
        }
    })
}

fn listed(id: &str) -> HSTRING {
    HSTRING::from(format!("shell:AppsFolder\\{id}"))
}

/// Steam 和 Epic 的游戏在应用列表里的编号就是它的链接
fn store_link(id: &str) -> bool {
    ["steam://", "com.epicgames.launcher://"].iter().any(|s| id.starts_with(s))
}

/// 启动应用列表里的一个。
pub fn launch_listed(id: &str) -> io::Result<()> {
    start(if store_link(id) { HSTRING::from(id) } else { listed(id) }, None).map(|_| ())
}

pub fn listed_icon(id: &str) -> Option<Picture> {
    let id = listed(id);
    let picture = with_com(move || unsafe { item_picture(SHCreateItemFromParsingName(&id, None)?) });
    picture.ok().map(|(w, h, px)| icon::tidy(w, h, px, true, None))
}

/// 和双击一样启动它。Windows 告诉了我们进程编号时返回，Steam 链接这类没有。
pub fn launch(path: &Path) -> io::Result<Option<u32>> {
    let file = HSTRING::from(path.as_os_str());
    let dir = HSTRING::from(path.parent().unwrap_or(path).as_os_str());
    // 快捷方式自带起始位置，直接给的程序要在自己的文件夹里启动
    let is_exe = path.extension().is_some_and(|e| e.eq_ignore_ascii_case("exe"));
    start(file, is_exe.then_some(dir))
}

fn start(file: HSTRING, dir: Option<HSTRING>) -> io::Result<Option<u32>> {
    with_com(move || unsafe {
        let mut i = SHELLEXECUTEINFOW {
            cbSize: size_of::<SHELLEXECUTEINFOW>() as u32,
            // 这个线程马上就结束，所以要等 Windows 交接完再回来
            fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_FLAG_NO_UI | SEE_MASK_NOASYNC,
            lpVerb: w!("open"),
            lpFile: PCWSTR(file.as_ptr()),
            lpDirectory: dir.as_ref().map_or(PCWSTR::null(), |d| PCWSTR(d.as_ptr())),
            nShow: SW_SHOWNORMAL.0,
            ..Default::default()
        };
        ShellExecuteExW(&mut i)?;
        if i.hProcess.is_invalid() {
            return Ok(None);
        }
        let pid = GetProcessId(i.hProcess);
        let _ = CloseHandle(i.hProcess);
        Ok((pid != 0).then_some(pid))
    })
}

fn wide(b: &[u16]) -> std::ffi::OsString {
    std::ffi::OsString::from_wide(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}

pub struct Link {
    pub target: PathBuf,
    pub args: String,
    /// 图标在哪个文件里、第几个；没指定时路径为空
    pub icon: (PathBuf, i32),
}

pub fn read_link(link: &Path) -> io::Result<Link> {
    let link = HSTRING::from(link.as_os_str());
    with_com(move || unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.cast::<IPersistFile>()?.Load(&link, STGM_READ)?;
        let (mut path, mut args, mut file, mut index) = ([0u16; 1024], [0u16; 1024], [0u16; 1024], 0);
        let _ = l.GetPath(&mut path, std::ptr::null_mut(), 0);
        let _ = l.GetArguments(&mut args);
        let _ = l.GetIconLocation(&mut file, &mut index);
        Ok(Link { target: wide(&path).into(), args: wide(&args).to_string_lossy().into_owned(), icon: (wide(&file).into(), index) })
    })
}

/// 给一个程序建快捷方式，程序本身不动。
pub fn make_link(target: &Path, link: &Path) -> io::Result<()> {
    let (target, dir) = (HSTRING::from(target.as_os_str()), HSTRING::from(target.parent().unwrap_or(target).as_os_str()));
    let link = HSTRING::from(link.as_os_str());
    with_com(move || unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.SetPath(&target)?;
        l.SetWorkingDirectory(&dir)?;
        l.cast::<IPersistFile>()?.Save(&link, true)
    })
}

/// 在 `dir` 里另存一份快捷方式，返回它的文件名。原来的快捷方式或程序只读，不移动也不改。
pub fn keep_link(from: &Path, dir: &Path, name: &str) -> io::Result<String> {
    let kind = from.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    if !["lnk", "url", "exe"].contains(&kind.as_str()) || !from.is_file() {
        return Err(io::Error::other("这里只能放应用，要快捷方式或 .exe"));
    }
    std::fs::create_dir_all(dir)?;
    let file = format!("{name}.{}", if kind == "url" { "url" } else { "lnk" });
    if kind == "exe" {
        make_link(from, &dir.join(&file))?;
    } else {
        std::fs::copy(from, dir.join(&file))?;
    }
    Ok(file)
}

/// 给应用列表里的一个建快捷方式，商店装的也行。Windows 自己从应用列表拖到桌面时也是这样建的。
pub fn link_to_listed(id: &str, dir: &Path, name: &str) -> io::Result<String> {
    let file = format!("{name}.{}", if store_link(id) { "url" } else { "lnk" });
    if store_link(id) {
        std::fs::write(dir.join(&file), format!("[InternetShortcut]\r\nURL={id}\r\n"))?;
    } else {
        link_to_item(listed(id), &dir.join(&file))?;
    }
    Ok(file)
}

fn link_to_item(item: HSTRING, link: &Path) -> io::Result<()> {
    let link = HSTRING::from(link.as_os_str());
    with_com(move || unsafe {
        let mut id = std::ptr::null_mut();
        SHParseDisplayName(&item, None, &mut id, 0, None)?;
        let save = || {
            let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
            l.SetIDList(id)?;
            l.cast::<IPersistFile>()?.Save(&link, true)
        };
        let saved = save();
        CoTaskMemFree(Some(id as *const c_void));
        saved
    })
}

/// 图标的点阵：边长，和每个点的红绿蓝、不透明度。
pub type Picture = (u32, Vec<u8>);

/// 一个游戏的图标。快捷方式自己指定的优先，再看游戏程序，这样不会带上快捷方式的小箭头。
/// `store_dir` 是 Steam 或 Epic 装游戏的地方，图标文件不见时从那里找。
pub fn icon(path: &Path, store_dir: Option<&Path>) -> Option<Picture> {
    let kind = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let from_store = || extract(&games::icon_exe(store_dir?)?, 0);
    match kind.as_str() {
        "url" => {
            let index = || url_field(path, "IconIndex").and_then(|i| i.parse().ok()).unwrap_or(0);
            let own = || extract(Path::new(&url_field(path, "IconFile")?), index());
            own().or_else(from_store)
        }
        "lnk" => {
            let l = read_link(path).ok();
            let own = || l.as_ref().and_then(|l| extract(&l.icon.0, l.icon.1));
            let target = || l.as_ref().and_then(|l| extract(&l.target, 0));
            own().or_else(from_store).or_else(target).or_else(|| shell_picture(path).ok())
        }
        _ => extract(path, 0),
    }
}

/// `.url` 是老格式的文字文件，中文路径用的是系统编码，所以让 Windows 来读。
pub fn url_field(file: &Path, key: &str) -> Option<String> {
    let (file, key) = (HSTRING::from(file.as_os_str()), HSTRING::from(key));
    let mut buf = [0u16; 2048];
    let n = unsafe { GetPrivateProfileStringW(w!("InternetShortcut"), &key, PCWSTR::null(), Some(&mut buf), &file) };
    (n > 0).then(|| wide(&buf).to_string_lossy().trim().to_string()).filter(|s| !s.is_empty())
}

fn expand(path: &Path) -> PathBuf {
    let from = HSTRING::from(path.as_os_str());
    let mut buf = [0u16; 2048];
    let n = unsafe { ExpandEnvironmentStringsW(&from, Some(&mut buf)) } as usize;
    if n == 0 || n > buf.len() { path.into() } else { wide(&buf).into() }
}

/// 从 `.ico`、程序或 `.dll` 里取第几个图标；负数是图标的编号。
pub fn extract(file: &Path, index: i32) -> Option<Picture> {
    let file = expand(file);
    let mut head = [0u8; 4];
    io::Read::read_exact(&mut std::fs::File::open(&file).ok()?, &mut head).ok()?;
    if head[..2] != *b"MZ" {
        let bytes = std::fs::read(&file).ok().filter(|_| head == [0, 0, 1, 0])?;
        let (side, frame) = icon::from_ico(&bytes)?;
        return draw(frame, side);
    }
    let name = HSTRING::from(file.as_os_str());
    unsafe {
        // 只当数据读，不会运行里面的东西
        let module = LoadLibraryExW(&name, None, LOAD_LIBRARY_AS_DATAFILE | LOAD_LIBRARY_AS_IMAGE_RESOURCE).ok()?;
        let find = || {
            let mut groups: Vec<Group> = vec![];
            let _ = EnumResourceNamesW(Some(module), RT_GROUP_ICON, Some(add_group), &mut groups as *mut _ as isize);
            let wanted = if index < 0 {
                groups.iter().find(|g| matches!(g, Group::Id(n) if *n as i32 == -index))
            } else {
                groups.get(index as usize)
            };
            let group = match wanted.or(groups.first())? {
                Group::Id(n) => resource(module, PCWSTR(*n as usize as *const u16), RT_GROUP_ICON),
                Group::Name(s) => resource(module, PCWSTR(s.as_ptr()), RT_GROUP_ICON),
            }?;
            let (side, id) = icon::from_group(&group)?;
            draw(&resource(module, PCWSTR(id as usize as *const u16), RT_ICON)?, side)
        };
        let found = find();
        let _ = FreeLibrary(module);
        found
    }
}

enum Group {
    Id(u16),
    Name(Vec<u16>),
}

unsafe extern "system" fn add_group(_: HMODULE, _: PCWSTR, name: PCWSTR, out: isize) -> BOOL {
    let out = &mut *(out as *mut Vec<Group>);
    out.push(match name.0 as usize {
        n if n >> 16 == 0 => Group::Id(n as u16),
        _ => Group::Name(name.as_wide().iter().copied().chain([0]).collect()),
    });
    true.into()
}

unsafe fn resource(module: HMODULE, name: PCWSTR, kind: PCWSTR) -> Option<Vec<u8>> {
    let r = FindResourceW(Some(module), name, kind);
    if r.is_invalid() {
        return None;
    }
    let size = SizeofResource(Some(module), r) as usize;
    let at = LockResource(LoadResource(Some(module), r).ok()?) as *const u8;
    (!at.is_null()).then(|| std::slice::from_raw_parts(at, size).to_vec())
}

/// 把一张图标按它原来的大小画出来，不放大，所以不会糊。
fn draw(frame: &[u8], side: u32) -> Option<Picture> {
    unsafe {
        let i = CreateIconFromResourceEx(frame, true, 0x30000, side as i32, side as i32, LR_DEFAULTCOLOR).ok()?;
        let mut info = ICONINFO::default();
        let ok = GetIconInfo(i, &mut info).is_ok();
        let _ = DestroyIcon(i);
        if !ok {
            return None;
        }
        let colour = pixels(info.hbmColor);
        let mask = pixels(info.hbmMask);
        for b in [info.hbmColor, info.hbmMask] {
            let _ = DeleteObject(b.into());
        }
        let (w, h, px) = colour?;
        Some(icon::tidy(w, h, px, false, mask.as_ref().map(|m| &m.2[..])))
    }
}

unsafe fn pixels(bmp: HBITMAP) -> Option<(usize, usize, Vec<u8>)> {
    let mut b = BITMAP::default();
    if bmp.is_invalid() || GetObjectW(bmp.into(), size_of::<BITMAP>() as i32, Some(&mut b as *mut _ as *mut c_void)) == 0 {
        return None;
    }
    let (w, h) = (b.bmWidth, b.bmHeight);
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 32,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut px = vec![0u8; (w.max(0) * h.max(0) * 4) as usize];
    let dc = GetDC(None);
    let lines = GetDIBits(dc, bmp, 0, h as u32, Some(px.as_mut_ptr() as *mut c_void), &mut info, DIB_RGB_COLORS);
    ReleaseDC(None, dc);
    (lines > 0).then_some((w as usize, h as usize, px))
}

/// 商店版游戏的快捷方式没有普通的程序路径，只能问 Windows 要它指向的那一项的图。
fn shell_picture(link: &Path) -> io::Result<Picture> {
    let link = HSTRING::from(link.as_os_str());
    with_com(move || unsafe {
        let l: IShellLinkW = CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)?;
        l.cast::<IPersistFile>()?.Load(&link, STGM_READ)?;
        let id = l.GetIDList()?;
        let item: windows::core::Result<IShellItemImageFactory> = SHCreateItemFromIDList(id);
        CoTaskMemFree(Some(id as *const c_void));
        item_picture(item?)
    })
    .map(|(w, h, px)| icon::tidy(w, h, px, true, None))
}

unsafe fn item_picture(item: IShellItemImageFactory) -> windows::core::Result<(usize, usize, Vec<u8>)> {
    let bmp = item.GetImage(SIZE { cx: 96, cy: 96 }, SIIGBF_ICONONLY)?;
    let px = pixels(bmp);
    let _ = DeleteObject(bmp.into());
    px.ok_or_else(windows::core::Error::from_thread)
}

/// 正在运行的程序。`with_paths` 为假时不查路径，省一点时间。
pub fn processes(with_paths: bool) -> Vec<Proc> {
    let mut out = vec![];
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        let mut more = Process32FirstW(snap, &mut e).is_ok();
        while more {
            out.push(Proc {
                pid: e.th32ProcessID,
                parent: e.th32ParentProcessID,
                name: wide(&e.szExeFile).to_string_lossy().into_owned(),
                path: if with_paths { path_of(e.th32ProcessID) } else { None },
            });
            more = Process32NextW(snap, &mut e).is_ok();
        }
        let _ = CloseHandle(snap);
    }
    out
}

fn path_of(pid: u32) -> Option<PathBuf> {
    unsafe {
        let h: HANDLE = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let (mut buf, mut n) = ([0u16; 1024], 1024u32);
        let ok = QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut n).is_ok();
        let _ = CloseHandle(h);
        ok.then(|| PathBuf::from(wide(&buf[..n as usize])))
    }
}

unsafe extern "system" fn add_window(h: HWND, out: LPARAM) -> BOOL {
    let out = &mut *(out.0 as *mut Vec<(String, u32)>);
    let mut title = [0u16; 200];
    // 只要看得见、有标题、自己独立的窗口
    let n = GetWindowTextW(h, &mut title);
    if n > 0 && IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).map_or(true, |o| o.is_invalid()) {
        let mut pid = 0;
        GetWindowThreadProcessId(h, Some(&mut pid));
        out.push((wide(&title).to_string_lossy().into_owned(), pid));
    }
    true.into()
}

/// 开着的窗口：(标题, 程序文件名)
pub fn open_windows() -> Vec<(String, String)> {
    let mut found: Vec<(String, u32)> = vec![];
    unsafe {
        let _ = EnumWindows(Some(add_window), LPARAM(&mut found as *mut _ as isize));
    }
    let all = processes(false);
    let me = std::process::id();
    let mut out: Vec<(String, String)> = vec![];
    for (title, pid) in found {
        let Some(p) = all.iter().find(|p| p.pid == pid && pid != me) else { continue };
        if !p.name.eq_ignore_ascii_case("explorer.exe") && !out.iter().any(|(_, n)| *n == p.name) {
            out.push((title, p.name.clone()));
        }
    }
    out
}

/// Epic 记着装了什么的文件夹。Epic 启动器不在时为空。
pub fn epic_manifests() -> Option<PathBuf> {
    let (mut buf, mut size) = ([0u16; 1024], 2048u32);
    let key = w!(r"com.epicgames.launcher\shell\open\command");
    unsafe { RegGetValueW(HKEY_CLASSES_ROOT, key, PCWSTR::null(), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut c_void), Some(&mut size)) }.ok().ok()?;
    let command = wide(&buf).to_string_lossy().into_owned();
    let exe = command.trim_start().strip_prefix('"').and_then(|c| c.split('"').next()).or(command.split(".exe").next()).map(str::to_string)?;
    let exe = if exe.to_lowercase().ends_with(".exe") { exe } else { format!("{exe}.exe") };
    Path::new(&exe).is_file().then(|| Some(PathBuf::from(std::env::var_os("ProgramData")?).join(r"Epic\EpicGamesLauncher\Data\Manifests")))?
}

pub fn steam_root() -> Option<PathBuf> {
    let (mut buf, mut size) = ([0u16; 600], 1200u32);
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Valve\Steam"),
            w!("SteamPath"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr() as *mut c_void),
            Some(&mut size),
        )
    }
    .ok()
    .ok()?;
    Some(PathBuf::from(wide(&buf)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn links_round_trip_and_launch_is_tracked() {
        let dir = std::env::temp_dir().join(format!("gd-link-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = PathBuf::from(r"C:\windows\system32\notepad.exe");
        let link = dir.join("记事本.lnk");
        make_link(&exe, &link).unwrap();
        let Link { target, args, .. } = read_link(&link).unwrap();
        assert!(target.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()), "{target:?}");
        assert_eq!(args, "");
        let _screen = crate::win32::SCREEN.lock().unwrap_or_else(|e| e.into_inner());
        // 快捷方式能启动；进程编号要直接启动程序才一定有
        launch(&link).unwrap();
        let pid = launch(&exe).unwrap().expect("有进程编号");
        let all = processes(true);
        let p = all.iter().find(|p| p.pid == pid).unwrap();
        assert!(p.name.eq_ignore_ascii_case("notepad.exe"));
        assert!(p.path.as_ref().unwrap().ends_with("notepad.exe"));
        assert!(launch(&dir.join("没有.exe")).is_err());
        for p in processes(false).iter().filter(|p| p.name.eq_ignore_ascii_case("notepad.exe")) {
            use windows::Win32::System::Threading::{TerminateProcess, PROCESS_TERMINATE};
            unsafe { TerminateProcess(OpenProcess(PROCESS_TERMINATE, false, p.pid).unwrap(), 0).unwrap() };
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeping_an_app_leaves_the_original_alone() {
        let dir = std::env::temp_dir().join(format!("gd-keep-{}", std::process::id()));
        let own = dir.join("own");
        std::fs::create_dir_all(dir.join("folder.exe")).unwrap();
        let exe = PathBuf::from(r"C:\windows\system32\notepad.exe");
        let desk = dir.join("记事本.lnk");
        make_link(&exe, &desk).unwrap();
        let url = dir.join("网站.url");
        std::fs::write(&url, "[InternetShortcut]\r\nURL=https://example.com/\r\n").unwrap();
        let before = [&exe, &desk, &url].map(|p| std::fs::read(p).unwrap());

        assert_eq!(keep_link(&desk, &own, "1").unwrap(), "1.lnk");
        assert_eq!(keep_link(&exe, &own, "2").unwrap(), "2.lnk");
        assert_eq!(keep_link(&url, &own, "3").unwrap(), "3.url");
        assert!([&exe, &desk, &url].map(|p| std::fs::read(p).unwrap()) == before, "原来的都没动");
        // 桌面上的删掉以后，自己存的那份还指着同一个程序
        std::fs::remove_file(&desk).unwrap();
        for l in ["1.lnk", "2.lnk"] {
            let target = read_link(&own.join(l)).unwrap().target;
            assert!(target.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()), "{target:?}");
        }
        assert_eq!(url_field(&own.join("3.url"), "URL").as_deref(), Some("https://example.com/"));
        for bad in [dir.join("没有.lnk"), dir.join("folder.exe"), dir.join("own")] {
            assert!(keep_link(&bad, &own, "9").is_err());
        }
        // 给应用列表里的建快捷方式走的是另一条路，这里拿一个普通程序来试
        let made = own.join("4.lnk");
        link_to_item(HSTRING::from(exe.as_os_str()), &made).unwrap();
        assert!(read_link(&made).unwrap().target.to_string_lossy().eq_ignore_ascii_case(&exe.to_string_lossy()));
        assert!(link_to_item(HSTRING::from(dir.join("没有.exe").as_os_str()), &own.join("5.lnk")).is_err());
        // 读不到应用列表时给出错误，不会崩
        let _ = installed();
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// 一张指定边长、整块同色的 32 位图标
    fn ico(side: u8, bgra: [u8; 4]) -> Vec<u8> {
        let n = side as u32;
        let mask = n.div_ceil(32) * 4 * n;
        let mut b = vec![0, 0, 1, 0, 1, 0, side, side, 0, 0, 1, 0, 32, 0];
        b.extend((40 + n * n * 4 + mask).to_le_bytes());
        b.extend(22u32.to_le_bytes());
        for v in [40, n, n * 2, 1 | 32 << 16, 0, 0, 0, 0, 0, 0] {
            b.extend(v.to_le_bytes());
        }
        b.extend(bgra.repeat((n * n) as usize));
        b.extend(vec![0; mask as usize]);
        b
    }

    #[test]
    fn each_kind_of_shortcut_shows_the_games_own_icon() {
        let dir = std::env::temp_dir().join(format!("gd-icon-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("Store Game/bin")).unwrap();
        let file = |name: &str, bytes: &[u8]| {
            std::fs::write(dir.join(name), bytes).unwrap();
            dir.join(name)
        };
        let red = file("红.ico", &ico(48, [0, 0, 200, 255]));
        let is_red = |p: Option<Picture>| p.is_some_and(|(side, px)| side == 48 && px[..4] == [200, 0, 0, 255]);
        assert!(is_red(extract(&red, 0)));

        // 程序自带的图标，取到的是够大的那张
        let exe = PathBuf::from(r"C:\windows\system32\notepad.exe");
        let own = extract(&exe, 0).expect("记事本有图标");
        assert!(own.0 >= 32 && own.1.chunks_exact(4).any(|p| p[3] == 255) && own.1.chunks_exact(4).any(|p| p[3] == 0), "{}", own.0);

        // 指向程序的快捷方式和程序本身一模一样，所以没有小箭头
        let link = dir.join("游戏.lnk");
        make_link(&exe, &link).unwrap();
        assert!(icon(&link, None) == Some(own.clone()));

        // Steam 的链接带着自己的图标文件
        let url = |icon: &Path| format!("[InternetShortcut]\r\nIDList=\r\nIconIndex=0\r\nURL=steam://rungameid/1\r\nIconFile={}\r\n", icon.display());
        let ascii = file("a.ico", &ico(48, [0, 0, 200, 255]));
        let steam = file("steam.url", url(&ascii).as_bytes());
        assert!(is_red(icon(&steam, None)));
        assert_eq!(url_field(&steam, "URL").as_deref(), Some("steam://rungameid/1"));
        // Epic 的链接直接指向游戏程序
        assert!(icon(&file("epic.url", url(&exe).as_bytes()), None) == Some(own.clone()));

        // 图标文件不见了：到安装文件夹里找；再找不到才用手柄图
        let lost = file("lost.url", url(&dir.join("gone.ico")).as_bytes());
        assert!(icon(&lost, None).is_none());
        std::fs::copy(&exe, dir.join("Store Game/bin/StoreGame.exe")).unwrap();
        assert!(icon(&lost, Some(&dir.join("Store Game"))) == Some(own));

        // 坏文件和不是图标的文件都不会出错
        assert!(extract(&file("bad.ico", &[0, 0, 1, 0, 9, 0]), 0).is_none());
        assert!(extract(&file("bad.exe", b"MZ nothing"), 0).is_none());
        assert!(extract(&file("a.txt", b"hello"), 0).is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

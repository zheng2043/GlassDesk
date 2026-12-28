//! 直接调用 Windows 的部分。窗口句柄用 isize 传递，方便跨线程。
use crate::geometry::{is_drag, Monitor, Rect};
use std::{ffi::c_void, mem::size_of, os::windows::ffi::OsStrExt, path::Path, time::Duration};
use windows::{
    core::{w, BOOL, HSTRING, PCWSTR},
    Win32::{
        Foundation::{HANDLE, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM},
        Graphics::{
            Dwm::{
                DwmFlush, DwmSetWindowAttribute, DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE, DWMWA_WINDOW_CORNER_PREFERENCE,
                DWMWCP_DONOTROUND,
            },
            Gdi::*,
        },
        Storage::FileSystem::{
            GetFileInformationByHandle, MoveFileExW, BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS,
            FILE_FLAG_OPEN_REPARSE_POINT, FILE_READ_ATTRIBUTES, MOVEFILE_WRITE_THROUGH,
        },
        System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED},
        UI::{
            HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI},
            Shell::{
                DefSubclassProc, SetWindowSubclass, SHFileOperationW, ShellExecuteW, SHQueryUserNotificationState, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI,
                FOF_SILENT, FOF_WANTNUKEWARNING, FO_DELETE, QUNS_BUSY, QUNS_PRESENTATION_MODE,
                QUNS_RUNNING_D3D_FULL_SCREEN, SHFILEOPSTRUCTW,
            },
            WindowsAndMessaging::*,
        },
    },
};

fn hwnd(h: isize) -> HWND {
    HWND(h as *mut c_void)
}

fn rect(r: RECT) -> Rect {
    Rect { x: r.left, y: r.top, w: r.right - r.left, h: r.bottom - r.top }
}

unsafe extern "system" fn add_monitor(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
    let out = &mut *(out.0 as *mut Vec<Monitor>);
    let mut ex = MONITORINFOEXW::default();
    ex.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
    if GetMonitorInfoW(m, &mut ex as *mut _ as *mut MONITORINFO).as_bool() {
        let info = ex.monitorInfo;
        let (mut dx, mut dy) = (96, 96);
        let _ = GetDpiForMonitor(m, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        let primary = info.dwFlags & MONITORINFOF_PRIMARY != 0;
        out.push(Monitor::new(rect(info.rcMonitor), rect(info.rcWork), dx as f64 / 96.0, primary, ex.szDevice));
    }
    true.into()
}

pub fn monitors() -> Vec<Monitor> {
    let mut out: Vec<Monitor> = Vec::new();
    unsafe {
        let _ = EnumDisplayMonitors(None, None, Some(add_monitor), LPARAM(&mut out as *mut _ as isize));
    }
    out
}

pub fn cursor_pos() -> Option<(i32, i32)> {
    let mut p = POINT::default();
    unsafe { GetCursorPos(&mut p) }.ok().map(|_| (p.x, p.y))
}

/// 鼠标下面的窗口属于谁。下拉列表这类弹出的小窗口也算它们主人的。
pub fn owner_at(x: i32, y: i32) -> isize {
    owner_of(unsafe { WindowFromPoint(POINT { x, y }) }.0 as isize)
}

/// 最近一次按键或动鼠标的时刻。只有时刻，不知道按了什么。
pub fn last_input() -> u32 {
    use windows::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut i = LASTINPUTINFO { cbSize: size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    let _ = unsafe { GetLastInputInfo(&mut i) };
    i.dwTime
}

/// 移动窗口并保持置顶，不抢走别的程序的焦点。
pub fn place(h: isize, r: Rect, show: bool) {
    let mut flags = SWP_NOACTIVATE;
    if show {
        flags |= SWP_SHOWWINDOW;
    }
    unsafe {
        let _ = SetWindowPos(hwnd(h), Some(HWND_TOPMOST), r.x, r.y, r.w, r.h, flags);
    }
}

/// 摆好并显示。换到缩放比例不同的屏幕时，窗口库会跟着改一次窗口的大小，那时再摆一次。
pub fn place_exactly(h: isize, r: Rect) {
    place(h, r, true);
    if window_rect(h).is_some_and(|now| now != r) {
        place(h, r, true);
    }
}

/// 只留下窗口的这一块，别处既不显示也点不到；没有就是整个窗口。坐标从窗口左上角算起。
pub fn keep_only(h: isize, area: Option<Rect>) {
    unsafe {
        let region = area.map(|r| CreateRectRgn(r.x, r.y, r.right(), r.bottom()));
        // 成功以后这块区域归 Windows 管
        if SetWindowRgn(hwnd(h), region, true) == 0 {
            region.into_iter().for_each(|r| {
                let _ = DeleteObject(r.into());
            });
        }
    }
}

pub fn hide(h: isize) {
    let flags = SWP_HIDEWINDOW | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE;
    unsafe {
        let _ = SetWindowPos(hwnd(h), None, 0, 0, 0, 0, flags);
    }
}

pub fn window_rect(h: isize) -> Option<Rect> {
    let mut r = RECT::default();
    unsafe { GetWindowRect(hwnd(h), &mut r) }.ok().map(|_| rect(r))
}

/// 这个窗口是不是桌面本身，也就是用户正看着桌面，没有在用别的程序。
pub fn is_desktop(h: isize) -> bool {
    let mut name = [0u16; 32];
    let n = unsafe { GetClassNameW(hwnd(h), &mut name) } as usize;
    matches!(String::from_utf16_lossy(&name[..n]).as_str(), "Progman" | "WorkerW")
}

pub fn is_visible(h: isize) -> bool {
    unsafe { IsWindowVisible(hwnd(h)) }.as_bool()
}

pub fn focus(h: isize) {
    unsafe {
        let _ = SetForegroundWindow(hwnd(h));
    }
}

/// 圆角、描边和阴影都由界面自己画，让系统别再给窗口加一层外框。
pub fn no_system_frame(h: isize) {
    let set = |attribute, value: u32| unsafe {
        let _ = DwmSetWindowAttribute(hwnd(h), attribute, &value as *const _ as *const c_void, 4);
    };
    set(DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_DONOTROUND.0 as u32);
    set(DWMWA_BORDER_COLOR, DWMWA_COLOR_NONE);
}

/// 标题栏、关闭按钮和边框
const FRAME: u32 = WS_CAPTION.0 | WS_SYSMENU.0 | WS_THICKFRAME.0 | WS_MINIMIZEBOX.0 | WS_MAXIMIZEBOX.0;

/// 窗口库建的窗口其实带着标题栏，只是把它的高度算成 0。窗口被 `keep_only` 切过以后，
/// Windows 会改用老式的画法，把标题栏和关闭按钮直接画在内容上面。
/// 所以这里真的去掉它们，以后谁改窗口样式也加不回来。要在建这个窗口的线程上调用。
pub fn never_draw_frame(h: isize) {
    unsafe extern "system" fn frameless(h: HWND, m: u32, w: WPARAM, l: LPARAM, _: usize, _: usize) -> LRESULT {
        // 老式主题画标题栏和边框的两个内部消息，没有公开的名字
        const DRAW_CAPTION: u32 = 0xAE;
        const DRAW_FRAME: u32 = 0xAF;
        match m {
            WM_STYLECHANGING if w.0 as i32 == GWL_STYLE.0 => {
                let new = &mut (*(l.0 as *mut STYLESTRUCT)).styleNew;
                *new = *new & !FRAME | WS_POPUP.0;
                DefSubclassProc(h, m, w, l)
            }
            WM_NCPAINT | DRAW_CAPTION | DRAW_FRAME => LRESULT(0),
            // -1 是只记下前后台变了，不重画边框
            WM_NCACTIVATE => DefSubclassProc(h, m, w, LPARAM(-1)),
            _ => DefSubclassProc(h, m, w, l),
        }
    }
    unsafe {
        let _ = SetWindowSubclass(hwnd(h), Some(frameless), 1, 0);
        // 经过上面的 WM_STYLECHANGING，样式就改好了
        SetWindowLongW(hwnd(h), GWL_STYLE, GetWindowLongW(hwnd(h), GWL_STYLE));
        let same = SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED;
        let _ = SetWindowPos(hwnd(h), None, 0, 0, 0, 0, same);
    }
}

/// 等桌面画完一帧，例如刚隐藏的窗口真正从屏幕上消失。
pub fn next_frame() {
    if unsafe { DwmFlush() }.is_err() {
        std::thread::sleep(Duration::from_millis(16));
    }
}

/// 截取屏幕上的一块并缩小到 `w`×`h`，返回从上到下的 BGR 像素（每行补齐到 4 字节）。
/// 只在内存里使用，不保存。
pub fn capture(area: Rect, w: i32, h: i32) -> Option<Vec<u8>> {
    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: w,
            biHeight: -h,
            biPlanes: 1,
            biBitCount: 24,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = vec![0u8; (stride(w) * h) as usize];
    unsafe {
        let screen = GetDC(None);
        let memory = CreateCompatibleDC(Some(screen));
        let bitmap = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(memory, bitmap.into());
        // HALFTONE 会取平均值，缩小后的图本身就是柔的
        SetStretchBltMode(memory, HALFTONE);
        let copied = StretchBlt(memory, 0, 0, w, h, Some(screen), area.x, area.y, area.w, area.h, SRCCOPY).as_bool();
        SelectObject(memory, old);
        let lines = GetDIBits(memory, bitmap, 0, h as u32, Some(pixels.as_mut_ptr() as *mut c_void), &mut info, DIB_RGB_COLORS);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(memory);
        ReleaseDC(None, screen);
        (copied && lines == h).then_some(pixels)
    }
}

pub fn stride(w: i32) -> i32 {
    (w * 3 + 3) / 4 * 4
}

/// 让截图时看不到这个窗口，屏幕上仍然正常显示。
pub fn hide_from_capture(h: isize, on: bool) -> bool {
    let affinity = if on { WDA_EXCLUDEFROMCAPTURE } else { WDA_NONE };
    unsafe { SetWindowDisplayAffinity(hwnd(h), affinity) }.is_ok()
}

pub fn foreground() -> isize {
    unsafe { GetForegroundWindow() }.0 as isize
}

/// 弹出的对话框属于哪个窗口；不属于谁的就是它自己。
pub fn owner_of(h: isize) -> isize {
    match unsafe { GetAncestor(hwnd(h), GA_ROOTOWNER) }.0 as isize {
        0 => h,
        root => root,
    }
}

/// 移动或改名，绝不覆盖：目标已存在时直接失败。跨盘移动也会失败，由调用方改用复制。
pub fn rename_new(from: &Path, to: &Path) -> std::io::Result<()> {
    let (from, to) = (HSTRING::from(from.as_os_str()), HSTRING::from(to.as_os_str()));
    unsafe { MoveFileExW(&from, &to, MOVEFILE_WRITE_THROUGH) }.map_err(|_| std::io::Error::last_os_error())
}

/// 放进回收站。放不进去时返回错误，绝不改成永久删除。
pub fn recycle(path: &Path) -> std::io::Result<()> {
    let path = &crate::files::native(path);
    // 这个接口要求以两个空字符结尾
    let from: Vec<u16> = path.as_os_str().encode_wide().chain([0, 0]).collect();
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_NOERRORUI | FOF_SILENT | FOF_WANTNUKEWARNING).0 as u16,
        ..Default::default()
    };
    let code = unsafe { SHFileOperationW(&mut op) };
    if code != 0 || op.fAnyOperationsAborted.as_bool() || path.exists() {
        return Err(std::io::Error::other("没能放进回收站"));
    }
    Ok(())
}

/// 卷序列号加文件编号，改名和同盘移动后不变。只读属性，不会触发网盘下载。
pub fn disk_id(path: &Path) -> Option<String> {
    use std::os::windows::{fs::OpenOptionsExt, io::AsRawHandle};
    let file = std::fs::OpenOptions::new()
        .access_mode(FILE_READ_ATTRIBUTES.0)
        .custom_flags((FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT).0)
        .open(path)
        .ok()?;
    let mut i = BY_HANDLE_FILE_INFORMATION::default();
    unsafe { GetFileInformationByHandle(HANDLE(file.as_raw_handle()), &mut i) }.ok()?;
    let index = u64::from(i.nFileIndexHigh) << 32 | u64::from(i.nFileIndexLow);
    (index != 0).then(|| format!("{:x}:{index:x}", i.dwVolumeSerialNumber))
}

/// 用默认程序打开文件。要占用当前线程的 COM，所以单开一个线程。
pub fn open(path: &Path) -> std::io::Result<()> {
    let path = HSTRING::from(crate::files::native(path).as_os_str());
    let code = std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = ShellExecuteW(None, w!("open"), &path, None, None, SW_SHOWNORMAL).0 as isize;
        CoUninitialize();
        r
    })
    .join()
    .unwrap_or(0);
    match code {
        33.. => Ok(()),
        31 => Err(std::io::Error::other("没有能打开它的程序")),
        _ => Err(std::io::Error::other("打不开这个文件")),
    }
}

/// 在资源管理器里打开文件夹；给的是文件时，打开它所在的文件夹并选中它。
/// 不直接打开文件，免得点一下脚本就运行了。
pub fn reveal(path: &Path) -> std::io::Result<()> {
    use std::os::windows::process::CommandExt;
    let path = &crate::files::native(path);
    let mut explorer = std::process::Command::new("explorer.exe");
    if path.is_dir() {
        explorer.arg(path);
    } else {
        explorer.raw_arg(format!("/select,\"{}\"", path.display()));
    }
    explorer.spawn().map(|_| ())
}

/// 打开系统的回收站窗口，在里面右键「还原」，文件就回到原来的地方。
pub fn open_recycle_bin() -> std::io::Result<()> {
    std::process::Command::new("explorer.exe").arg("shell:RecycleBinFolder").spawn().map(|_| ())
}

pub fn ctrl_down() -> bool {
    unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(0x11) < 0 }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fullscreen {
    No,
    Yes,
    /// 独占全屏，此时弹出面板会让游戏掉回桌面
    Exclusive,
}

pub fn fullscreen() -> Fullscreen {
    match unsafe { SHQueryUserNotificationState() } {
        Ok(QUNS_RUNNING_D3D_FULL_SCREEN) => Fullscreen::Exclusive,
        Ok(QUNS_BUSY | QUNS_PRESENTATION_MODE) => Fullscreen::Yes,
        _ => Fullscreen::No,
    }
}

/// 启动阶段出错时用，此时界面还没有起来。
pub fn alert(text: &str) {
    let text = windows::core::HSTRING::from(text);
    unsafe {
        MessageBoxW(None, &text, w!("GlassDesk"), MB_OK | MB_ICONERROR);
    }
}

/// 有没有按着鼠标主键。系统里对调了左右键时，主键是右键。
pub fn mouse_down() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState;
    unsafe {
        let key = if GetSystemMetrics(SM_SWAPBUTTON) != 0 { 2 } else { 1 };
        GetAsyncKeyState(key) < 0
    }
}

/// 窗口跟着鼠标走，直到松开主键。返回有没有真的拖动过：几乎没动就只是一次点击，窗口留在原处。
/// 直接读系统的鼠标坐标，不靠网页事件：窗口自己在动，网页里的坐标会跟着抖。
pub fn follow_mouse(h: isize, scale: f64, on_start: impl FnOnce()) -> bool {
    let (Some(from), Some(start)) = (cursor_pos(), window_rect(h)) else { return false };
    let mut on_start = Some(on_start);
    while mouse_down() {
        if let Some((x, y)) = cursor_pos() {
            let (dx, dy) = (x - from.0, y - from.1);
            if on_start.is_some() && is_drag(dx, dy, scale) {
                on_start.take().unwrap()();
            }
            if on_start.is_none() {
                place(h, Rect { x: start.x + dx, y: start.y + dy, ..start }, true);
            }
        }
        std::thread::sleep(Duration::from_millis(8));
    }
    on_start.is_none()
}

/// 会动窗口和鼠标的测试轮流跑
#[cfg(test)]
pub(crate) static SCREEN: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;

    unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        DefWindowProcW(h, m, w, l)
    }

    fn window(class: windows::core::PCWSTR, style: WINDOW_STYLE) -> isize {
        unsafe {
            let inst = GetModuleHandleW(None).unwrap();
            let wc = WNDCLASSW { lpfnWndProc: Some(plain), hInstance: inst.into(), lpszClassName: class, ..Default::default() };
            RegisterClassW(&wc);
            CreateWindowExW(WS_EX_TOOLWINDOW, class, class, style, 10, 10, 200, 200, None, None, Some(inst.into()), None)
                .unwrap()
                .0 as isize
        }
    }

    #[test]
    fn place_and_hide_really_change_the_window() {
        let h = window(w!("gd_move"), WS_CAPTION | WS_THICKFRAME);
        no_system_frame(h);
        place(h, Rect { x: 30, y: 40, w: 300, h: 200 }, true);
        assert!(is_visible(h));
        assert_eq!(window_rect(h), Some(Rect { x: 30, y: 40, w: 300, h: 200 }));
        assert!(!is_desktop(h) && !is_desktop(0));
        assert!(is_desktop(window(w!("WorkerW"), WS_POPUP)));
        hide(h);
        assert!(!is_visible(h));
    }

    #[test]
    fn clicks_go_through_where_the_window_is_cut_away() {
        let _screen = SCREEN.lock().unwrap_or_else(|e| e.into_inner());
        let h = window(w!("gd_cut"), WS_POPUP);
        place(h, Rect { x: 900, y: 500, w: 300, h: 200 }, true);
        let at = |x, y| unsafe { WindowFromPoint(POINT { x, y }) == hwnd(h) };
        assert!(at(910, 510) && at(1190, 690));
        keep_only(h, Some(Rect { x: 200, y: 0, w: 100, h: 200 }));
        assert!(!at(910, 510) && at(1190, 690), "切掉的地方点到的是后面");
        keep_only(h, None);
        assert!(at(910, 510) && at(1190, 690));
        unsafe { DestroyWindow(hwnd(h)).unwrap() };
    }

    /// 照着窗口库的做法：带标题栏的样式，但是把标题栏的高度算成 0，内容涂成绿色
    unsafe extern "system" fn like_tao(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        match m {
            WM_NCCALCSIZE => LRESULT(0),
            WM_ERASEBKGND => {
                let mut r = RECT::default();
                GetClientRect(h, &mut r).unwrap();
                let green = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x0000ff00));
                FillRect(HDC(w.0 as _), &r, green);
                let _ = DeleteObject(green.into());
                LRESULT(1)
            }
            _ => DefWindowProcW(h, m, w, l),
        }
    }

    #[test]
    fn no_title_bar_even_after_cutting_the_window() {
        let _screen = SCREEN.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            let class = w!("gd_like_tao");
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(like_tao), lpszClassName: class, ..Default::default() });
            // 四边和中间都应该是绿的
            let area = Rect { x: 1300, y: 500, w: 300, h: 200 };
            let framed = |fix: bool| {
                let h = CreateWindowExW(WS_EX_WINDOWEDGE, class, w!(""), WS_CAPTION | WS_SYSMENU | WS_CLIPSIBLINGS, 0, 0, 90, 90, None, None, None, None).unwrap();
                let id = h.0 as isize;
                if fix {
                    never_draw_frame(id);
                }
                keep_only(id, Some(Rect { x: 200, y: 0, w: 100, h: 200 }));
                place(id, area, true);
                keep_only(id, None);
                // 窗口库自己改样式时会整个重写一遍
                SetWindowLongW(h, GWL_STYLE, (WS_CAPTION | WS_SYSMENU | WS_CLIPSIBLINGS | WS_VISIBLE).0 as i32);
                let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_ERASE | RDW_UPDATENOW);
                for on in [1, 0, 1] {
                    SendMessageW(h, WM_NCACTIVATE, Some(WPARAM(on)), Some(LPARAM(0)));
                }
                SendMessageW(h, WM_NCPAINT, Some(WPARAM(1)), Some(LPARAM(0)));
                let px = capture(area, area.w, area.h).unwrap();
                let style = GetWindowLongW(h, GWL_STYLE) as u32;
                assert_eq!(window_rect(id), Some(area));
                DestroyWindow(h).unwrap();
                let green = (0..area.h).all(|y| (0..area.w).all(|x| px[(y * stride(area.w) + x * 3) as usize..][..3] == [0, 255, 0]));
                (style & FRAME != 0, !green)
            };
            // Wine 不会把标题栏画到内容上，所以没处理时只能看到样式还在；真正的 Windows 会画出来
            assert!(framed(false).0);
            assert_eq!(framed(true), (false, false));
        }
    }

    #[test]
    fn capture_reads_what_is_on_screen() {
        // 在屏幕上画左黑右白，再截下来看
        unsafe {
            let dc = GetDC(None);
            PatBlt(dc, 600, 400, 60, 60, BLACKNESS).unwrap();
            PatBlt(dc, 660, 400, 60, 60, WHITENESS).unwrap();
            ReleaseDC(None, dc);
        }
        let px = capture(Rect { x: 600, y: 400, w: 120, h: 60 }, 20, 10).unwrap();
        let at = |x: i32, y: i32| px[(y * stride(20) + x * 3) as usize];
        assert_eq!(px.len(), 600);
        assert!(at(3, 5) < 10 && at(16, 5) > 245, "{} {}", at(3, 5), at(16, 5));
    }

    /// 模拟按下、移动、松开，返回（算不算拖动，窗口最后的位置）
    fn press_and_move(h: isize, steps: &[(i32, i32)]) -> (bool, Rect) {
        use windows::Win32::UI::Input::KeyboardAndMouse::{mouse_event, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP};
        place(h, Rect { x: 300, y: 300, w: 52, h: 104 }, true);
        unsafe {
            SetCursorPos(320, 350).unwrap();
            mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
        }
        let steps = steps.to_vec();
        let hand = std::thread::spawn(move || unsafe {
            for (dx, dy) in steps {
                std::thread::sleep(Duration::from_millis(40));
                SetCursorPos(320 + dx, 350 + dy).unwrap();
            }
            std::thread::sleep(Duration::from_millis(60));
            mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
        });
        let dragged = follow_mouse(h, 1.0, || {});
        hand.join().unwrap();
        (dragged, window_rect(h).unwrap())
    }

    #[test]
    fn a_press_is_either_a_click_or_a_drag() {
        let _screen = SCREEN.lock().unwrap_or_else(|e| e.into_inner());
        let h = window(w!("gd_drag"), WS_POPUP);
        let home = Rect { x: 300, y: 300, w: 52, h: 104 };
        assert_eq!(press_and_move(h, &[]), (false, home));
        assert_eq!(press_and_move(h, &[(2, 1), (-1, 2)]), (false, home));
        assert_eq!(press_and_move(h, &[(3, 3), (80, -40), (-150, 200)]), (true, Rect { x: 150, y: 500, ..home }));
        // 拖出去又拖回来，仍然算拖动，不会误打开面板
        assert_eq!(press_and_move(h, &[(60, 0), (0, 0)]), (true, home));
        // 调用时已经松开，按点击处理
        assert!(!follow_mouse(h, 1.0, || {}));
    }

    #[test]
    fn system_queries_answer() {
        let ms = monitors();
        assert_eq!(ms.iter().filter(|m| m.primary).count(), 1);
        assert!(ms.iter().all(|m| m.scale >= 0.8 && m.full.w > 0 && m.name().contains("DISPLAY")));
        assert!(cursor_pos().is_some());
        let _ = (fullscreen(), mouse_down(), ctrl_down(), foreground());
        next_frame();
    }
}

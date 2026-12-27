//! 把文件从面板拖出去，用的是 Windows 自己的拖放，和从资源管理器里拖一模一样：
//! 同一个盘里是移动，换到别的盘是复制，按住 Ctrl 一定是复制；聊天窗口和浏览器会当成要发送的文件。
//! 移动和复制都由接收的一方来做，这里从不删除文件。
use std::{io, path::Path};
use windows::{
    core::{implement, w, Result, BOOL, HRESULT, HSTRING, PCWSTR},
    Win32::{
        Foundation::{DRAGDROP_S_CANCEL, DRAGDROP_S_DROP, DRAGDROP_S_USEDEFAULTCURSORS, COLORREF, HWND, POINT, SIZE, S_OK},
        Graphics::Gdi::DeleteObject,
        System::{
            Com::{CoCreateInstance, CoTaskMemFree, IDataObject, CLSCTX_INPROC_SERVER},
            Ole::{DoDragDrop, IDropSource, IDropSource_Impl, OleInitialize, OleUninitialize, DROPEFFECT, DROPEFFECT_COPY, DROPEFFECT_LINK, DROPEFFECT_MOVE},
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::{
            HiDpi::GetDpiForWindow,
            Input::KeyboardAndMouse::{GetAsyncKeyState, VK_ESCAPE},
            Shell::{IShellFolder, CLSID_DragDropHelper, IDragSourceHelper, IShellItemImageFactory, SHBindToParent, SHCreateItemFromParsingName, SHParseDisplayName, SHDRAGIMAGE, SIIGBF_ICONONLY},
            WindowsAndMessaging::{GetAncestor, GetClassNameW, GetCursorPos, GetWindowThreadProcessId, LoadCursorW, SetCursor, WindowFromPoint, GA_PARENT, GA_ROOT, IDC_NO},
        },
    },
};

/// 判断鼠标下的窗口是不是自己的：放在那里等于没拖。
type Home = fn(HWND) -> bool;

/// 套在 AI 网页外面的那个窗口
pub const AI_CLASS: PCWSTR = w!("GlassDeskAi");

/// GlassDesk 自己的窗口。嵌在里面的网页属于别的进程，所以看最外层的那个。
fn ours(h: HWND) -> bool {
    let mut pid = 0;
    unsafe { GetWindowThreadProcessId(h, Some(&mut pid)) };
    pid == std::process::id()
}

/// 在 AI 网页上：文件交给网页，和拖进浏览器一样。
fn in_ai(mut h: HWND) -> bool {
    let mut name = [0u16; 32];
    while !h.is_invalid() {
        let n = unsafe { GetClassNameW(h, &mut name) } as usize;
        if name[..n] == *unsafe { AI_CLASS.as_wide() } {
            return true;
        }
        h = unsafe { GetAncestor(h, GA_PARENT) };
    }
    false
}

fn over(home: Home) -> bool {
    let mut p = POINT::default();
    unsafe {
        if GetCursorPos(&mut p).is_err() {
            return false;
        }
        let h = WindowFromPoint(p);
        !in_ai(h) && home(GetAncestor(h, GA_ROOT))
    }
}

#[implement(IDropSource)]
struct Source(Home);

impl IDropSource_Impl for Source_Impl {
    fn QueryContinueDrag(&self, escape: BOOL, _: MODIFIERKEYS_FLAGS) -> HRESULT {
        // 按下鼠标和键盘焦点都在网页的进程里，传到这里的状态不一定准，所以自己看一眼
        if escape.as_bool() || unsafe { GetAsyncKeyState(VK_ESCAPE.0 as i32) } < 0 {
            DRAGDROP_S_CANCEL
        } else if crate::win32::mouse_down() {
            S_OK
        } else if over(self.0) {
            DRAGDROP_S_CANCEL
        } else {
            DRAGDROP_S_DROP
        }
    }

    fn GiveFeedback(&self, _: DROPEFFECT) -> HRESULT {
        if !over(self.0) {
            return DRAGDROP_S_USEDEFAULTCURSORS;
        }
        unsafe { SetCursor(LoadCursorW(None, IDC_NO).ok()) };
        S_OK
    }
}

/// 和资源管理器给出的是同一种数据，所以各种程序都认得。
fn data(path: &Path) -> Result<IDataObject> {
    unsafe {
        let mut id = std::ptr::null_mut();
        SHParseDisplayName(&HSTRING::from(path.as_os_str()), None, &mut id, 0, None)?;
        let get = || {
            let mut item = std::ptr::null_mut();
            let folder: IShellFolder = SHBindToParent(id, Some(&mut item))?;
            folder.GetUIObjectOf(HWND::default(), &[item as *const _], None)
        };
        let data = get();
        CoTaskMemFree(Some(id as *const _));
        data
    }
}

/// 鼠标旁边跟着这个文件的图标。只是好看，做不到就只有鼠标自己的样子。
unsafe fn picture(window: HWND, path: &Path, data: &IDataObject) -> Result<()> {
    let side = 48 * GetDpiForWindow(window).max(96) as i32 / 96;
    let size = SIZE { cx: side, cy: side };
    let item: IShellItemImageFactory = SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None)?;
    let image = item.GetImage(size, SIIGBF_ICONONLY)?;
    let show = || {
        let helper: IDragSourceHelper = CoCreateInstance(&CLSID_DragDropHelper, None, CLSCTX_INPROC_SERVER)?;
        let how = SHDRAGIMAGE { sizeDragImage: size, ptOffset: POINT { x: side / 2, y: side - 6 }, hbmpDragImage: image, crColorKey: COLORREF(u32::MAX) };
        helper.InitializeFromBitmap(&how, data)
    };
    // 成功以后这张图归 Windows 管
    show().inspect_err(|_| {
        let _ = DeleteObject(image.into());
    })
}

/// 拖的是什么，决定对方能拿它做什么
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// 用户自己的文件：移动、复制都由对方和按键决定
    File,
    /// 应用或游戏的快捷方式：只能多放一份，面板上的留着
    Shortcut,
}

/// 在有消息循环的线程上调用，直到松手或取消才返回。
pub fn drag_out(window: isize, path: &Path, kind: Kind) -> io::Result<()> {
    drag(window, path, kind, ours).map_err(|e| io::Error::other(e.message()))
}

fn drag(window: isize, path: &Path, kind: Kind, home: Home) -> Result<()> {
    let path = &crate::files::native(path);
    // 轻轻一甩就松手的，等到这里时已经不用拖了
    if !crate::win32::mouse_down() {
        return Ok(());
    }
    unsafe {
        OleInitialize(None)?;
        let run = || {
            let source: IDropSource = Source(home).into();
            let data = data(path)?;
            let _ = picture(HWND(window as _), path, &data);
            let allowed = match kind {
                Kind::File => DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK,
                Kind::Shortcut => DROPEFFECT_COPY,
            };
            let mut effect = DROPEFFECT::default();
            DoDragDrop(&data, &source, allowed, &mut effect).ok()
        };
        let done = run();
        OleUninitialize();
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::win32::{mouse_down, place, SCREEN};
    use std::{path::PathBuf, sync::Mutex, thread, time::Duration};
    use windows::Win32::{
        Foundation::{LPARAM, LRESULT, POINTL, WPARAM},
        System::{
            Com::{DVASPECT_CONTENT, FORMATETC, TYMED_HGLOBAL},
            Ole::{IDropTarget, IDropTarget_Impl, RegisterDragDrop, ReleaseStgMedium, CF_HDROP},
        },
        UI::{
            Input::KeyboardAndMouse::{mouse_event, MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP},
            Shell::{DragQueryFileW, HDROP},
            WindowsAndMessaging::*,
        },
    };

    static ALLOWED: Mutex<Option<DROPEFFECT>> = Mutex::new(None);
    static GOT: Mutex<Vec<PathBuf>> = Mutex::new(vec![]);
    static HOME: Mutex<isize> = Mutex::new(0);

    fn home(h: HWND) -> bool {
        h.0 as isize == *HOME.lock().unwrap()
    }

    /// 装成资源管理器或聊天窗口，记下收到了什么
    #[implement(IDropTarget)]
    struct Target;
    impl IDropTarget_Impl for Target_Impl {
        fn DragEnter(&self, _: windows::core::Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
            *ALLOWED.lock().unwrap() = Some(unsafe { *e });
            unsafe { *e = DROPEFFECT_COPY };
            Ok(())
        }
        fn DragOver(&self, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
            unsafe { *e = DROPEFFECT_COPY };
            Ok(())
        }
        fn DragLeave(&self) -> Result<()> {
            Ok(())
        }
        fn Drop(&self, data: windows::core::Ref<IDataObject>, _: MODIFIERKEYS_FLAGS, _: &POINTL, e: *mut DROPEFFECT) -> Result<()> {
            let kind = FORMATETC { cfFormat: CF_HDROP.0, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: TYMED_HGLOBAL.0 as u32 };
            unsafe {
                *e = DROPEFFECT_COPY;
                let mut m = data.unwrap().GetData(&kind)?;
                let files = HDROP(m.u.hGlobal.0);
                for i in 0..DragQueryFileW(files, u32::MAX, None) {
                    let mut buf = [0u16; 600];
                    let n = DragQueryFileW(files, i, Some(&mut buf)) as usize;
                    GOT.lock().unwrap().push(String::from_utf16_lossy(&buf[..n]).into());
                }
                ReleaseStgMedium(&mut m);
            }
            Ok(())
        }
    }

    unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
        DefWindowProcW(h, m, w, l)
    }

    fn window(x: i32) -> HWND {
        let class = windows::core::w!("gd_drag");
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: class, ..Default::default() });
            let h = CreateWindowExW(WS_EX_TOPMOST, class, None, WS_POPUP, 0, 0, 0, 0, None, None, None, None).unwrap();
            place(h.0 as isize, crate::geometry::Rect { x, y: 200, w: 200, h: 200 }, true);
            h
        }
    }

    #[test]
    fn hands_over_the_real_file_and_never_deletes_it() {
        let _screen = SCREEN.lock().unwrap_or_else(|e| e.into_inner());
        let dir = std::env::temp_dir().join(format!("gd-drag-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("第 1 章 笔记.txt");
        std::fs::write(&file, "x").unwrap();
        unsafe { OleInitialize(None).unwrap() };
        let (panel, desk) = (window(200), window(600));
        *HOME.lock().unwrap() = panel.0 as isize;
        unsafe { RegisterDragDrop(desk, &IDropTarget::from(Target)).unwrap() };
        unsafe { RegisterDragDrop(panel, &IDropTarget::from(Target)).unwrap() };

        // 在面板上按下，走几步，在 to 松手
        let go = |to: i32, kind: Kind| {
            unsafe {
                SetCursorPos(300, 300).unwrap();
                mouse_event(MOUSEEVENTF_LEFTDOWN, 0, 0, 0, 0);
            }
            let hand = thread::spawn(move || unsafe {
                for i in 1..=10 {
                    thread::sleep(Duration::from_millis(40));
                    SetCursorPos(300 + (to - 300) * i / 10, 300 + i % 2).unwrap();
                }
                thread::sleep(Duration::from_millis(100));
                mouse_event(MOUSEEVENTF_LEFTUP, 0, 0, 0, 0);
            });
            thread::sleep(Duration::from_millis(20));
            assert!(mouse_down());
            drag(panel.0 as isize, &file, kind, home).unwrap();
            hand.join().unwrap();
            assert!(!mouse_down());
            std::mem::take(&mut *GOT.lock().unwrap())
        };
        assert_eq!(go(700, Kind::File), [file.clone()], "放到别的窗口，收到的是真实路径");
        assert_eq!(*ALLOWED.lock().unwrap(), Some(DROPEFFECT_COPY | DROPEFFECT_MOVE | DROPEFFECT_LINK));
        assert_eq!(go(700, Kind::Shortcut), [file.clone()]);
        assert_eq!(*ALLOWED.lock().unwrap(), Some(DROPEFFECT_COPY), "应用和游戏不让对方拿走");
        // 从数据库里拼出来的路径会混着 /，也要能拖
        let mixed = PathBuf::from(file.to_string_lossy().replace("\\第", "/第"));
        assert!(mixed.to_string_lossy().contains('/'));
        assert!(!crate::files::native(&mixed).to_string_lossy().contains('/'));
        assert!(file.exists());
        assert!(go(320, Kind::File).is_empty(), "放回面板等于没拖");
        // 已经松手了就不开始，不会卡住
        drag(panel.0 as isize, &file, Kind::File, home).unwrap();
        assert!(GOT.lock().unwrap().is_empty());
        assert!(drag(panel.0 as isize, &dir.join("没有.txt"), Kind::File, home).is_ok());
        // 面板里的 AI 网页是例外：文件交给它
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: AI_CLASS, ..Default::default() });
            let ai = CreateWindowExW(Default::default(), AI_CLASS, None, WS_CHILD | WS_VISIBLE, 0, 120, 200, 80, Some(panel), None, None, None).unwrap();
            let page = CreateWindowExW(Default::default(), windows::core::w!("gd_drag"), None, WS_CHILD | WS_VISIBLE, 0, 0, 200, 80, Some(ai), None, None, None).unwrap();
            assert!(in_ai(ai) && in_ai(page) && !in_ai(panel) && !in_ai(desk));
            RegisterDragDrop(page, &IDropTarget::from(Target)).unwrap();
            SetWindowPos(ai, None, 0, 60, 200, 140, SWP_NOZORDER).unwrap();
            SetWindowPos(page, None, 0, 0, 200, 140, SWP_NOZORDER).unwrap();
        }
        assert_eq!(go(320, Kind::File), [file.clone()], "放到 AI 网页上，网页收到文件");
        assert!(file.exists());
        for h in [panel, desk] {
            unsafe { DestroyWindow(h).unwrap() };
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}

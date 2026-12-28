//! AI 对话：Claude、ChatGPT、豆包和 DeepSeek，用户选哪个就打开哪个，各用自己的账号。
//!
//! 平时嵌在面板里：在面板窗口里另放一个网页视图，数据文件夹和 GlassDesk 自己的界面分开，也不经过 Tauri，
//! 所以网页没有任何能调用 GlassDesk 的办法。打开 AI 页之前不会创建它，也就不联网。
//! 只能用 Google 登录的情况，另开一个普通的 Edge 小窗口，GlassDesk 只负责打开、置顶、显示和隐藏。
//! 登录都由用户自己在网页里完成，这里不读网页内容，也不往网页里写东西。每一个的登录状态各放一个文件夹。
use crate::{dock::Dock, Store};
use glassdesk_core::{
    autohide::OpenedBy,
    drag_out::AI_CLASS,
    web::{choice, decide, edge_args, edge_exe, Ai, Go},
    win32,
};
use serde::{Deserialize, Serialize};
use std::{
    cell::{Cell, RefCell},
    path::PathBuf,
    process::{Child, Command},
    sync::{
        atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering::SeqCst},
        Arc, OnceLock,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager};
use webview2_com::{
    take_pwstr, ContentLoadingEventHandler, CreateCoreWebView2ControllerCompletedHandler, CreateCoreWebView2EnvironmentCompletedHandler,
    Microsoft::Web::WebView2::Win32::*, NavigationStartingEventHandler, NewWindowRequestedEventHandler, ProcessFailedEventHandler, TrySuspendCompletedHandler,
};
use windows::{
    core::{w, Interface, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, RECT, WPARAM},
        Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn},
        System::LibraryLoader::GetModuleHandleW,
        UI::{Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
};

// ---------- Edge 小窗口 ----------

#[derive(Default)]
struct Slot {
    /// 正在等 Edge 的窗口出来
    waiting: AtomicBool,
    pid: AtomicU32,
    window: AtomicIsize,
}

static SLOTS: [Slot; Ai::ALL.len()] = [const { Slot { waiting: AtomicBool::new(false), pid: AtomicU32::new(0), window: AtomicIsize::new(0) } }; Ai::ALL.len()];

fn slot(ai: Ai) -> &'static Slot {
    &SLOTS[ai as usize]
}

unsafe extern "system" fn add_edge(h: HWND, out: LPARAM) -> BOOL {
    let (pids, found) = &mut *(out.0 as *mut ([u32; 2], Vec<HWND>));
    let (mut pid, mut name, mut r) = (0, [0u16; 32], RECT::default());
    GetWindowThreadProcessId(h, Some(&mut pid));
    let n = GetClassNameW(h, &mut name) as usize;
    let own = GetWindow(h, GW_OWNER).map_or(true, |o| o.is_invalid());
    let big = GetWindowRect(h, &mut r).is_ok() && r.right - r.left > 100 && r.bottom - r.top > 100;
    if pid != 0 && pids.contains(&pid) && String::from_utf16_lossy(&name[..n]) == "Chrome_WidgetWin_1" && own && big && GetWindowTextLengthW(h) > 0 {
        found.push(h);
    }
    BOOL(1)
}

/// 这个 AI 的 Edge 进程开着的窗口，看得见的排前面。
fn edge_windows(ai: Ai) -> Vec<HWND> {
    let Some(dir) = edge_dir(ai) else { return vec![] };
    unsafe {
        // Edge 用数据文件夹的路径给自己留了一个记号，GlassDesk 重开之后也能靠它认出来
        let mark = FindWindowExW(Some(HWND_MESSAGE), None, w!("Chrome_MessageWindow"), &HSTRING::from(dir.as_os_str()));
        let mut pid = 0;
        if let Ok(m) = mark {
            GetWindowThreadProcessId(m, Some(&mut pid));
        }
        let mut out = ([pid, slot(ai).pid.load(SeqCst)], vec![]);
        if out.0 != [0, 0] {
            let _ = EnumWindows(Some(add_edge), LPARAM(&mut out as *mut _ as isize));
        }
        out.1.sort_by_key(|h| !IsWindowVisible(*h).as_bool());
        out.1
    }
}

fn edge_window(ai: Ai) -> Option<HWND> {
    let all = edge_windows(ai);
    // 登录时可能多弹一个窗口，一直认最早的那个
    let known = HWND(slot(ai).window.load(SeqCst) as *mut _);
    let h = if all.contains(&known) { known } else { *all.first()? };
    slot(ai).window.store(h.0 as isize, SeqCst);
    Some(h)
}

fn bring(h: HWND) {
    unsafe {
        let _ = ShowWindow(h, if IsIconic(h).as_bool() { SW_RESTORE } else { SW_SHOW });
        let _ = SetForegroundWindow(h);
    }
}

fn put_down(h: HWND) {
    let _ = unsafe { ShowWindow(h, SW_HIDE) };
}

fn data_dir() -> Option<PathBuf> {
    Some(PathBuf::from(std::env::var_os("LOCALAPPDATA")?).join("com.glassdesk.desktop"))
}

fn edge_dir(ai: Ai) -> Option<PathBuf> {
    Some(data_dir()?.join(format!("{}-edge", ai.id())))
}

fn chosen(app: &AppHandle) -> (Ai, bool) {
    let store = app.state::<Store>();
    let db = store.db();
    choice(db.get("ai").as_deref(), db.get("ai_edge").as_deref())
}

/// 换成别的 AI 时，把其他的 Edge 小窗口藏起来，登录和没写完的内容都还在。
fn put_down_others(ai: Option<Ai>) {
    for a in Ai::ALL.into_iter().filter(|a| Some(*a) != ai) {
        edge_window(a).into_iter().for_each(put_down);
    }
}

fn show_edge(ai: Ai) -> Result<(), String> {
    match edge_window(ai) {
        Some(h) => bring(h),
        None => open_edge(ai)?,
    }
    put_down_others(Some(ai));
    Ok(())
}

/// 用 Edge 小窗口的直接叫出来，其他的打开面板里的 AI 页。
pub fn open(app: &AppHandle) {
    match chosen(app) {
        (ai, true) => {
            if let Err(e) = show_edge(ai) {
                // 提示框要等人点，不能占着主线程
                thread::spawn(move || win32::alert(&e));
            }
        }
        _ => app.state::<Arc<Dock>>().open(OpenedBy::Focus, Some("ai")),
    }
}

fn open_edge(ai: Ai) -> Result<(), String> {
    let exe = edge_exe().ok_or_else(|| format!("这台电脑上没有找到 Microsoft Edge，{} 的小窗口要靠它打开", ai.name()))?;
    let dir = edge_dir(ai).ok_or("找不到存放登录状态的文件夹")?;
    if slot(ai).waiting.swap(true, SeqCst) {
        return Ok(());
    }
    let child = Command::new(exe).args(edge_args(ai, &dir)).spawn().map_err(|e| {
        slot(ai).waiting.store(false, SeqCst);
        format!("打不开 Edge：{e}")
    })?;
    thread::spawn(move || settle(ai, child));
    Ok(())
}

/// 等 Edge 的窗口出来，放到最上面。
fn settle(ai: Ai, mut child: Child) {
    slot(ai).pid.store(child.id(), SeqCst);
    let from = Instant::now();
    while from.elapsed() < Duration::from_secs(30) {
        if let Some(h) = edge_window(ai).filter(|h| unsafe { IsWindowVisible(*h).as_bool() }) {
            unsafe {
                let _ = SetWindowPos(h, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
                let _ = SetForegroundWindow(h);
            }
            break;
        }
        thread::sleep(Duration::from_millis(100));
    }
    slot(ai).waiting.store(false, SeqCst);
    let _ = child.wait();
    slot(ai).pid.store(0, SeqCst);
}

/// 正在用就藏起来，返回真；不在最前面或没开就什么也不做。
fn put_away(ai: Ai) -> bool {
    let using = |h: &HWND| unsafe { IsWindowVisible(*h).as_bool() && !IsIconic(*h).as_bool() && GetForegroundWindow() == *h };
    edge_window(ai).filter(using).map(put_down).is_some()
}

/// 快捷键：正在用就收起，否则叫出来。
pub fn toggle(app: &AppHandle) {
    let dock = app.state::<Arc<Dock>>();
    match chosen(app) {
        (ai, true) if put_away(ai) => {}
        (_, false) if dock.is_open() && WANTED.load(SeqCst) => dock.close(),
        _ => open(app),
    }
}

/// 从托盘里选了一个：记下来，然后打开。
pub fn pick(app: &AppHandle, ai: Ai) {
    let _ = app.state::<Store>().db().set("ai", ai.id());
    app.state::<Arc<Dock>>().notify();
    open(app);
}

/// 退出 GlassDesk 时在主线程调用，好让登录状态存好。藏着的 Edge 小窗口也关。
pub fn quit() {
    VIEWS.take().into_iter().for_each(View::close);
    for h in Ai::ALL.into_iter().flat_map(edge_windows) {
        let _ = unsafe { PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0)) };
    }
}

#[tauri::command(async)]
pub fn ai_window(app: AppHandle) -> Result<(), String> {
    show_edge(chosen(&app).0)
}

// ---------- 嵌在面板里的网页 ----------

/// AI 页在界面里留出的那一块，单位是 CSS 像素。
#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Frame {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
    /// 圆角
    r: f64,
    dark: bool,
}

#[derive(Clone, Serialize)]
struct Report {
    ai: &'static str,
    /// ready、failed，或者 google：点了 Google 或 Apple 登录
    state: &'static str,
    message: String,
}

struct View {
    ai: Ai,
    /// 套在网页外面的子窗口，用来定位置和切圆角
    host: HWND,
    web: Option<ICoreWebView2Controller>,
    /// 页面开始出现了；在这之前不显示，免得白一下
    ready: bool,
    /// 藏起来的次数，用来认出一直没再打开过的
    hidden: u32,
    /// 网页现在缩放到多大
    zoom: f64,
}

impl View {
    fn close(self) {
        unsafe {
            if let Some(w) = self.web {
                let _ = w.Close();
            }
            let _ = DestroyWindow(self.host);
        }
    }
}

thread_local! {
    // 都只在主线程上用
    static VIEWS: RefCell<Vec<View>> = const { RefCell::new(vec![]) };
    static NOW: Cell<Option<(Ai, RECT, i32)>> = const { Cell::new(None) };
    static DARK: Cell<bool> = const { Cell::new(true) };
    /// 小屏幕上网页跟着界面一起缩小
    static ZOOM: Cell<f64> = const { Cell::new(1.0) };
}
/// 面板现在停在内嵌的 AI 页上
static WANTED: AtomicBool = AtomicBool::new(false);

/// 对话正显示着。
pub fn shown() -> bool {
    WANTED.load(SeqCst)
}

static APP: OnceLock<AppHandle> = OnceLock::new();

fn tell(ai: Ai, state: &'static str, message: impl Into<String>) {
    if let Some(app) = APP.get() {
        let _ = app.emit_to("panel", "ai-state", Report { ai: ai.id(), state, message: message.into() });
    }
}

/// 在网页的回调里不能停下来等，也可能正拿着 VIEWS，所以取和放都尽量短。
fn view_of<T>(ai: Ai, f: impl FnOnce(&mut View) -> T) -> Option<T> {
    VIEWS.with(|v| v.borrow_mut().iter_mut().find(|v| v.ai == ai).map(f))
}

fn drop_view(ai: Ai) {
    let gone = VIEWS.with(|v| {
        let mut all = v.borrow_mut();
        all.iter().position(|v| v.ai == ai).map(|i| all.remove(i))
    });
    gone.into_iter().for_each(View::close);
}

fn fail(ai: Ai, why: &str) {
    drop_view(ai);
    tell(ai, "failed", format!("打不开网页：{why}"));
}

/// 把该显示的那个摆好，别的都藏起来。藏着的网页还开着，对话和没写完的字都在。
fn arrange() {
    let now = NOW.get();
    let list: Vec<_> = VIEWS.with(|v| v.borrow().iter().map(|v| (v.ai, v.host, v.web.clone(), v.ready)).collect());
    for (ai, host, web, ready) in list {
        unsafe {
            let was = IsWindowVisible(host).as_bool();
            match now.filter(|n| n.0 == ai && ready) {
                Some((_, r, round)) => {
                    let (w, h) = (r.right - r.left, r.bottom - r.top);
                    SetWindowRgn(host, Some(CreateRoundRectRgn(0, 0, w + 1, h + 1, 2 * round, 2 * round)), false);
                    let _ = SetWindowPos(host, Some(HWND_TOP), r.left, r.top, w, h, SWP_NOACTIVATE | SWP_SHOWWINDOW);
                    if let Some(web) = web {
                        // 只在屏幕换了的时候设，用户在网页里自己放大缩小过的就留着
                        let zoom = ZOOM.get();
                        if view_of(ai, |v| std::mem::replace(&mut v.zoom, zoom)) != Some(zoom) {
                            let _ = web.SetZoomFactor(zoom);
                        }
                        let _ = web.SetBounds(RECT { left: 0, top: 0, right: w, bottom: h });
                        let _ = web.SetIsVisible(true);
                        let _ = web.NotifyParentWindowPositionChanged();
                        // 指针碰到边缘自动展开时，用户可能正在别的程序里打字，不抢
                        if !was && GetForegroundWindow() == GetAncestor(host, GA_ROOT) {
                            let _ = web.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                        }
                    }
                }
                None if was => {
                    let _ = ShowWindow(host, SW_HIDE);
                    if let Some(web) = web {
                        let _ = web.SetIsVisible(false);
                        rest_later(ai);
                    }
                }
                None => {}
            }
        }
    }
}

/// 藏起来这么久没再看的网页先歇着，不占处理器，内存也还给系统。回答很少会写这么久
const REST_AFTER: Duration = Duration::from_secs(300);

/// 再打开时接着原来的地方，不用重新载入。
fn rest_later(ai: Ai) {
    let Some(turn) = view_of(ai, |v| {
        v.hidden += 1;
        v.hidden
    }) else {
        return;
    };
    thread::spawn(move || {
        thread::sleep(REST_AFTER);
        let Some(app) = APP.get() else { return };
        let _ = app.run_on_main_thread(move || {
            let web = view_of(ai, |v| (v.hidden == turn && !unsafe { IsWindowVisible(v.host) }.as_bool()).then(|| v.web.clone()).flatten()).flatten();
            if let Some(core) = web.and_then(|w| unsafe { w.CoreWebView2() }.ok()).and_then(|w| w.cast::<ICoreWebView2_3>().ok()) {
                let _ = unsafe { core.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(())))) };
            }
        });
    });
}

fn scaled(f: Frame, scale: f64) -> (RECT, i32) {
    let px = |v: f64| (v * scale).round() as i32;
    (RECT { left: px(f.x), top: px(f.y), right: px(f.x + f.w), bottom: px(f.y + f.h) }, px(f.r))
}

fn place(panel: HWND, ai: Ai, area: RECT, round: i32) {
    NOW.set(Some((ai, area, round)));
    if view_of(ai, |_| ()).is_none() {
        let Some(host) = make_host(panel) else { return tell(ai, "failed", "打不开网页") };
        VIEWS.with(|v| v.borrow_mut().push(View { ai, host, web: None, ready: false, hidden: 0, zoom: 1.0 }));
        unsafe { start_web(ai, host) };
    }
    arrange();
}

fn make_host(panel: HWND) -> Option<HWND> {
    unsafe extern "system" fn plain(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        DefWindowProcW(h, m, wp, lp)
    }
    unsafe {
        let instance = HINSTANCE(GetModuleHandleW(None).ok()?.0);
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), hInstance: instance, lpszClassName: AI_CLASS, ..Default::default() });
        CreateWindowExW(Default::default(), AI_CLASS, w!(""), WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, 400, 500, Some(panel), None, Some(instance), None).ok()
    }
}

/// 界面把 AI 页画好、滑动停下之后调用；大小变了再调一次。
#[tauri::command]
pub fn ai_show(app: AppHandle, frame: Frame) -> Result<(), String> {
    let _ = APP.set(app.clone());
    let (ai, edge) = chosen(&app);
    let window = app.get_webview_window("panel").ok_or("面板还没准备好")?;
    let dock = app.state::<Arc<Dock>>();
    if edge || !dock.is_open() {
        return Ok(());
    }
    WANTED.store(true, SeqCst);
    let (scale, zoom) = dock.scale().ok_or("找不到屏幕")?;
    let (area, round) = scaled(frame, scale);
    let panel = window.hwnd().map_err(|e| e.to_string())?.0 as isize;
    app.run_on_main_thread(move || {
        // 排到这里时可能已经收起了
        if WANTED.load(SeqCst) {
            DARK.set(frame.dark);
            ZOOM.set(zoom);
            put_down_others(None);
            place(HWND(panel as *mut _), ai, area, round);
        }
    })
    .map_err(|e| e.to_string())
}

/// 离开 AI 页或面板收起。网页只是藏起来。
pub fn hide(app: &AppHandle) {
    if WANTED.swap(false, SeqCst) {
        let _ = app.run_on_main_thread(|| {
            if !WANTED.load(SeqCst) {
                NOW.set(None);
                arrange();
            }
        });
    }
}

#[tauri::command]
pub fn ai_hide(app: AppHandle) {
    hide(&app);
}

/// 页面卡住或没连上网时重来；登录还在。
#[tauri::command]
pub fn ai_reload(app: AppHandle) -> Result<(), String> {
    let ai = chosen(&app).0;
    app.run_on_main_thread(move || drop_view(ai)).map_err(|e| e.to_string())
}

unsafe fn start_web(ai: Ai, host: HWND) {
    let Some(dir) = data_dir().map(|d| d.join(format!("{}-web", ai.id()))) else { return fail(ai, "找不到存放登录状态的文件夹") };
    // 网页的数据单独放，和 GlassDesk 自己的界面不共用
    let dir = HSTRING::from(dir.as_os_str());
    let ready = CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, env| {
        match (result, env) {
            (Ok(()), Some(env)) => {
                let made = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |result, web| {
                    let set = result.and_then(|()| web.ok_or_else(windows::core::Error::empty)).and_then(|w| set_up(ai, host, w));
                    if let Err(e) = set {
                        fail(ai, &e.message());
                    }
                    Ok(())
                }));
                if let Err(e) = env.CreateCoreWebView2Controller(host, &made) {
                    fail(ai, &e.message());
                }
            }
            (r, _) => fail(ai, &r.err().map(|e| e.message()).unwrap_or_default()),
        }
        Ok(())
    }));
    if let Err(e) = CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &dir, None, &ready) {
        fail(ai, &e.message());
    }
}

unsafe fn set_up(ai: Ai, host: HWND, view: ICoreWebView2Controller) -> windows::core::Result<()> {
    // 等它启动时，这一个可能已经被重来换掉了
    if view_of(ai, |v| v.host) != Some(host) {
        return view.Close();
    }
    let web = view.CoreWebView2()?;
    let s = web.Settings()?;
    // 网页和 GlassDesk 之间不留任何通道
    s.SetIsWebMessageEnabled(false)?;
    s.SetAreHostObjectsAllowed(false)?;
    s.SetAreDevToolsEnabled(false)?;
    // 不保存密码和填过的表单
    if let Ok(s) = s.cast::<ICoreWebView2Settings4>() {
        s.SetIsPasswordAutosaveEnabled(false)?;
        s.SetIsGeneralAutofillEnabled(false)?;
    }
    // 网页选了跟随系统时，深浅和面板一致
    if let Ok(profile) = web.cast::<ICoreWebView2_13>().and_then(|w| w.Profile()) {
        let _ = profile.SetPreferredColorScheme(if DARK.get() { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK } else { COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT });
    }
    let mut token = 0;
    let moving = NavigationStartingEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        let mut url = PWSTR::null();
        args.Uri(&mut url)?;
        let mut by_user = BOOL::default();
        args.IsUserInitiated(&mut by_user)?;
        if !follow(ai, &take_pwstr(url), by_user.as_bool()) {
            args.SetCancel(true)?;
        }
        Ok(())
    }));
    web.add_NavigationStarting(&moving, &mut token)?;
    let popup = NewWindowRequestedEventHandler::create(Box::new(move |web, args| {
        let (Some(web), Some(args)) = (web, args) else { return Ok(()) };
        args.SetHandled(true)?;
        let mut url = PWSTR::null();
        args.Uri(&mut url)?;
        let url = take_pwstr(url);
        let mut by_user = BOOL::default();
        args.IsUserInitiated(&mut by_user)?;
        // 要弹空白窗口的，多半是第三方登录
        if url == "about:blank" {
            tell(ai, "google", "");
        } else if follow(ai, &url, by_user.as_bool()) {
            web.Navigate(&HSTRING::from(url))?;
        }
        Ok(())
    }));
    web.add_NewWindowRequested(&popup, &mut token)?;
    let loading = ContentLoadingEventHandler::create(Box::new(move |_, args| {
        let mut error = BOOL::default();
        if let Some(args) = args {
            args.IsErrorPage(&mut error)?;
        }
        if !error.as_bool() {
            view_of(ai, |v| v.ready = true);
            tell(ai, "ready", "");
            arrange();
        } else if view_of(ai, |v| v.ready) == Some(false) {
            tell(ai, "failed", format!("连不上 {}，看看网络是不是断了", ai.name()));
        }
        Ok(())
    }));
    web.add_ContentLoading(&loading, &mut token)?;
    let crashed = ProcessFailedEventHandler::create(Box::new(move |web, args| {
        let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default();
        if let Some(args) = args {
            args.ProcessFailedKind(&mut kind)?;
        }
        match kind {
            COREWEBVIEW2_PROCESS_FAILED_KIND_BROWSER_PROCESS_EXITED => fail(ai, "网页组件退出了"),
            COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED => {
                if let Some(web) = web {
                    web.Reload()?;
                }
            }
            _ => {}
        }
        Ok(())
    }));
    web.add_ProcessFailed(&crashed, &mut token)?;
    view.SetIsVisible(true)?;
    web.Navigate(&HSTRING::from(ai.home()))?;
    view_of(ai, |v| v.web = Some(view));
    arrange();
    Ok(())
}

/// 返回真就在这里打开。别的网站只在用户自己点了的时候才交给浏览器。
unsafe fn follow(ai: Ai, url: &str, by_user: bool) -> bool {
    match decide(ai, url) {
        Go::Here => return true,
        Go::NoEmbed => tell(ai, "google", ""),
        Go::Browser if by_user => {
            ShellExecuteW(None, w!("open"), &HSTRING::from(url), None, None, SW_SHOWNORMAL);
        }
        Go::Browser | Go::Nowhere => {}
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wait(mut done: impl FnMut() -> bool) {
        for _ in 0..200 {
            if done() {
                return;
            }
            thread::sleep(Duration::from_millis(20));
        }
        panic!("等不到");
    }

    /// 两个测试都要动 LOCALAPPDATA 和最前面的窗口，一个一个来
    static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());

    unsafe extern "system" fn plain(h: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
        if m == WM_DESTROY {
            PostQuitMessage(0);
        }
        DefWindowProcW(h, m, wp, lp)
    }
    fn rect(h: HWND) -> (i32, i32, i32, i32) {
        let mut r = RECT::default();
        unsafe { GetWindowRect(h, &mut r) }.unwrap();
        (r.left, r.top, r.right, r.bottom)
    }
    fn seen(h: HWND) -> bool {
        unsafe { IsWindowVisible(h).as_bool() }
    }

    /// 网页没有任何通道能碰到 GlassDesk：不注入脚本，不开放对象，不收网页发来的消息，不替网页拦请求。
    #[test]
    fn the_page_gets_no_way_in() {
        let code = include_str!("ai.rs").split("#[cfg(test)]").next().unwrap();
        for way in ["AddScriptToExecute", "ExecuteScript", "AddHostObject", "WebMessageReceived", "PostWebMessage", "WebResourceRequested", "CookieManager", "with_webview"] {
            assert!(!code.contains(way), "{way}");
        }
        for off in ["SetIsWebMessageEnabled(false)", "SetAreHostObjectsAllowed(false)", "SetAreDevToolsEnabled(false)", "SetIsPasswordAutosaveEnabled(false)"] {
            assert!(code.contains(off), "{off}");
        }
        // Tauri 只认得自己建的三个窗口
        let allowed = include_str!("../capabilities/default.json");
        assert!(allowed.contains(r#""windows": ["pill", "panel", "bubble"]"#) && !allowed.contains("remote"));
    }

    #[test]
    fn sits_inside_the_panel_and_keeps_every_chat() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        unsafe {
            RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: w!("GdTestPanel"), ..Default::default() });
            let panel = CreateWindowExW(Default::default(), w!("GdTestPanel"), w!(""), WS_POPUP | WS_VISIBLE, 300, 100, 600, 800, None, None, None, None).unwrap();
            let add = |ai| {
                let host = make_host(panel).unwrap();
                VIEWS.with(|v| v.borrow_mut().push(View { ai, host, web: None, ready: false, hidden: 0, zoom: 1.0 }));
                host
            };
            let (claude, gpt) = (add(Ai::Claude), add(Ai::ChatGpt));
            let (area, round) = scaled(Frame { x: 20.0, y: 200.0, w: 400.0, h: 300.0, r: 16.0, dark: true }, 1.25);
            place(panel, Ai::Claude, area, round);
            assert!(!seen(claude), "页面出现之前不显示，免得白一下");
            view_of(Ai::Claude, |v| v.ready = true);
            view_of(Ai::ChatGpt, |v| v.ready = true);
            arrange();
            assert!(seen(claude) && !seen(gpt));
            assert_eq!(rect(claude), (325, 350, 825, 725));
            assert_eq!(GetParent(claude).unwrap(), panel);
            // 面板变宽，跟着变
            place(panel, Ai::Claude, RECT { left: 30, top: 250, right: 580, bottom: 780 }, 20);
            assert_eq!(rect(claude), (330, 350, 880, 880));
            // 换成 ChatGPT 再换回来，还是原来那个
            place(panel, Ai::ChatGpt, area, round);
            assert!(!seen(claude) && seen(gpt));
            place(panel, Ai::Claude, area, round);
            assert!(seen(claude) && !seen(gpt));
            // 收起面板只是藏起来
            NOW.set(None);
            arrange();
            assert!(!seen(claude) && !seen(gpt));
            place(panel, Ai::Claude, area, round);
            assert!(seen(claude));
            assert_eq!(view_of(Ai::Claude, |v| v.host), Some(claude));
            // 重来会换一个新的，别的不受影响
            drop_view(Ai::Claude);
            assert!(!IsWindow(Some(claude)).as_bool() && IsWindow(Some(gpt)).as_bool());
            VIEWS.take().into_iter().for_each(View::close);
            DestroyWindow(panel).unwrap();
        }
    }

    /// 没有 Edge 可以用，照着它的窗口类名和记号造一个假的
    #[test]
    fn finds_and_manages_the_edge_window() {
        let _one = ONE.lock().unwrap_or_else(|e| e.into_inner());
        std::env::set_var("LOCALAPPDATA", r"C:\某人\Local");
        assert_eq!(edge_window(Ai::ChatGpt), None);
        let fake = thread::spawn(|| unsafe {
            for name in [w!("Chrome_WidgetWin_1"), w!("Chrome_MessageWindow")] {
                RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: name, ..Default::default() });
            }
            let make = |class: PCWSTR, title: &str, style, w, parent| {
                CreateWindowExW(Default::default(), class, &HSTRING::from(title), style, 50, 60, w, 400, parent, None, None, None).unwrap()
            };
            let mark = edge_dir(Ai::ChatGpt).unwrap();
            make(w!("Chrome_MessageWindow"), mark.to_str().unwrap(), Default::default(), 0, Some(HWND_MESSAGE));
            // Edge 里还有这些不该认的：没有标题的、很小的
            make(w!("Chrome_WidgetWin_1"), "", WS_POPUP, 300, None);
            make(w!("Chrome_WidgetWin_1"), "小", WS_POPUP | WS_VISIBLE, 10, None);
            make(w!("Chrome_WidgetWin_1"), "ChatGPT", WS_POPUP | WS_VISIBLE, 480, None);
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                DispatchMessageW(&m);
            }
        });
        wait(|| edge_window(Ai::ChatGpt).is_some_and(seen));
        let h = edge_window(Ai::ChatGpt).unwrap();
        assert_eq!(rect(h), (50, 60, 530, 460));
        assert_eq!(edge_window(Ai::Claude), None, "别的 AI 不能认错");
        let child = Command::new("cmd").args(["/c", "exit"]).spawn().unwrap();
        settle(Ai::ChatGpt, child);
        assert_ne!(unsafe { GetWindowLongW(h, GWL_EXSTYLE) } as u32 & WS_EX_TOPMOST.0, 0, "置顶");
        wait(|| unsafe { GetForegroundWindow() == h });
        assert!(put_away(Ai::ChatGpt));
        assert!(!seen(h));
        assert_eq!(edge_window(Ai::ChatGpt), Some(h), "藏着也找得到");
        bring(h);
        assert!(seen(h));
        put_down_others(Some(Ai::Claude));
        assert!(!seen(h));
        quit();
        fake.join().unwrap();
        assert_eq!(edge_window(Ai::ChatGpt), None);
    }
}

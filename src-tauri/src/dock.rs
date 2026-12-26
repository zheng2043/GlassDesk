//! 挂件、面板和提醒气泡：放在哪、什么时候出现和收起，以及玻璃背景从哪来。
//!
//! 窗口本身完全透明，圆角、描边、阴影和滑动都画在网页里。玻璃的模糊来自展开前截下的一小张桌面，
//! 所以不受 Windows「失焦变纯色」和系统外框的影响；代价是背景不是逐帧实时的。
use crate::Store;
use glassdesk_core::{
    autohide::{AutoHide, Input, OpenedBy},
    db::Exam,
    drag_out::{drag_out, Kind},
    geometry::{self, Edge, Monitor, Rect, PANEL_MARGIN},
    remind,
    win32::{self, Fullscreen},
};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
        Arc, Condvar, Mutex, MutexGuard,
    },
    thread,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, WebviewUrl, WebviewWindow, WebviewWindowBuilder};
use webview2_com::{Microsoft::Web::WebView2::Win32::ICoreWebView2_3, TrySuspendCompletedHandler};
use windows_core::Interface;

/// 比网页里 180 毫秒的滑出动画略长
const SLIDE_OUT: Duration = Duration::from_millis(210);
/// 收起这么久以后才挂起网页内核，避免刚收起又展开时要等它恢复
const SUSPEND_AFTER: Duration = Duration::from_secs(20);
/// 停在桌面上这么多秒才弹提醒，切换窗口时一闪而过的桌面不算
const DESKTOP_SECONDS: u32 = 2;
/// 气泡自己会关；网页万一没响应，最迟这时也收走，不留一块点不动的透明区域
const BUBBLE_MAX: Duration = Duration::from_secs(60);
/// 截图每隔几个像素取一个点；后面还要模糊，不需要更细
const SAMPLE: i32 = 6;

#[derive(Clone, Serialize)]
pub struct Backdrop {
    /// 面板窗口背后的桌面，已经缩得很小
    image: String,
    /// 最亮的一片有多亮，0 到 255。文字颜色靠它保证看得清
    brightest: u8,
    darkest: u8,
}

#[derive(Clone, Serialize)]
pub struct Opened {
    section: Option<String>,
    /// 为空时用纯色背景
    backdrop: Option<Backdrop>,
}

#[derive(Clone, Serialize)]
pub struct Bubble {
    exam: Exam,
    edge: Edge,
    backdrop: Option<Backdrop>,
}

/// 显示在设置页最下面，出问题时一次就能看清原因。
#[derive(Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Health {
    glass: String,
    /// 展开后，窗口透明的角落是否真的露出了桌面
    see_through: Option<bool>,
    scale: f64,
}

struct Inner {
    open: bool,
    auto: AutoHide,
    zone: Rect,
    pill: Option<Rect>,
    fullscreen: Fullscreen,
    closed_at: Option<Instant>,
    suspended: bool,
    /// 面板上次取背景时排在最前面的窗口，换了就要重新取
    behind: isize,
    /// 连续看到桌面多少秒了
    desktop: u32,
    /// 正在显示的气泡，以及它是什么时候开始准备的
    bubble: Option<(Exam, Instant)>,
    last_bubble: Option<chrono::NaiveDateTime>,
    /// 网页可能比第一次展开加载得慢，留一份给它来取
    opened: Option<Opened>,
    health: Health,
    /// 正停在 AI 页，面板放大
    wide: bool,
}

pub struct Dock {
    app: AppHandle,
    pill: WebviewWindow,
    panel: WebviewWindow,
    pill_hwnd: isize,
    panel_hwnd: isize,
    build: u32,
    inner: Mutex<Inner>,
    wake: Condvar,
    /// 每次展开或收起加一，收起到一半又展开时，旧的隐藏动作看到数字变了就作罢
    motion: AtomicU64,
    /// 正按着挂件，它的位置由拖动决定
    pressed: AtomicBool,
    hold: AtomicBool,
    pinned: AtomicBool,
    started: Instant,
}

fn build_window(app: &AppHandle, label: &str, w: f64, h: f64) -> tauri::Result<WebviewWindow> {
    let window = WebviewWindowBuilder::new(app, label, WebviewUrl::App("index.html".into()))
        .title("GlassDesk")
        .decorations(false)
        .transparent(true)
        .shadow(false)
        .resizable(false)
        .maximizable(false)
        .minimizable(false)
        .always_on_top(true)
        .skip_taskbar(true)
        .visible(false)
        .focusable(label == "panel")
        .inner_size(w, h)
        .build()?;
    win32::no_system_frame(window.hwnd()?.0 as isize);
    // 窗口由我们自己显示，网页内核不知道，要单独告诉它开始绘制
    let _ = window.with_webview(|w| unsafe {
        let _ = w.controller().SetIsVisible(true);
    });
    Ok(window)
}

impl Dock {
    pub fn create(app: &AppHandle) -> tauri::Result<Arc<Dock>> {
        let pill = build_window(app, "pill", 52.0, 104.0)?;
        let panel = build_window(app, "panel", 408.0 + 2.0 * PANEL_MARGIN, 720.0 + 2.0 * PANEL_MARGIN)?;
        let (pill_hwnd, panel_hwnd) = (pill.hwnd()?.0 as isize, panel.hwnd()?.0 as isize);
        Ok(Arc::new(Dock {
            app: app.clone(),
            pill,
            panel,
            pill_hwnd,
            panel_hwnd,
            build: win32::build_number(),
            inner: Mutex::new(Inner {
                open: false,
                auto: AutoHide::new(OpenedBy::FileDrag),
                zone: Rect { x: 0, y: 0, w: 0, h: 0 },
                pill: None,
                fullscreen: Fullscreen::No,
                closed_at: None,
                suspended: false,
                behind: 0,
                desktop: 0,
                bubble: None,
                last_bubble: None,
                opened: None,
                health: Health::default(),
                wide: false,
            }),
            wake: Condvar::new(),
            motion: AtomicU64::new(0),
            pressed: AtomicBool::new(false),
            hold: AtomicBool::new(false),
            pinned: AtomicBool::new(false),
            started: Instant::now(),
        }))
    }

    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn setting(&self, key: &str) -> Option<String> {
        self.app.state::<Store>().db().get(key)
    }

    /// 当前该停靠的屏幕、边和上下位置。
    fn place(&self) -> Option<(Monitor, Edge, f64)> {
        let edge = Edge::parse(self.setting("edge").as_deref().unwrap_or("right"));
        let pos = self.setting("pill_pos").and_then(|v| v.parse().ok()).unwrap_or(0.4);
        let screen = self.setting("pill_monitor");
        geometry::chosen_monitor(&win32::monitors(), edge, screen.as_deref()).map(|m| (m, edge, pos))
    }

    pub fn build(&self) -> u32 {
        self.build
    }

    pub fn opened(&self) -> Option<Opened> {
        self.lock().opened.clone()
    }

    pub fn health(&self) -> Health {
        self.lock().health.clone()
    }

    /// 截下 `area` 背后的桌面。用户选了纯色或截图失败时没有。
    /// 玻璃是自己画的，所以不看系统的「透明效果」开关，只看 GlassDesk 自己的设置。
    fn glass(&self, area: Rect) -> Result<Backdrop, &'static str> {
        if self.setting("glass").as_deref() == Some("solid") {
            return Err("已选纯色");
        }
        let (w, h) = ((area.w / SAMPLE).max(1), (area.h / SAMPLE).max(1));
        win32::capture(area, w, h).map(|px| backdrop_image(&px, w, h)).ok_or("截取背景失败")
    }

    /// 面板用的背景，顺便记下诊断信息。
    fn backdrop(&self, area: Rect) -> Option<Backdrop> {
        let began = Instant::now();
        let result = self.glass(area);
        let mut s = self.lock();
        s.behind = win32::foreground();
        s.health.glass = match &result {
            Ok(b) => format!(
                "玻璃 {} ms，亮度 {}–{}，系统透明效果{}",
                began.elapsed().as_millis(),
                b.darkest,
                b.brightest,
                if win32::transparency_enabled() { "开" } else { "关" }
            ),
            Err(why) => format!("纯色（{why}）"),
        };
        result.ok()
    }

    pub fn open(self: &Arc<Self>, by: OpenedBy, section: Option<&str>) {
        // 独占全屏的游戏里弹窗会把游戏切回桌面
        if win32::fullscreen() == Fullscreen::Exclusive {
            return;
        }
        let Some((monitor, edge, pos)) = self.place() else { return };
        self.close_bubble();
        let was_open = {
            let mut s = self.lock();
            let was = s.open;
            // 已经展开时，拖文件不能把「点到别处才收起」降级
            if !was || by == OpenedBy::Focus {
                s.auto = AutoHide::new(by);
            }
            s.open = true;
            s.zone = geometry::keep_open_zone(&monitor, edge, pos, s.wide);
            s.suspended = false;
            s.health.scale = monitor.scale;
            was
        };
        if was_open {
            let _ = self.panel.emit_to("panel", "panel-section", section);
        } else {
            self.motion.fetch_add(1, SeqCst);
            self.set_rendering(true);
            // 先收走挂件和上一次的面板，别把它们也截进背景里
            win32::hide(self.pill_hwnd);
            win32::hide(self.panel_hwnd);
            win32::next_frame();
            let area = geometry::panel_window(&monitor, edge, pos, self.lock().wide);
            let backdrop = self.backdrop(area);
            let corner = win32::capture(Rect { w: 4, h: 4, ..area }, 1, 1);
            win32::place(self.panel_hwnd, area, true);
            let opened = Opened { section: section.map(Into::into), backdrop };
            self.lock().opened = Some(opened.clone());
            let _ = self.panel.emit_to("panel", "panel-opened", opened);
            self.check_corner(area, corner);
        }
        if by == OpenedBy::Focus {
            win32::focus(self.panel_hwnd);
        }
        self.wake.notify_all();
    }

    /// 面板窗口最外面的角落应当完全透明：展开前后截到的颜色该是一样的。
    fn check_corner(self: &Arc<Self>, area: Rect, before: Option<Vec<u8>>) {
        let dock = self.clone();
        let turn = self.motion.load(SeqCst);
        thread::spawn(move || {
            thread::sleep(Duration::from_millis(600));
            let after = win32::capture(Rect { w: 4, h: 4, ..area }, 1, 1);
            if let (Some(a), Some(b)) = (before, after) {
                if dock.motion.load(SeqCst) == turn {
                    let same = a.iter().zip(&b).take(3).all(|(a, b)| a.abs_diff(*b) < 24);
                    dock.lock().health.see_through = Some(same);
                }
            }
        });
    }

    pub fn close(self: &Arc<Self>) {
        {
            let mut s = self.lock();
            if !s.open {
                return;
            }
            s.open = false;
            s.closed_at = Some(Instant::now());
            s.opened = None;
        }
        // 嵌在里面的网页不会跟着滑出去，先藏起来
        crate::ai::hide(&self.app);
        self.hold.store(false, SeqCst);
        let _ = self.panel.emit_to("panel", "panel-closed", ());
        let turn = self.motion.fetch_add(1, SeqCst) + 1;
        let dock = self.clone();
        thread::spawn(move || {
            thread::sleep(SLIDE_OUT);
            if dock.motion.load(SeqCst) == turn {
                win32::hide(dock.panel_hwnd);
                dock.show_pill();
            }
        });
    }

    fn closed_within(&self, time: Duration) -> bool {
        self.lock().closed_at.is_some_and(|t| t.elapsed() < time)
    }

    pub fn is_open(&self) -> bool {
        self.lock().open
    }

    /// 快捷键用。
    pub fn toggle(self: &Arc<Self>) {
        if self.is_open() {
            self.close();
        } else {
            self.open(OpenedBy::Focus, None);
        }
    }

    /// 点托盘图标会先让面板失焦收起，紧接着的这次点击不该又把它打开。
    pub fn toggle_from_tray(self: &Arc<Self>) {
        if self.is_open() || !self.closed_within(Duration::from_millis(400)) {
            self.toggle();
        }
    }

    pub fn set_hold(&self, on: bool) {
        self.hold.store(on, SeqCst);
    }

    /// 收起时也记着，下次展开直接是这个大小。
    pub fn set_wide(self: &Arc<Self>, on: bool) {
        let changed = std::mem::replace(&mut self.lock().wide, on) != on;
        if changed && self.is_open() {
            self.relayout();
        }
    }

    /// 从面板里打开了别的程序：让开，除非用户把面板固定住了。
    pub fn step_aside(self: &Arc<Self>) {
        if !self.pinned.load(SeqCst) {
            self.close();
        }
    }

    /// 把文件从面板拖出去，直到松手才返回。拖放要在界面线程上进行。
    pub fn drag_out(&self, path: PathBuf, kind: Kind) -> Result<(), String> {
        let (done, wait) = std::sync::mpsc::channel();
        let window = self.panel_hwnd;
        let run = move || done.send(drag_out(window, &path, kind)).unwrap_or_default();
        self.app.run_on_main_thread(run).map_err(|e| e.to_string())?;
        wait.recv().map_err(|e| e.to_string())?.map_err(|e| format!("拖不出去：{e}"))
    }

    pub fn set_pinned(&self, on: bool) {
        self.pinned.store(on, SeqCst);
    }

    /// 在挂件上按下鼠标后调用，直到松开才返回。没怎么动就是点击，展开面板；动了就是拖动，挂件跟着走。
    pub fn press(self: &Arc<Self>, section: Option<&str>) {
        if self.is_open() || self.pressed.swap(true, SeqCst) {
            return;
        }
        let dragged = self.follow_mouse();
        self.pressed.store(false, SeqCst);
        if !dragged {
            self.open(OpenedBy::Focus, section);
        }
    }

    fn follow_mouse(&self) -> bool {
        let scale = self.place().map_or(1.0, |(m, ..)| m.scale);
        let dragging = win32::follow_mouse(self.pill_hwnd, scale, || self.close_bubble());
        if dragging {
            self.drop_pill();
        }
        dragging
    }

    /// 松手后记住位置，再滑到最近的屏幕边上。
    fn drop_pill(&self) {
        let Some(now) = win32::window_rect(self.pill_hwnd) else { return };
        let Some((m, edge, pos)) = geometry::dock_at(&win32::monitors(), now) else { return };
        {
            let store = self.app.state::<Store>();
            let db = store.db();
            let side = if edge == Edge::Left { "left" } else { "right" };
            for (key, value) in [("edge", side), ("pill_pos", &format!("{pos:.4}")), ("pill_monitor", &m.name())] {
                if let Err(e) = db.set(key, value) {
                    eprintln!("没能记住挂件的位置：{e}");
                }
            }
        }
        self.notify();
        let to = geometry::pill_rect(&m, edge, pos);
        const STEPS: i32 = 14;
        for i in 1..=STEPS {
            let left = 1.0 - f64::from(i) / f64::from(STEPS);
            let part = |from: i32, to: i32| to + (f64::from(from - to) * left.powi(3)).round() as i32;
            win32::place(self.pill_hwnd, Rect { x: part(now.x, to.x), y: part(now.y, to.y), ..to }, true);
            thread::sleep(Duration::from_millis(12));
        }
        // 换到缩放比例不同的屏幕时，系统会自己改一次窗口大小，等它改完再摆一次
        thread::sleep(Duration::from_millis(60));
        self.lock().pill = Some(to);
        win32::place(self.pill_hwnd, to, true);
    }

    /// 停靠位置改变后重新摆放。
    pub fn relayout(self: &Arc<Self>) {
        let Some((m, edge, pos)) = self.place() else { return };
        let open = {
            let mut s = self.lock();
            s.pill = None;
            s.zone = geometry::keep_open_zone(&m, edge, pos, s.wide);
            s.open.then_some(s.wide)
        };
        if let Some(wide) = open {
            win32::place(self.panel_hwnd, geometry::panel_window(&m, edge, pos, wide), true);
            self.refresh_backdrop();
        } else {
            self.show_pill();
        }
    }

    /// 面板开着时重新取背景：截图的一瞬间让截图看不到面板，屏幕上照常显示。
    pub fn refresh_backdrop(self: &Arc<Self>) {
        let Some((m, edge, pos)) = self.place().filter(|_| self.is_open()) else { return };
        if !win32::hide_from_capture(self.panel_hwnd, true) {
            return;
        }
        win32::next_frame();
        let wide = self.lock().wide;
        let backdrop = self.backdrop(geometry::panel_window(&m, edge, pos, wide));
        win32::hide_from_capture(self.panel_hwnd, false);
        let _ = self.panel.emit_to("panel", "panel-backdrop", backdrop);
    }

    fn show_pill(&self) {
        let Some((m, edge, pos)) = self.place() else { return };
        let rect = geometry::pill_rect(&m, edge, pos);
        let mut s = self.lock();
        if s.open || s.fullscreen != Fullscreen::No {
            return;
        }
        s.pill = Some(rect);
        // 摆放窗口要等主线程处理消息，拿着锁会互相等死
        drop(s);
        win32::place(self.pill_hwnd, rect, true);
    }

    /// 面板看不见时让网页内核停止绘制，再过一会儿整个挂起，把内存还给系统。
    fn set_rendering(&self, on: bool) {
        let _ = self.panel.with_webview(move |w| unsafe {
            let c = w.controller();
            let _ = c.SetIsVisible(on);
            if !on {
                if let Ok(core) = c.CoreWebView2().and_then(|v| v.cast::<ICoreWebView2_3>()) {
                    let _ = core.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(|_, _| Ok(()))));
                }
            }
        });
    }

    /// 后台循环：展开时盯着鼠标和焦点，收起时每秒看一眼全屏和屏幕变化。
    pub fn start(self: &Arc<Self>) {
        self.show_pill();
        let dock = self.clone();
        thread::spawn(move || loop {
            if dock.is_open() {
                thread::sleep(Duration::from_millis(80));
                dock.watch_open();
            } else {
                dock.watch_closed();
                let guard = dock.lock();
                if !guard.open {
                    let _ = dock.wake.wait_timeout(guard, Duration::from_secs(1));
                }
            }
        });
    }

    fn watch_open(self: &Arc<Self>) {
        // 在 AI 网页里选文件时弹的窗口属于面板，不算离开
        let front = win32::owner_of(win32::foreground());
        let (close, moved_behind) = {
            let mut s = self.lock();
            let zone = s.zone;
            let close = s.auto.tick(Input {
                now_ms: self.started.elapsed().as_millis() as u64,
                cursor_inside: win32::cursor_pos().is_some_and(|(x, y)| zone.contains(x, y)),
                focused: front == self.panel_hwnd,
                hold: self.hold.load(SeqCst),
                pinned: self.pinned.load(SeqCst),
                mouse_down: win32::mouse_down(),
            });
            let changed = s.behind != front && front != self.panel_hwnd && front != 0;
            if changed {
                s.behind = front;
            }
            (close, changed)
        };
        if close || win32::fullscreen() == Fullscreen::Exclusive {
            self.close();
        } else if moved_behind {
            // 固定面板后切换了别的窗口，等它显示出来再更新玻璃背后的画面
            thread::sleep(Duration::from_millis(250));
            self.refresh_backdrop();
        }
    }

    fn watch_closed(self: &Arc<Self>) {
        let fullscreen = win32::fullscreen();
        let rect = self.place().map(|(m, edge, pos)| geometry::pill_rect(&m, edge, pos));
        let (changed, moved, suspend) = {
            let mut s = self.lock();
            let changed = s.fullscreen != fullscreen;
            s.fullscreen = fullscreen;
            let suspend = !s.open && !s.suspended && s.closed_at.unwrap_or(self.started).elapsed() > SUSPEND_AFTER;
            s.suspended |= suspend;
            (changed, s.pill != rect, suspend)
        };
        if self.pressed.load(SeqCst) {
            return;
        }
        if fullscreen != Fullscreen::No {
            if changed {
                win32::hide(self.pill_hwnd);
                self.close_bubble();
            }
        } else if (changed || moved) && !win32::is_visible(self.panel_hwnd) {
            self.show_pill();
        }
        if suspend {
            self.set_rendering(false);
        }
        self.watch_desktop(fullscreen == Fullscreen::No && win32::is_desktop(win32::foreground()));
    }

    /// 每秒一次。用户刚切回桌面时，看看有没有考试该提醒。
    fn watch_desktop(&self, on_desktop: bool) {
        let (just_back, stuck) = {
            let mut s = self.lock();
            s.desktop = if on_desktop { s.desktop.saturating_add(1) } else { 0 };
            let stuck = s.bubble.as_ref().is_some_and(|(_, t)| t.elapsed() > BUBBLE_MAX);
            (s.desktop == DESKTOP_SECONDS && s.bubble.is_none(), stuck)
        };
        if stuck {
            self.close_bubble();
        }
        if !just_back || self.setting("bubble").as_deref() == Some("off") {
            return;
        }
        let exams = self.app.state::<Store>().db().exams().unwrap_or_default();
        let now = chrono::Local::now().naive_local();
        let last = self.lock().last_bubble;
        let Some(exam) = remind::pick(&exams, now, last) else { return };
        self.lock().bubble = Some((exam.clone(), Instant::now()));
        // 用的时候才建这个窗口，平时不占内存。它加载好后会来调用 bubble_ready
        if let Err(e) = build_window(&self.app, "bubble", 316.0, 128.0) {
            eprintln!("气泡没能打开：{e}");
            self.lock().bubble = None;
        }
    }

    /// 气泡的网页加载好了：再确认一次时机合适，摆到挂件旁边并显示。返回空表示这次不提醒。
    pub fn bubble_ready(&self) -> Option<Bubble> {
        let window = self.app.get_webview_window("bubble")?;
        let hwnd = window.hwnd().ok()?.0 as isize;
        let exam = self.lock().bubble.as_ref().map(|(e, _)| e.clone());
        let busy = self.is_open() || self.pressed.load(SeqCst) || win32::fullscreen() != Fullscreen::No;
        let spot = self.place().filter(|_| !busy && win32::is_desktop(win32::foreground()));
        let (Some(exam), Some((m, edge, pos))) = (exam, spot) else {
            self.close_bubble();
            return None;
        };
        let area = geometry::bubble_window(&m, edge, pos);
        let backdrop = self.glass(area).ok();
        win32::place(hwnd, area, true);
        let now = chrono::Local::now().naive_local();
        self.lock().last_bubble = Some(now);
        if let Some(id) = exam.id {
            let _ = self.app.state::<Store>().db().mark_reminded(id, &now.date().to_string());
        }
        Some(Bubble { exam, edge, backdrop })
    }

    pub fn close_bubble(&self) {
        self.lock().bubble = None;
        if let Some(w) = self.app.get_webview_window("bubble") {
            let _ = w.destroy();
        }
    }

    pub fn notify(&self) {
        let _ = self.pill.emit("state-changed", ());
    }
}

/// 截图转成能直接放进 CSS 的 BMP，并找出最亮和最暗的一片。
fn backdrop_image(px: &[u8], w: i32, h: i32) -> Backdrop {
    let mut bmp = Vec::with_capacity(54 + px.len());
    bmp.extend(b"BM");
    bmp.extend((54 + px.len() as u32).to_le_bytes());
    bmp.extend([0; 4]);
    bmp.extend(54u32.to_le_bytes());
    bmp.extend(40u32.to_le_bytes());
    bmp.extend(w.to_le_bytes());
    bmp.extend((-h).to_le_bytes());
    bmp.extend(1u16.to_le_bytes());
    bmp.extend(24u16.to_le_bytes());
    bmp.extend([0; 24]);
    bmp.extend(px);

    // 按模糊后的尺度看亮度：每 10×10 个点取平均
    let stride = win32::stride(w);
    let (mut brightest, mut darkest) = (0u8, 255u8);
    for y in (0..h).step_by(10) {
        for x in (0..w).step_by(10) {
            let (mut sum, mut n) = (0u32, 0u32);
            for yy in y..(y + 10).min(h) {
                for xx in x..(x + 10).min(w) {
                    let i = (yy * stride + xx * 3) as usize;
                    sum += (px[i] as u32 * 7 + px[i + 1] as u32 * 72 + px[i + 2] as u32 * 21) / 100;
                    n += 1;
                }
            }
            let v = (sum / n) as u8;
            brightest = brightest.max(v);
            darkest = darkest.min(v);
        }
    }
    use base64::Engine;
    let image = format!("data:image/bmp;base64,{}", base64::engine::general_purpose::STANDARD.encode(bmp));
    Backdrop { image, brightest, darkest }
}

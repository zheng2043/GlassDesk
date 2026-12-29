//! 挂件、面板和提醒气泡：放在哪、什么时候出现和收起，以及玻璃背景从哪来。
//!
//! 窗口本身完全透明，圆角、描边、阴影和滑动都画在网页里。玻璃的模糊来自展开前截下的一小张桌面，
//! 所以不受 Windows「失焦变纯色」和系统外框的影响；代价是背景不是逐帧实时的。
use crate::Store;
use glassdesk_core::{
    autohide::{AutoHide, Input, OpenedBy},
    db::Exam,
    drag_out::{drag_out, Kind},
    geometry::{self, Edge, Layout, Monitor, Rect, Shape, Spot, PANEL_MARGIN},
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

/// 面板缩回气泡要多久，和网页里的 `SHUT` 一样
const SHRINK: Duration = Duration::from_millis(340);
/// 展开时网页最迟这时画好了气泡，挂件一定可以收走了
const HAND_OVER: Duration = Duration::from_millis(500);
/// 再过这么久面板一定长好了，窗口只留面板那一块
const GROWN: Duration = Duration::from_millis(350);
/// 松手这么久还没停稳，多半是网页没回话，后台自己收尾
const DROPPED: Duration = Duration::from_millis(1500);
/// 面板开着时，每隔这么多次检查才看一眼屏幕有没有变，大约一秒
const SCREEN_EVERY: u32 = 12;
/// 收起这么久以后才挂起网页内核，避免刚收起又展开时要等它恢复
const SUSPEND_AFTER: Duration = Duration::from_secs(20);
/// 停在桌面上这么多秒才弹提醒，切换窗口时一闪而过的桌面不算
const DESKTOP_SECONDS: u32 = 2;
/// 气泡自己会关；网页万一没响应，最迟这时也收走，不留一块点不动的透明区域
const BUBBLE_MAX: Duration = Duration::from_secs(60);
/// 背景这么久以内取的，AI 弹出来时不用重新取
const FRESH: Duration = Duration::from_secs(3);
/// 截图每隔几个像素取一个点；后面还要模糊，不需要更细
const SAMPLE: i32 = 6;

/// 最亮和最暗的一片有多亮，0 到 255。文字颜色靠它保证看得清
#[derive(Clone, Copy, Serialize)]
pub struct Light {
    brightest: u8,
    darkest: u8,
}

#[derive(Clone, Serialize)]
pub struct Backdrop {
    /// 窗口背后的桌面，已经缩得很小
    image: String,
    /// 面板平时那一块
    #[serde(flatten)]
    light: Light,
    /// AI 在导航下面时，面板变大后的那一块
    wide: Option<Light>,
    /// 旁边那块 AI
    beside: Option<Light>,
}

#[derive(Clone, Copy, Serialize)]
struct Block {
    x: f64,
    y: f64,
    w: f64,
    h: f64,
}

/// 挂件的圆气泡在哪里：中心离窗口左上角多远，`rest` 是靠在屏幕边时的横坐标
#[derive(Clone, Copy, Serialize)]
struct Ball {
    x: f64,
    rest: f64,
    y: f64,
}

/// 窗口里每一块在哪里，单位是 CSS 像素
#[derive(Clone, Serialize)]
pub struct Blocks {
    window: Block,
    narrow: Block,
    wide: Block,
    beside: Option<Block>,
    ball: Ball,
    /// 面板靠着左边，AI 往右弹
    left: bool,
    /// 按着图钉拖过，没挨着挂件
    free: bool,
}

impl Blocks {
    fn new(l: &Layout, m: &Monitor, at: &Spot) -> Blocks {
        let scale = m.scale;
        let css = |r: Rect| Block { x: f64::from(r.x) / scale, y: f64::from(r.y) / scale, w: f64::from(r.w) / scale, h: f64::from(r.h) / scale };
        let part = |r: Rect| css(l.inside(r));
        let ((x, y), (rest, _)) = (geometry::ball(m, at.edge, at.pos, true), geometry::ball(m, at.edge, at.pos, false));
        let ball = part(Rect { x, y, w: rest - x, h: 0 });
        Blocks { window: part(l.window), narrow: part(l.narrow), wide: part(l.wide), beside: l.beside.map(part), ball: Ball { x: ball.x, rest: ball.x + ball.w, y: ball.y }, left: l.side == Edge::Left, free: at.panel.is_some() }
    }
}

#[derive(Clone, Serialize)]
pub struct Opened {
    section: Option<String>,
    /// 为空时用纯色背景
    backdrop: Option<Backdrop>,
    blocks: Blocks,
    /// 从挂件展开时，气泡那时是不是飘在外面；没看见挂件时为空
    floating: Option<bool>,
}

#[derive(Clone, Serialize)]
pub struct Bubble {
    exam: Exam,
    edge: Edge,
    backdrop: Option<Backdrop>,
}

struct Inner {
    open: bool,
    auto: AutoHide,
    zone: Rect,
    /// 比 zone 大一圈，鼠标离开它就收起
    near: Rect,
    pill: Option<Rect>,
    fullscreen: Fullscreen,
    closed_at: Option<Instant>,
    suspended: bool,
    /// 面板上次取背景时排在最前面的窗口，换了就要重新取
    behind: isize,
    /// 那时是什么时候
    taken: Option<Instant>,
    /// 连续看到桌面多少秒了
    desktop: u32,
    /// 正在显示的气泡，以及它是什么时候开始准备的
    bubble: Option<(Exam, Instant)>,
    last_bubble: Option<chrono::NaiveDateTime>,
    /// 网页可能比第一次展开加载得慢，留一份给它来取
    opened: Option<Opened>,
    /// AI 在哪里。收起时也记着，下次展开直接是这个样子
    shape: Shape,
    /// 正在动时窗口留出的那一块
    way: Option<Rect>,
    /// 上次看到的鼠标位置和按键时刻，用来看出正在打字
    input: (Option<(i32, i32)>, u32),
    /// 还没做完第一次设置
    welcome: bool,
    /// 开着时检查过多少次
    ticks: u32,
    /// 按着图钉拖过的面板停在哪里
    free: Option<(f64, f64)>,
    /// 拖动面板时，最后一次看到还按着鼠标
    held: Option<Instant>,
    /// 面板现在按哪块地方、哪个大小摆的
    laid: Option<(Rect, f64)>,
    /// 三个窗口里的网页现在缩放到多大
    zoom: f64,
}

pub struct Dock {
    app: AppHandle,
    pill: WebviewWindow,
    panel: WebviewWindow,
    pill_hwnd: isize,
    panel_hwnd: isize,
    inner: Mutex<Inner>,
    wake: Condvar,
    /// 每次展开或收起加一，收起到一半又展开时，旧的隐藏动作看到数字变了就作罢
    motion: AtomicU64,
    /// 正按着挂件，它的位置由拖动决定
    pressed: AtomicBool,
    /// 气泡飘在外面，挂件的整个窗口都留着
    floating: AtomicBool,
    /// 正拖着面板
    dragging: AtomicBool,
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
        let pill = build_window(app, "pill", 76.0, 108.0)?;
        let panel = build_window(app, "panel", 408.0 + 2.0 * PANEL_MARGIN, 720.0 + 2.0 * PANEL_MARGIN)?;
        let (pill_hwnd, panel_hwnd) = (pill.hwnd()?.0 as isize, panel.hwnd()?.0 as isize);
        // 这两个窗口都会被切掉一部分
        win32::never_draw_frame(pill_hwnd);
        win32::never_draw_frame(panel_hwnd);
        Ok(Arc::new(Dock {
            app: app.clone(),
            pill,
            panel,
            pill_hwnd,
            panel_hwnd,
            inner: Mutex::new(Inner {
                open: false,
                auto: AutoHide::new(),
                zone: Rect { x: 0, y: 0, w: 0, h: 0 },
                near: Rect { x: 0, y: 0, w: 0, h: 0 },
                pill: None,
                fullscreen: Fullscreen::No,
                closed_at: None,
                suspended: false,
                behind: 0,
                taken: None,
                desktop: 0,
                bubble: None,
                last_bubble: None,
                opened: None,
                shape: Shape::Off,
                way: None,
                input: (None, 0),
                welcome: false,
                ticks: 0,
                free: None,
                held: None,
                laid: None,
                zoom: 1.0,
            }),
            wake: Condvar::new(),
            motion: AtomicU64::new(0),
            pressed: AtomicBool::new(false),
            floating: AtomicBool::new(false),
            dragging: AtomicBool::new(false),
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

    /// 现在用哪块屏幕，挂件和面板停在上面哪里。
    fn place(&self) -> Option<(Monitor, Spot)> {
        let edge = Edge::parse(self.setting("edge").as_deref().unwrap_or("right"));
        let pos = self.setting("pill_pos").and_then(|v| v.parse().ok()).unwrap_or(0.4);
        let screen = self.setting("pill_monitor");
        geometry::chosen_monitor(&win32::monitors(), edge, screen.as_deref()).map(|m| {
            (m, Spot { edge, pos, panel: self.lock().free })
        })
    }

    /// 挂件和面板里的网页跟着屏幕一起缩小，这样网页里的尺寸不用变。
    fn zoom_to(&self, m: &Monitor) {
        let was = std::mem::replace(&mut self.lock().zoom, m.zoom);
        if was != m.zoom {
            for w in [&self.pill, &self.panel] {
                let _ = w.set_zoom(m.zoom);
            }
        }
    }

    /// 界面的一个 CSS 像素是几个物理像素，和网页缩放到多大
    pub fn scale(&self) -> Option<(f64, f64)> {
        self.place().map(|(m, ..)| (m.scale, m.zoom))
    }

    pub fn opened(&self) -> Option<Opened> {
        self.lock().opened.clone()
    }

    /// 截下 `area` 背后的桌面。用户选了纯色或截图失败时没有。
    /// 玻璃是自己画的，所以不看系统的「透明效果」开关，只看 GlassDesk 自己的设置。
    fn glass(&self, area: Rect) -> Option<Backdrop> {
        if self.setting("glass").as_deref() == Some("solid") {
            return None;
        }
        let (w, h) = ((area.w / SAMPLE).max(1), (area.h / SAMPLE).max(1));
        win32::capture(area, w, h).map(|px| Backdrop { light: light(&px, w, h, Rect { x: 0, y: 0, w, h }), image: bmp(&px, w, h), wide: None, beside: None })
    }

    /// 面板用的背景，三块地方各看各的亮度。顺便记下它是对着哪个窗口取的。
    fn backdrop(&self, l: &Layout) -> Option<Backdrop> {
        let image = (self.setting("glass").as_deref() != Some("solid")).then(|| {
            // 高分屏上取稀一点，图不会太大，模糊以后看不出来
            let every = if l.window.w > 2880 { 2 * SAMPLE } else { SAMPLE };
            let (w, h) = ((l.window.w / every).max(1), (l.window.h / every).max(1));
            let px = win32::capture(l.window, w, h)?;
            let part = |r: Rect| {
                let r = l.inside(r);
                light(&px, w, h, Rect { x: r.x / every, y: r.y / every, w: r.w / every, h: r.h / every })
            };
            Some(Backdrop { light: part(l.narrow), wide: Some(part(l.wide)), beside: l.beside.map(part), image: bmp(&px, w, h) })
        });
        let mut s = self.lock();
        s.behind = win32::foreground();
        s.taken = Some(Instant::now());
        image.flatten()
    }

    pub fn open(self: &Arc<Self>, by: OpenedBy, section: Option<&str>) {
        // 独占全屏的游戏里弹窗会把游戏切回桌面
        if win32::fullscreen() == Fullscreen::Exclusive {
            return;
        }
        let Some((monitor, at)) = self.place() else { return };
        self.close_bubble();
        let welcome = self.setting("onboarded").is_none();
        let was_open = {
            let mut s = self.lock();
            s.welcome = welcome;
            let was = s.open;
            // 已经展开时，拖文件不能把「点到别处才收起」降级
            if !was || by == OpenedBy::Focus {
                s.auto = AutoHide::new();
            }
            s.open = true;
            s.zone = geometry::keep_open_zone(&monitor, &at, s.shape);
            s.near = geometry::leave_zone(&monitor, &at, s.shape);
            s.suspended = false;
            was
        };
        if was_open {
            let _ = self.panel.emit_to("panel", "panel-section", section);
        } else {
            self.motion.fetch_add(1, SeqCst);
            self.set_rendering(true);
            // 别把挂件和上一次的面板也截进背景里。挂件先留在屏幕上，等面板画好一样的气泡再收走，中间不会闪
            let seen = win32::is_visible(self.pill_hwnd);
            if seen && !win32::hide_from_capture(self.pill_hwnd, true) {
                win32::hide(self.pill_hwnd);
            }
            win32::hide(self.panel_hwnd);
            win32::next_frame();
            self.zoom_to(&monitor);
            let l = geometry::layout(&monitor, &at);
            let backdrop = self.backdrop(&l);
            let shape = self.lock().shape;
            win32::keep_only(self.panel_hwnd, Some(with_ball(&l, &monitor, &at, shape)));
            win32::place_exactly(self.panel_hwnd, l.window);
            let floating = seen.then(|| self.floating.load(SeqCst));
            let opened = Opened { section: section.map(Into::into), backdrop, blocks: Blocks::new(&l, &monitor, &at), floating };
            {
                let mut s = self.lock();
                s.opened = Some(opened.clone());
                s.laid = Some((l.window, monitor.scale));
            }
            let _ = self.panel.emit_to("panel", "panel-opened", opened);
            let (dock, turn) = (self.clone(), self.motion.load(SeqCst));
            thread::spawn(move || {
                thread::sleep(HAND_OVER);
                if dock.motion.load(SeqCst) == turn {
                    dock.put_pill_away();
                }
                thread::sleep(GROWN);
                if dock.motion.load(SeqCst) == turn && !dock.dragging.load(SeqCst) {
                    dock.trim_panel();
                }
            });
        }
        if by == OpenedBy::Focus {
            win32::focus(self.panel_hwnd);
        }
        self.wake.notify_all();
    }

    /// 面板里已经画好了一样的气泡，挂件可以收走了。
    pub fn put_pill_away(&self) {
        if self.is_open() {
            win32::hide(self.pill_hwnd);
            win32::hide_from_capture(self.pill_hwnd, false);
        }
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
        // 嵌在里面的网页不会跟着缩小，先藏起来
        crate::ai::hide(&self.app);
        self.dragging.store(false, SeqCst);
        // 路上要用到挂件那里
        if let Some((m, at)) = self.place() {
            let shape = self.lock().shape;
            win32::keep_only(self.panel_hwnd, Some(with_ball(&geometry::layout(&m, &at), &m, &at, shape)));
        }
        self.hold.store(false, SeqCst);
        let _ = self.panel.emit_to("panel", "panel-closed", ());
        // 面板会缩成飘在外面的气泡，挂件从那里接着靠到边上
        self.floating.store(true, SeqCst);
        let _ = self.pill.emit_to("pill", "pill-out", ());
        let turn = self.motion.fetch_add(1, SeqCst) + 1;
        let dock = self.clone();
        thread::spawn(move || {
            thread::sleep(SHRINK);
            if dock.motion.load(SeqCst) == turn {
                dock.show_pill();
                win32::hide(dock.panel_hwnd);
                dock.settle_pill();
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

    /// AI 弹出、收回或换地方。动的时候留出路上用到的，停稳后只留停下的那一块，别处点得到后面。
    pub fn set_shape(self: &Arc<Self>, shape: Shape, moving: bool) {
        let Some((m, at)) = self.place() else { return };
        let (from, stale) = {
            let mut s = self.lock();
            let from = std::mem::replace(&mut s.shape, shape);
            s.zone = geometry::keep_open_zone(&m, &at, shape);
            s.near = geometry::leave_zone(&m, &at, shape);
            s.auto.resized();
            if !s.open {
                return;
            }
            (from, s.taken.is_none_or(|t| t.elapsed() > FRESH))
        };
        if moving {
            // 嵌在里面的网页不会跟着动，先藏起来，停稳了网页会再叫它出来
            crate::ai::hide(&self.app);
            // 旁边那一块可能很久没更新过了
            if stale {
                self.refresh_backdrop();
            }
        }
        let l = geometry::layout(&m, &at);
        let area = {
            let mut s = self.lock();
            // 动到一半掉头时，原来那段路还在用
            let before = s.way.take().filter(|_| moving);
            if moving {
                let way = l.moving_area(from, shape, m.scale);
                let way = before.map_or(way, |b| geometry::join(b, way));
                s.way = Some(way);
                way
            } else {
                l.shape_area(shape, m.scale)
            }
        };
        win32::keep_only(self.panel_hwnd, Some(area));
    }

    /// 停稳以后窗口只留面板和 AI 那一块，别处点得到后面。
    fn trim_panel(&self) {
        let Some((m, at)) = self.place() else { return };
        let shape = {
            let s = self.lock();
            if !s.open || s.way.is_some() {
                return;
            }
            s.shape
        };
        win32::keep_only(self.panel_hwnd, Some(geometry::layout(&m, &at).shape_area(shape, m.scale)));
    }

    /// 开始拖动面板：窗口先整个留出来，拖到哪里都画得到。
    pub fn drag_panel(&self) {
        if !self.is_open() {
            return;
        }
        self.lock().held = Some(Instant::now());
        self.dragging.store(true, SeqCst);
        crate::ai::hide(&self.app);
        win32::keep_only(self.panel_hwnd, None);
    }

    /// 松手，面板左上角在窗口里的这个地方（CSS 像素）。返回每一块的新位置，网页自己滑过去，停稳了再叫 `settle_panel`。
    ///
    /// 按着图钉就停在这里；没按就保持高度，靠到最近的一侧，挂件也换过去。
    pub fn drop_panel(&self, x: f64, y: f64) -> Option<Blocks> {
        let (m, at) = self.place()?;
        let window = geometry::layout(&m, &at).window;
        let px = |v: f64| (v * m.scale).round() as i32;
        let (x, y) = (window.x + px(x), window.y + px(y));
        let at = if self.pinned.load(SeqCst) {
            Spot { panel: Some(geometry::panel_at(&m, x, y)), ..at }
        } else {
            let (edge, pos) = geometry::dock_panel(&m, x, y);
            self.remember_dock(&m, edge, pos);
            Spot { edge, pos, panel: None }
        };
        {
            let mut s = self.lock();
            s.free = at.panel;
            s.held = Some(Instant::now());
            s.zone = geometry::keep_open_zone(&m, &at, s.shape);
            s.near = geometry::leave_zone(&m, &at, s.shape);
        }
        self.notify();
        Some(Blocks::new(&geometry::layout(&m, &at), &m, &at))
    }

    /// 拖完停稳了：窗口只留面板那一块。面板可能自己滑开了，鼠标不在上面也不收，等它回来过再说。
    pub fn settle_panel(self: &Arc<Self>) {
        if !self.dragging.load(SeqCst) || !self.is_open() {
            return;
        }
        self.lock().auto = AutoHide::new();
        self.trim_panel();
        self.dragging.store(false, SeqCst);
        win32::focus(self.panel_hwnd);
        // 背后换了一块桌面，明暗要重新看
        let dock = self.clone();
        thread::spawn(move || dock.refresh_backdrop());
    }

    /// 记住挂件停在哪里。
    fn remember_dock(&self, m: &Monitor, edge: Edge, pos: f64) {
        let store = self.app.state::<Store>();
        let db = store.db();
        let side = if edge == Edge::Left { "left" } else { "right" };
        for (key, value) in [("edge", side), ("pill_pos", &format!("{pos:.4}")), ("pill_monitor", &m.name())] {
            if let Err(e) = db.set(key, value) {
                eprintln!("没能记住挂件的位置：{e}");
            }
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

    /// 鼠标不在上面了，气泡靠回屏幕边上。
    fn settle_pill(&self) {
        let over = win32::window_rect(self.pill_hwnd).zip(win32::cursor_pos()).is_some_and(|(r, (x, y))| r.contains(x, y));
        if !over && win32::is_visible(self.pill_hwnd) && self.floating.load(SeqCst) && !self.pressed.load(SeqCst) {
            let _ = self.pill.emit_to("pill", "pill-dock", ());
        }
    }

    /// 气泡要飘出来时先留出整个窗口；靠回去以后只留露在外面的那一截，别处点得到后面。
    pub fn float_pill(&self, on: bool) {
        self.floating.store(on, SeqCst);
        self.trim_pill();
    }

    fn trim_pill(&self) {
        let rest = self.place().filter(|_| !self.floating.load(SeqCst)).map(|(m, at)| geometry::pill_rest(&m, at.edge));
        win32::keep_only(self.pill_hwnd, rest);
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
        self.remember_dock(&m, edge, pos);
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
        self.zoom_to(&m);
        self.trim_pill();
    }

    /// 停靠位置改变后重新摆放。
    pub fn relayout(self: &Arc<Self>) {
        let Some((m, at)) = self.place() else { return };
        let open = {
            let mut s = self.lock();
            s.pill = None;
            s.zone = geometry::keep_open_zone(&m, &at, s.shape);
            s.near = geometry::leave_zone(&m, &at, s.shape);
            s.auto.resized();
            s.open.then_some(s.shape)
        };
        if let Some(shape) = open {
            let l = geometry::layout(&m, &at);
            self.zoom_to(&m);
            win32::keep_only(self.panel_hwnd, None);
            win32::place_exactly(self.panel_hwnd, l.window);
            win32::keep_only(self.panel_hwnd, Some(l.shape_area(shape, m.scale)));
            self.lock().laid = Some((l.window, m.scale));
            let _ = self.panel.emit_to("panel", "panel-blocks", Blocks::new(&l, &m, &at));
            self.refresh_backdrop();
        } else {
            self.show_pill();
        }
    }

    /// 面板开着时重新取背景：截图的一瞬间让截图看不到面板，屏幕上照常显示。
    pub fn refresh_backdrop(self: &Arc<Self>) {
        let Some((m, at)) = self.place().filter(|_| self.is_open()) else { return };
        if !win32::hide_from_capture(self.panel_hwnd, true) {
            return;
        }
        win32::next_frame();
        let backdrop = self.backdrop(&geometry::layout(&m, &at));
        win32::hide_from_capture(self.panel_hwnd, false);
        let _ = self.panel.emit_to("panel", "panel-backdrop", backdrop);
    }

    fn show_pill(&self) {
        let Some((m, at)) = self.place() else { return };
        let rect = geometry::pill_rect(&m, at.edge, at.pos);
        let mut s = self.lock();
        if s.open || s.fullscreen != Fullscreen::No {
            return;
        }
        s.pill = Some(rect);
        // 摆放窗口要等主线程处理消息，拿着锁会互相等死
        drop(s);
        self.zoom_to(&m);
        win32::hide_from_capture(self.pill_hwnd, false);
        win32::place_exactly(self.pill_hwnd, rect);
        self.trim_pill();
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
        // 正拖着面板时什么都不判断，拖到哪里都不会收起
        if self.dragging.load(SeqCst) {
            let stuck = {
                let mut s = self.lock();
                if win32::mouse_down() {
                    s.held = Some(Instant::now());
                }
                s.held.is_none_or(|t| t.elapsed() > DROPPED)
            };
            if stuck {
                self.settle_panel();
            }
            return;
        }
        // 在 AI 网页里选文件时弹的窗口属于面板，不算离开
        let top = win32::foreground();
        let front = win32::owner_of(top);
        let dialog = front == self.panel_hwnd && top != self.panel_hwnd;
        let cursor = win32::cursor_pos();
        let over_ours = cursor.is_some_and(|(x, y)| win32::owner_at(x, y) == self.panel_hwnd);
        let input = (cursor, win32::last_input());
        let (close, moved_behind) = {
            let mut s = self.lock();
            let (zone, near) = (s.zone, s.near);
            // 鼠标没动，却有新的输入，就是在打字。网页里的输入框看不到，只能这样认
            let before = std::mem::replace(&mut s.input, input);
            let typing = crate::ai::shown() && front == self.panel_hwnd && before.0 == input.0 && before.1 != input.1;
            let busy = dialog || s.welcome;
            let close = s.auto.tick(Input {
                now_ms: self.started.elapsed().as_millis() as u64,
                cursor_inside: over_ours || cursor.is_some_and(|(x, y)| zone.contains(x, y)),
                cursor_near: over_ours || cursor.is_some_and(|(x, y)| near.contains(x, y)),
                focused: front == self.panel_hwnd,
                hold: self.hold.load(SeqCst),
                pinned: self.pinned.load(SeqCst),
                mouse_down: win32::mouse_down(),
                typing,
                busy,
            });
            let changed = s.behind != front && front != self.panel_hwnd && front != 0;
            if changed {
                s.behind = front;
            }
            (close, changed)
        };
        if close || win32::fullscreen() == Fullscreen::Exclusive {
            self.close();
        } else if self.screen_changed() {
            self.relayout();
        } else if moved_behind {
            // 固定面板后切换了别的窗口，等它显示出来再更新玻璃背后的画面
            thread::sleep(Duration::from_millis(250));
            self.refresh_backdrop();
        }
    }

    /// 面板开着时接上或拔掉显示屏、改了缩放比例：大小和位置要重新算。
    fn screen_changed(&self) -> bool {
        {
            let mut s = self.lock();
            s.ticks = s.ticks.wrapping_add(1);
            if s.ticks % SCREEN_EVERY != 0 {
                return false;
            }
        }
        let Some((m, at)) = self.place() else { return false };
        let now = Some((geometry::layout(&m, &at).window, m.scale));
        let laid = self.lock().laid;
        laid.is_some() && laid != now
    }

    fn watch_closed(self: &Arc<Self>) {
        let fullscreen = win32::fullscreen();
        let rect = self.place().map(|(m, at)| geometry::pill_rect(&m, at.edge, at.pos));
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
        if fullscreen == Fullscreen::No {
            self.settle_pill();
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
        let now = chrono::Local::now().naive_local();
        let exams = {
            let store = self.app.state::<Store>();
            let db = store.db();
            db.place(now).and_then(|p| db.exams(p.exams_in())).unwrap_or_default()
        };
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
        let (Some(exam), Some((m, at))) = (exam, spot) else {
            self.close_bubble();
            return None;
        };
        let area = geometry::bubble_window(&m, at.edge, at.pos);
        let backdrop = self.glass(area);
        let _ = window.set_zoom(m.zoom);
        win32::place_exactly(hwnd, area);
        let now = chrono::Local::now().naive_local();
        self.lock().last_bubble = Some(now);
        if let Some(id) = exam.id {
            let _ = self.app.state::<Store>().db().mark_reminded(id, &now.date().to_string());
        }
        Some(Bubble { exam, edge: at.edge, backdrop })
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

/// 展开和收起的路上用到的那一块：面板现在的样子，加上挂件的气泡。
fn with_ball(l: &Layout, m: &Monitor, at: &Spot, shape: Shape) -> Rect {
    geometry::join(l.shape_area(shape, m.scale), l.inside(geometry::pill_rect(m, at.edge, at.pos)))
}

/// 截图转成能直接放进 CSS 的 BMP。
fn bmp(px: &[u8], w: i32, h: i32) -> String {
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
    use base64::Engine;
    format!("data:image/bmp;base64,{}", base64::engine::general_purpose::STANDARD.encode(bmp))
}

/// `part` 这一块里最亮和最暗的一片。按模糊后的尺度看：每 10×10 个点取平均。
fn light(px: &[u8], w: i32, h: i32, part: Rect) -> Light {
    let stride = win32::stride(w);
    let (right, bottom) = (part.right().min(w), part.bottom().min(h));
    let (mut brightest, mut darkest) = (0u8, 255u8);
    for y in (part.y.max(0)..bottom).step_by(10) {
        for x in (part.x.max(0)..right).step_by(10) {
            let (mut sum, mut n) = (0u32, 0u32);
            for yy in y..(y + 10).min(bottom) {
                for xx in x..(x + 10).min(right) {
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
    Light { brightest, darkest }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 旁边有一个很亮的窗口，不会让面板自己跟着变暗
    #[test]
    fn each_part_minds_its_own_background() {
        let (w, h) = (40, 20);
        let mut px = vec![30u8; (win32::stride(w) * h) as usize];
        for y in 0..h {
            for x in 0..20 {
                let i = (y * win32::stride(w) + x * 3) as usize;
                px[i..i + 3].fill(240);
            }
        }
        let left = light(&px, w, h, Rect { x: 0, y: 0, w: 20, h });
        let right = light(&px, w, h, Rect { x: 20, y: 0, w: 60, h });
        assert_eq!((left.brightest, left.darkest), (240, 240));
        assert_eq!((right.brightest, right.darkest), (30, 30));
        let all = light(&px, w, h, Rect { x: 0, y: 0, w, h });
        assert_eq!((all.brightest, all.darkest), (240, 30));
    }
}

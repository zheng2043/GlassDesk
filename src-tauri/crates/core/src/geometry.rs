//! 挂件和面板放在哪里。全部是纯计算，单位是物理像素。
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Rect {
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
}

impl Rect {
    pub fn right(&self) -> i32 {
        self.x + self.w
    }
    pub fn bottom(&self) -> i32 {
        self.y + self.h
    }
    pub fn contains(&self, x: i32, y: i32) -> bool {
        x >= self.x && x < self.right() && y >= self.y && y < self.bottom()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Edge {
    Left,
    Right,
}

impl Edge {
    pub fn parse(s: &str) -> Edge {
        if s == "left" {
            Edge::Left
        } else {
            Edge::Right
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Monitor {
    pub full: Rect,
    pub work: Rect,
    /// 界面的一个 CSS 像素在这块屏幕上是几个物理像素：系统的缩放比例再乘上 `zoom`
    pub scale: f64,
    /// 小屏幕上整个界面缩小多少，大屏幕是 1
    pub zoom: f64,
    pub primary: bool,
    /// Windows 给这块屏幕的名字，如 `\\.\DISPLAY1`
    pub name: [u16; 32],
}

impl Monitor {
    /// `dpi` 是系统的缩放比例，150% 就是 1.5。
    pub fn new(full: Rect, work: Rect, dpi: f64, primary: bool, name: [u16; 32]) -> Monitor {
        let zoom = fit(f64::from(full.w.max(full.h)) / dpi);
        Monitor { full, work, scale: dpi * zoom, zoom, primary, name }
    }

    pub fn name(&self) -> String {
        let end = self.name.iter().position(|c| *c == 0).unwrap_or(32);
        String::from_utf16_lossy(&self.name[..end])
    }
}

/// 屏幕的长边算上系统缩放后有这么多像素，界面就是原来的大小；到 `SMALL` 时缩到 `MIN_ZOOM`，更小也不再缩，免得字看不清
const LARGE: f64 = 1920.0;
const SMALL: f64 = 1280.0;
const MIN_ZOOM: f64 = 0.8;

/// 界面缩到多大。按 5% 一档，字的边缘整齐一些。
fn fit(long_side: f64) -> f64 {
    let zoom = MIN_ZOOM + (long_side - SMALL) / (LARGE - SMALL) * (1.0 - MIN_ZOOM);
    (zoom.clamp(MIN_ZOOM, 1.0) * 20.0).round() / 20.0
}

const PANEL_W: f64 = 408.0;
const PANEL_MAX_H: f64 = 720.0;
/// AI 在导航下面时，面板的大小
const WIDE_W: f64 = 580.0;
const WIDE_SMALL_W: f64 = 540.0;
const WIDE_MAX_H: f64 = 940.0;
/// AI 在面板旁边时，它自己多宽；放不下最窄的，就只能放在导航下面
const BESIDE_W: f64 = 600.0;
const BESIDE_SMALL_W: f64 = 440.0;
const BESIDE_MIN_W: f64 = 380.0;
const BESIDE_GAP: f64 = 14.0;
/// 气泡展开时会先超出一点再弹回来，窗口在远离屏幕边的那一侧多留一些
const SWELL: f64 = 28.0;
/// 鼠标离面板多远算走开，大约一个半图标
const LEAVE_RANGE: f64 = 60.0;
/// 面板四周留给阴影的透明边。和面板到屏幕边缘的距离相等，窗口因此正好贴到屏幕边上，
/// 滑入动画画在网页里也不会穿到隔壁屏幕。
pub const PANEL_MARGIN: f64 = 20.0;
const PANEL_GAP: f64 = PANEL_MARGIN;
/// 挂件的窗口。圆气泡飘出来时正好在正中间，下面留给考试的小气泡
const PILL_W: f64 = 76.0;
const PILL_H: f64 = 108.0;
/// 圆气泡的中心离窗口顶上多远
const BALL_Y: f64 = 37.0;
/// 气泡中心离屏幕边多远：平时有三分之一在屏幕外面，鼠标靠近时整个飘出来
const BALL_IN: f64 = 9.7;
const BALL_OUT: f64 = 38.0;
/// 平时露在外面的那一截，窗口别的地方点得到后面
const PILL_REST_W: f64 = 48.0;
/// 按下后移动超过这么多才算拖动，手抖一下仍然是点击
const DRAG_START: f64 = 5.0;
const BUBBLE_W: f64 = 316.0;
const BUBBLE_H: f64 = 128.0;
/// 挂件的窗口贴到屏幕最边上；视觉上的缝隙画在窗口里面
const PILL_GAP: f64 = 0.0;

fn px(v: f64, scale: f64) -> i32 {
    (v * scale).round() as i32
}

/// 小屏幕上用窄一点的，大屏幕上用宽的，中间按比例。
fn between(small: f64, large: f64, m: &Monitor) -> f64 {
    small + (large - small) * (m.zoom - MIN_ZOOM) / (1.0 - MIN_ZOOM)
}

/// 这一侧紧挨着另一块屏幕时，默认不停靠在这里，免得夹在两块屏幕中间。
fn has_neighbour(monitors: &[Monitor], i: usize, edge: Edge) -> bool {
    let me = monitors[i].full;
    monitors.iter().enumerate().any(|(j, m)| {
        let touches = match edge {
            Edge::Left => m.full.right() == me.x,
            Edge::Right => m.full.x == me.right(),
        };
        let overlaps = m.full.y < me.bottom() && m.full.bottom() > me.y;
        j != i && touches && overlaps
    })
}

/// 优先主屏幕；主屏幕的这一侧被挡住时，用最外侧的屏幕。
pub fn pick_monitor(monitors: &[Monitor], edge: Edge) -> Option<Monitor> {
    let free: Vec<Monitor> = (0..monitors.len())
        .filter(|&i| !has_neighbour(monitors, i, edge))
        .map(|i| monitors[i])
        .collect();
    free.iter().copied().find(|m| m.primary).or_else(|| match edge {
        Edge::Left => free.iter().copied().min_by_key(|m| m.full.x),
        Edge::Right => free.iter().copied().max_by_key(|m| m.full.right()),
    })
}

/// 用户把挂件拖到过的那块屏幕；它不在了，就按默认规则另选一块。
pub fn chosen_monitor(monitors: &[Monitor], edge: Edge, name: Option<&str>) -> Option<Monitor> {
    let wanted = name.and_then(|n| monitors.iter().copied().find(|m| m.name() == n));
    wanted.or_else(|| pick_monitor(monitors, edge))
}

pub fn is_drag(dx: i32, dy: i32, scale: f64) -> bool {
    let limit = DRAG_START * scale;
    f64::from(dx).hypot(dy.into()) > limit
}

/// 松手后停靠到哪：离得最近的屏幕，靠左还是靠右看挂件在屏幕的哪一半，高度照旧。
pub fn dock_at(monitors: &[Monitor], pill: Rect) -> Option<(Monitor, Edge, f64)> {
    let (cx, cy) = (pill.x + pill.w / 2, pill.y + pill.h / 2);
    let away = |v: i32, from: i32, to: i32| (from - v).max(v - (to - 1)).max(0) as i64;
    let m = *monitors.iter().min_by_key(|m| {
        let (dx, dy) = (away(cx, m.full.x, m.full.right()), away(cy, m.full.y, m.full.bottom()));
        dx * dx + dy * dy
    })?;
    let edge = if cx < m.full.x + m.full.w / 2 { Edge::Left } else { Edge::Right };
    let h = px(PILL_H, m.scale);
    let room = (m.work.h - h).max(1) as f64;
    let pos = ((cy - h / 2 - m.work.y) as f64 / room).clamp(0.0, 1.0);
    Some((m, edge, pos))
}

/// 提醒气泡的窗口，在挂件旁边，朝屏幕里面。
pub fn bubble_window(m: &Monitor, edge: Edge, pos: f64) -> Rect {
    let pill = pill_rect(m, edge, pos);
    let (w, h, rest) = (px(BUBBLE_W, m.scale), px(BUBBLE_H, m.scale), px(PILL_REST_W, m.scale));
    let x = match edge {
        Edge::Left => pill.x + rest,
        Edge::Right => pill.right() - rest - w,
    };
    let y = (ball(m, edge, pos, false).1 - h / 2).clamp(m.work.y, (m.work.bottom() - h).max(m.work.y));
    Rect { x, y, w, h }
}

/// 面板现在是哪种样子
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Shape {
    /// 只有面板
    #[default]
    Off,
    /// AI 在旁边，和页面同时开着
    Side,
    /// 页面收起，AI 在导航下面
    Below,
}

/// 挂件和面板停在哪里
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Spot {
    /// 挂件靠哪条边，上下在什么位置
    pub edge: Edge,
    pub pos: f64,
    /// 按着图钉拖过的面板，在工作区里的左右和上下位置，都是 0 到 1；平时没有，面板挨着挂件
    pub panel: Option<(f64, f64)>,
}

/// 面板平时有多大，和它的左上角能放在哪一块地方里
fn panel_room(m: &Monitor) -> (i32, i32, Rect) {
    let gap = px(PANEL_GAP, m.scale);
    let w = px(PANEL_W, m.scale).min(m.work.w - 2 * gap);
    let h = px(PANEL_MAX_H, m.scale).min(m.work.h - 2 * gap);
    (w, h, Rect { x: m.work.x + gap, y: m.work.y + gap, w: (m.work.w - 2 * gap - w).max(0), h: (m.work.h - 2 * gap - h).max(0) })
}

/// 面板左上角拖到了屏幕上的这个点，换算成 `Spot::panel`。
pub fn panel_at(m: &Monitor, x: i32, y: i32) -> (f64, f64) {
    let (_, _, room) = panel_room(m);
    let part = |v: i32, from: i32, long: i32| if long > 0 { (f64::from(v - from) / f64::from(long)).clamp(0.0, 1.0) } else { 0.0 };
    (part(x, room.x, room.w), part(y, room.y, room.h))
}

/// 没按图钉时松手：面板左上角在屏幕上的这个点，朝最近的一侧靠过去。
/// 高度不变，挂件换到那一侧，正对着面板的中间。
pub fn dock_panel(m: &Monitor, x: i32, y: i32) -> (Edge, f64) {
    let (w, h, room) = panel_room(m);
    let edge = if x + w / 2 < m.work.x + m.work.w / 2 { Edge::Left } else { Edge::Right };
    let ball = y.clamp(room.y, room.bottom()) + h / 2;
    let long = (m.work.h - px(PILL_H, m.scale) - 2 * px(PILL_GAP, m.scale)).max(1);
    let top = ball - px(BALL_Y, m.scale) - m.work.y - px(PILL_GAP, m.scale);
    (edge, (f64::from(top) / f64::from(long)).clamp(0.0, 1.0))
}

/// 面板平时的位置，保证整块都在工作区内。没拖过时靠边，上下尽量和挂件对齐。
fn panel_rect(m: &Monitor, spot: &Spot) -> Rect {
    let (w, h, room) = panel_room(m);
    if let Some((x, y)) = spot.panel {
        return Rect { x: room.x + (f64::from(room.w) * x).round() as i32, y: room.y + (f64::from(room.h) * y).round() as i32, w, h };
    }
    let x = match spot.edge {
        Edge::Left => room.x,
        Edge::Right => room.right(),
    };
    let centre = ball(m, spot.edge, spot.pos, false).1;
    Rect { x, y: (centre - h / 2).clamp(room.y, room.bottom()), w, h }
}

/// 面板的窗口和里面每一块的位置，都是屏幕坐标。
///
/// 窗口一直铺满工作区，AI 弹出和收回、拖动面板都只在网页里画，窗口不用跟着动，画面才不会跳。
/// 用不到的地方由 `shape_area` 从窗口上去掉，鼠标能点到后面。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Layout {
    pub window: Rect,
    pub narrow: Rect,
    pub wide: Rect,
    /// 旁边那块 AI；屏幕太窄放不下时没有
    pub beside: Option<Rect>,
    /// 面板靠着哪一侧，AI 从另一侧弹出来
    pub side: Edge,
}

pub fn layout(m: &Monitor, spot: &Spot) -> Layout {
    let narrow = panel_rect(m, spot);
    let (gap, slit) = (px(PANEL_GAP, m.scale), px(BESIDE_GAP, m.scale));
    let work = m.work;
    // 自己拖过的，哪边空就往哪边弹
    let side = match spot.panel {
        None => spot.edge,
        Some(_) if narrow.x + narrow.w / 2 < work.x + work.w / 2 => Edge::Left,
        Some(_) => Edge::Right,
    };
    // 变宽时靠边的那一侧不动
    let w = px(between(WIDE_SMALL_W, WIDE_W, m), m.scale).min(work.w - 2 * gap);
    let h = px(WIDE_MAX_H, m.scale).min(work.h - 2 * gap);
    let x = match side {
        Edge::Left => narrow.x.min(work.right() - gap - w),
        Edge::Right => (narrow.right() - w).max(work.x + gap),
    };
    let centre = if spot.panel.is_some() { narrow.y + narrow.h / 2 } else { ball(m, spot.edge, spot.pos, false).1 };
    let top = work.y + gap;
    let wide = Rect { x, y: (centre - h / 2).clamp(top, (work.bottom() - gap - h).max(top)), w, h };
    let room = match side {
        Edge::Left => work.right() - gap - narrow.right() - slit,
        Edge::Right => narrow.x - slit - work.x - gap,
    };
    let w = px(between(BESIDE_SMALL_W, BESIDE_W, m), m.scale).min(room);
    let beside = (w >= px(BESIDE_MIN_W, m.scale)).then(|| {
        let x = match side {
            Edge::Left => narrow.right() + slit,
            Edge::Right => narrow.x - slit - w,
        };
        Rect { x, w, ..narrow }
    });
    // 差一点点铺满：任务栏自动隐藏时工作区就是整个屏幕，正好盖满会被 Windows 当成全屏程序
    let window = Rect { y: work.y + 2, h: work.h - 2, ..work };
    Layout { window, narrow, wide, beside, side }
}

/// 把两块都包进去的最小的一块。
pub fn join(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.min(b.x), a.y.min(b.y));
    Rect { x, y, w: a.right().max(b.right()) - x, h: a.bottom().max(b.bottom()) - y }
}

fn grow(r: Rect, by: i32) -> Rect {
    Rect { x: r.x - by, y: r.y - by, w: r.w + 2 * by, h: r.h + 2 * by }
}

impl Layout {
    fn body(&self, shape: Shape) -> Rect {
        match (shape, self.beside) {
            (Shape::Off, _) => self.narrow,
            (Shape::Side, Some(b)) => join(self.narrow, b),
            _ => self.wide,
        }
    }

    /// 这种样子停稳以后用到的那一块，包括阴影，坐标从窗口左上角算起。
    pub fn shape_area(&self, shape: Shape, scale: f64) -> Rect {
        let r = self.inside(grow(self.body(shape), px(PANEL_MARGIN, scale)));
        let (x, y) = (r.x.max(0), r.y.max(0));
        Rect { x, y, w: r.right().min(self.window.w) - x, h: r.bottom().min(self.window.h) - y }
    }

    /// 从一种样子变到另一种的路上用到的那一块：两头都包进去，远离屏幕边的那一侧再多留一些给气泡超出去。
    pub fn moving_area(&self, from: Shape, to: Shape, scale: f64) -> Rect {
        let r = join(self.shape_area(from, scale), self.shape_area(to, scale));
        let more = px(SWELL, scale);
        match self.side {
            Edge::Left => Rect { w: (r.w + more).min(self.window.w - r.x), ..r },
            Edge::Right => {
                let x = (r.x - more).max(0);
                Rect { x, w: r.right() - x, ..r }
            }
        }
    }

    /// 换算成从窗口左上角算起。
    pub fn inside(&self, r: Rect) -> Rect {
        Rect { x: r.x - self.window.x, y: r.y - self.window.y, ..r }
    }
}

/// `pos` 是 0（最上）到 1（最下）。
pub fn pill_rect(m: &Monitor, edge: Edge, pos: f64) -> Rect {
    let (w, h) = (px(PILL_W, m.scale), px(PILL_H, m.scale));
    let gap = px(PILL_GAP, m.scale);
    let x = match edge {
        Edge::Left => m.work.x + gap,
        Edge::Right => m.work.right() - gap - w,
    };
    let room = (m.work.h - h - 2 * gap).max(0) as f64;
    let y = m.work.y + gap + (room * pos.clamp(0.0, 1.0)).round() as i32;
    Rect { x, y, w, h }
}

/// 圆气泡的中心，屏幕坐标。`out` 是飘出来以后。
pub fn ball(m: &Monitor, edge: Edge, pos: f64, out: bool) -> (i32, i32) {
    let r = pill_rect(m, edge, pos);
    let away = px(if out { BALL_OUT } else { BALL_IN }, m.scale);
    let x = match edge {
        Edge::Left => r.x + away,
        Edge::Right => r.right() - away,
    };
    (x, r.y + px(BALL_Y, m.scale))
}

/// 气泡靠在边上时挂件窗口留下的那一块，从窗口左上角算起。
pub fn pill_rest(m: &Monitor, edge: Edge) -> Rect {
    let (w, h, keep) = (px(PILL_W, m.scale), px(PILL_H, m.scale), px(PILL_REST_W, m.scale));
    Rect { x: if edge == Edge::Left { 0 } else { w - keep }, y: 0, w: keep, h }
}

/// 鼠标在这个范围内就算还在面板上：面板和旁边的 AI 四周留一点余量，挨着挂件时一直延伸到屏幕边缘。
pub fn keep_open_zone(m: &Monitor, spot: &Spot, shape: Shape) -> Rect {
    around(m, spot, shape, 10.0)
}

/// 鼠标离开这个范围就收起。比面板大一圈，手抖出去一点不会收。
pub fn leave_zone(m: &Monitor, spot: &Spot, shape: Shape) -> Rect {
    around(m, spot, shape, LEAVE_RANGE)
}

fn around(m: &Monitor, spot: &Spot, shape: Shape, pad: f64) -> Rect {
    let r = grow(layout(m, spot).body(shape), px(pad, m.scale));
    match (spot.panel, spot.edge) {
        (Some(_), _) => r,
        (None, Edge::Left) => Rect { x: m.full.x, w: r.right() - m.full.x, ..r },
        (None, Edge::Right) => Rect { w: m.full.right() - r.x, ..r },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 没拖过面板时，它挨着挂件
    fn by(edge: Edge, pos: f64) -> Spot {
        Spot { edge, pos, panel: None }
    }
    fn layout(m: &Monitor, edge: Edge, pos: f64) -> Layout {
        super::layout(m, &by(edge, pos))
    }
    fn keep_open_zone(m: &Monitor, edge: Edge, pos: f64, shape: Shape) -> Rect {
        super::keep_open_zone(m, &by(edge, pos), shape)
    }
    fn leave_zone(m: &Monitor, edge: Edge, pos: f64, shape: Shape) -> Rect {
        super::leave_zone(m, &by(edge, pos), shape)
    }

    fn mon(x: i32, y: i32, w: i32, h: i32, scale: f64, primary: bool) -> Monitor {
        Monitor::new(Rect { x, y, w, h }, Rect { x, y, w, h: h - px(48.0, scale) }, scale, primary, [0; 32])
    }

    fn named(mut m: Monitor, name: &str) -> Monitor {
        for (to, from) in m.name.iter_mut().zip(name.encode_utf16()) {
            *to = from;
        }
        m
    }

    fn inside(outer: Rect, r: Rect) -> bool {
        r.x >= outer.x && r.y >= outer.y && r.right() <= outer.right() && r.bottom() <= outer.bottom()
    }

    #[test]
    fn stays_inside_work_area_on_common_screens() {
        for (w, h, s) in [(1920, 1080, 1.0), (1920, 1080, 1.5), (2560, 1600, 1.75), (1366, 768, 1.0), (3840, 2160, 2.0), (1280, 720, 1.5)] {
            let m = mon(0, 0, w, h, s, true);
            let s = m.scale;
            for edge in [Edge::Left, Edge::Right] {
                for pos in [-1.0, 0.0, 0.35, 0.5, 1.0, 2.0] {
                    let l = layout(&m, edge, pos);
                    let why = format!("{w}x{h}@{s} {edge:?} {pos}");
                    assert!(inside(m.work, l.window), "{why}");
                    assert!(inside(m.work, grow(l.narrow, px(20.0, s))) && inside(m.work, grow(l.wide, px(20.0, s))), "{why}");
                    assert!(l.wide.w >= l.narrow.w && l.wide.h >= l.narrow.h, "{why}");
                    // 这些屏幕都放得下旁边的 AI，和面板一样高，中间隔一条缝
                    let b = l.beside.expect(&why);
                    assert!(inside(m.work, grow(b, px(20.0, s))) && b.w >= px(380.0, s) && (b.y, b.h) == (l.narrow.y, l.narrow.h), "{why}");
                    let gap = if edge == Edge::Right { l.narrow.x - b.right() } else { b.x - l.narrow.right() };
                    assert_eq!(gap, px(14.0, s), "{why}");
                    for shape in [Shape::Off, Shape::Side, Shape::Below] {
                        let a = l.shape_area(shape, s);
                        assert!(inside(Rect { x: 0, y: 0, ..l.window }, a), "{why} {shape:?}");
                        for to in [Shape::Off, Shape::Side, Shape::Below] {
                            let way = l.moving_area(shape, to, s);
                            assert!(inside(Rect { x: 0, y: 0, ..l.window }, way) && inside(way, a) && inside(way, l.shape_area(to, s)), "{why} {shape:?} {to:?}");
                        }
                    }
                    assert!(inside(m.work, pill_rect(&m, edge, pos)));
                }
            }
        }
    }

    #[test]
    fn panel_window_touches_the_docked_edge() {
        let m = mon(0, 0, 1920, 1080, 1.25, true);
        let s = m.scale;
        assert_eq!(layout(&m, Edge::Right, 0.5).window.right(), 1920);
        assert_eq!(layout(&m, Edge::Left, 0.5).window.x, 0);
        // 三种样子都贴着同一条边
        for shape in [Shape::Off, Shape::Side, Shape::Below] {
            let l = layout(&m, Edge::Right, 0.5);
            assert_eq!(l.shape_area(shape, s).right(), l.window.w);
            assert_eq!(layout(&m, Edge::Left, 0.5).shape_area(shape, s).x, 0);
        }
    }

    #[test]
    fn no_room_beside_on_a_narrow_screen() {
        // 竖着放的小屏幕
        let m = mon(0, 0, 640, 1280, 1.0, true);
        let l = layout(&m, Edge::Right, 0.4);
        assert_eq!(l.beside, None);
        assert_eq!(l.shape_area(Shape::Side, m.scale), l.shape_area(Shape::Below, m.scale), "只能放在导航下面");
        // 窄一点的 AI 也行
        assert_eq!(layout(&mon(0, 0, 700, 1280, 1.0, true), Edge::Right, 0.4).beside.unwrap().w, 331);
    }

    #[test]
    fn avoids_edge_shared_with_another_screen() {
        // 主屏幕右边还有一块副屏
        let ms = [mon(0, 0, 1920, 1080, 1.0, true), mon(1920, 0, 2560, 1440, 1.0, false)];
        assert_eq!(pick_monitor(&ms, Edge::Right).unwrap().full.x, 1920);
        assert!(pick_monitor(&ms, Edge::Left).unwrap().primary);
        // 副屏在左边，坐标是负数
        let ms = [mon(0, 0, 1920, 1080, 1.0, true), mon(-1920, 0, 1920, 1080, 1.0, false)];
        assert_eq!(pick_monitor(&ms, Edge::Left).unwrap().full.x, -1920);
        assert!(pick_monitor(&ms, Edge::Right).unwrap().primary);
        // 副屏在上方，不挡左右两侧
        let ms = [mon(0, 0, 1920, 1080, 1.0, true), mon(0, -1080, 1920, 1080, 1.0, false)];
        assert!(pick_monitor(&ms, Edge::Right).unwrap().primary);
        assert!(pick_monitor(&[], Edge::Right).is_none());
    }

    #[test]
    fn dragging_docks_where_it_was_dropped() {
        let ms = [named(mon(0, 0, 1920, 1080, 1.0, true), "A"), named(mon(1920, 0, 2560, 1440, 1.5, false), "B")];
        // 原地放下，位置不变
        for (i, edge) in [(0, Edge::Left), (0, Edge::Right), (1, Edge::Left), (1, Edge::Right)] {
            for pos in [0.0, 0.33, 1.0] {
                let (m, e, p) = dock_at(&ms, pill_rect(&ms[i], edge, pos)).unwrap();
                assert_eq!((m.name(), e), (ms[i].name(), edge));
                assert!((p - pos).abs() < 0.002, "{p} {pos}");
            }
        }
        // 放在屏幕中间偏右，靠右；拖出屏幕外，回到最近的屏幕
        let (m, e, _) = dock_at(&ms, Rect { x: 1200, y: 300, w: 76, h: 108 }).unwrap();
        assert_eq!((m.name().as_str(), e), ("A", Edge::Right));
        let (m, e, p) = dock_at(&ms, Rect { x: -400, y: 5000, w: 76, h: 108 }).unwrap();
        assert_eq!((m.name().as_str(), e, p), ("A", Edge::Left, 1.0));
        assert!(dock_at(&[], ms[0].full).is_none());
    }

    #[test]
    fn remembers_the_screen_and_survives_unplugging_it() {
        let ms = [named(mon(0, 0, 1920, 1080, 1.0, true), "A"), named(mon(1920, 0, 2560, 1440, 1.0, false), "B")];
        assert_eq!(chosen_monitor(&ms, Edge::Left, Some("B")).unwrap().name(), "B");
        assert_eq!(chosen_monitor(&ms[..1], Edge::Left, Some("B")).unwrap().name(), "A");
        assert_eq!(chosen_monitor(&ms, Edge::Left, None).unwrap().name(), "A");
    }

    #[test]
    fn a_shaky_click_is_not_a_drag() {
        assert!(!is_drag(3, -4, 1.0));
        assert!(is_drag(4, 4, 1.0));
        assert!(!is_drag(6, 6, 2.0));
    }

    #[test]
    fn bubble_sits_beside_the_pill_and_inside_the_screen() {
        let m = mon(0, 0, 1920, 1080, 1.25, true);
        for pos in [0.0, 0.4, 1.0] {
            let (r, y) = (bubble_window(&m, Edge::Right, pos), ball(&m, Edge::Right, pos, false).1);
            let rest = pill_rest(&m, Edge::Right);
            assert_eq!(r.right(), pill_rect(&m, Edge::Right, pos).x + rest.x);
            assert!(inside(m.work, r) && r.y <= y && r.bottom() >= y);
            assert_eq!(bubble_window(&m, Edge::Left, pos).x, pill_rest(&m, Edge::Left).right());
        }
    }

    #[test]
    fn the_panel_goes_where_it_was_dropped() {
        for m in [mon(0, 0, 1920, 1080, 1.0, true), mon(-1920, 200, 1920, 1200, 1.5, false), mon(0, 0, 3840, 2160, 2.0, true)] {
            let s = m.scale;
            let whole = Rect { x: 0, y: 0, w: m.work.w, h: m.work.h - 2 };
            for x in 0..=10 {
                for y in 0..=4 {
                    let spot = Spot { panel: Some((f64::from(x) / 10.0, f64::from(y) / 4.0)), ..by(Edge::Right, 0.4) };
                    let l = super::layout(&m, &spot);
                    let why = format!("{:?} {spot:?}", m.full);
                    for r in [l.narrow, l.wide].into_iter().chain(l.beside) {
                        assert!(inside(l.window, r), "{why}");
                    }
                    assert_eq!((l.narrow.w, l.narrow.h), (layout(&m, Edge::Right, 0.4).narrow.w, layout(&m, Edge::Right, 0.4).narrow.h), "{why}");
                    // 放回同一个地方，位置不变
                    let again = super::layout(&m, &Spot { panel: Some(panel_at(&m, l.narrow.x, l.narrow.y)), ..spot });
                    assert_eq!(again, l, "{why}");
                    // 在左半边就往右弹，在右半边往左弹，而且都放得下
                    let b = l.beside.expect(&why);
                    assert_eq!(l.side, if l.narrow.x + l.narrow.w / 2 < m.work.x + m.work.w / 2 { Edge::Left } else { Edge::Right });
                    assert!(if l.side == Edge::Left { b.x > l.narrow.right() } else { b.right() < l.narrow.x }, "{why}");
                    for (from, to) in [(Shape::Off, Shape::Side), (Shape::Side, Shape::Below), (Shape::Off, Shape::Below)] {
                        let way = l.moving_area(from, to, s);
                        assert!(inside(way, l.shape_area(from, s)) && inside(way, l.shape_area(to, s)) && way.right() <= whole.w, "{why}");
                    }
                    let near = super::leave_zone(&m, &spot, Shape::Off);
                    assert!(near.contains(l.narrow.x - px(50.0, s), l.narrow.y) && !near.contains(l.narrow.x - px(70.0, s), l.narrow.y), "{why}");
                }
            }
            // 拖出屏幕的收回来
            assert_eq!(panel_at(&m, m.work.x - 500, m.work.bottom() + 500), (0.0, 1.0));
        }
    }

    #[test]
    fn without_the_pin_it_goes_to_the_nearest_side_at_the_same_height() {
        for m in [mon(0, 0, 1920, 1080, 1.0, true), mon(0, 0, 1920, 1200, 1.5, true), mon(-2560, 100, 2560, 1440, 1.25, false)] {
            let (w, h, room) = panel_room(&m);
            for step in 0..=20 {
                let y = room.y + room.h * step / 20;
                for (x, side) in [(room.x + 3, Edge::Left), (m.work.x + m.work.w / 2 - w / 2 - 5, Edge::Left), (m.work.x + m.work.w / 2 - w / 2 + 5, Edge::Right), (room.right(), Edge::Right)] {
                    let (edge, pos) = dock_panel(&m, x, y);
                    let l = layout(&m, edge, pos);
                    assert_eq!((edge, l.side), (side, side));
                    assert!((l.narrow.y - y).abs() <= 1, "{y} {:?}", l.narrow);
                    assert_eq!(if side == Edge::Left { l.narrow.x } else { l.narrow.right() }, if side == Edge::Left { room.x } else { room.right() + w });
                    // 挂件跟着换到这一侧，对着面板中间
                    let (bx, by) = ball(&m, edge, pos, true);
                    assert!((by - (y + h / 2)).abs() <= 1 && (bx < m.work.x + m.work.w / 2) == (side == Edge::Left));
                }
            }
            // 拖过头也一样
            assert_eq!(layout(&m, Edge::Left, dock_panel(&m, -9000, -9000).1).narrow.y, room.y);
        }
    }

    #[test]
    fn everything_shrinks_to_fit_a_small_screen() {
        // 14 寸笔记本，1920×1200，系统缩放 150%
        let laptop = mon(0, 0, 1920, 1200, 1.5, true);
        assert_eq!(laptop.zoom, 0.8);
        let share = |m: &Monitor, shape| f64::from(layout(m, Edge::Right, 0.4).body(shape).w) / f64::from(m.full.w);
        let near = |a: f64, b: f64| (a - b).abs() < 0.006;
        assert!(near(share(&laptop, Shape::Off), 0.255) && near(share(&laptop, Shape::Side), 0.54) && near(share(&laptop, Shape::Below), 0.3375));
        // 接上大显示屏，和以前一样大
        for m in [mon(0, 0, 1920, 1080, 1.0, true), mon(0, 0, 3840, 2160, 2.0, true), mon(0, 0, 2560, 1440, 1.0, true), mon(0, 0, 1080, 1920, 1.0, true)] {
            assert_eq!((m.zoom, layout(&m, Edge::Right, 0.4).narrow.w), (1.0, px(408.0, m.scale)));
        }
        assert_eq!(layout(&mon(0, 0, 1920, 1080, 1.0, true), Edge::Right, 0.4).beside.unwrap().w, 600);
        // 中等的屏幕在中间，再小也不会缩过头
        assert_eq!((mon(0, 0, 1536, 864, 1.0, true).zoom, mon(0, 0, 1920, 1080, 1.25, true).zoom), (0.9, 0.9));
        assert_eq!(mon(0, 0, 1024, 768, 1.0, true).zoom, 0.8);
    }

    #[test]
    fn the_ball_hides_a_third_and_floats_out() {
        let m = mon(0, 0, 1920, 1080, 1.0, true);
        for (edge, side) in [(Edge::Right, 1920), (Edge::Left, 0)] {
            let r = pill_rect(&m, edge, 0.4);
            let (rest, out) = (ball(&m, edge, 0.4, false), ball(&m, edge, 0.4, true));
            assert_eq!(((side - rest.0).abs(), (side - out.0).abs()), (10, 38));
            assert!(rest.1 == out.1 && r.contains(out.0, out.1));
            // 靠在边上时只占露出来的那一截
            let keep = pill_rest(&m, edge);
            assert!(inside(Rect { x: 0, y: 0, ..r }, keep) && (keep.w, keep.h) == (48, r.h));
            assert_eq!(if edge == Edge::Left { keep.x } else { keep.right() }, if edge == Edge::Left { 0 } else { r.w });
        }
    }

    #[test]
    fn keep_open_zone_reaches_the_screen_edge() {
        let m = mon(0, 0, 1920, 1080, 1.0, true);
        let z = keep_open_zone(&m, Edge::Right, 0.5, Shape::Off);
        let p = pill_rect(&m, Edge::Right, 0.5);
        assert!(z.contains(1919, p.y + 10));
        assert!(!z.contains(1000, p.y + 10));
        let far = leave_zone(&m, Edge::Right, 0.5, Shape::Off);
        let panel = layout(&m, Edge::Right, 0.5).narrow;
        assert!(!z.contains(panel.x - 40, p.y) && far.contains(panel.x - 40, p.y) && !far.contains(panel.x - 61, p.y));
        assert!(far.contains(1919, p.y) && far.contains(1700, panel.y - 40) && !far.contains(1700, panel.y - 61));
        // AI 在旁边时，鼠标在它上面也不收起
        assert!(keep_open_zone(&m, Edge::Right, 0.5, Shape::Side).contains(1000, p.y + 10));
        assert!(!keep_open_zone(&m, Edge::Right, 0.5, Shape::Below).contains(1000, p.y + 10));
    }
}

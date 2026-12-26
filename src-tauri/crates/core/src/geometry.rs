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
    pub scale: f64,
    pub primary: bool,
    /// Windows 给这块屏幕的名字，如 `\\.\DISPLAY1`
    pub name: [u16; 32],
}

impl Monitor {
    pub fn name(&self) -> String {
        let end = self.name.iter().position(|c| *c == 0).unwrap_or(32);
        String::from_utf16_lossy(&self.name[..end])
    }
}

const PANEL_W: f64 = 408.0;
const PANEL_MAX_H: f64 = 720.0;
/// 看 AI 对话时的大小
const WIDE_W: f64 = 580.0;
const WIDE_MAX_H: f64 = 940.0;
/// 面板四周留给阴影的透明边。和面板到屏幕边缘的距离相等，窗口因此正好贴到屏幕边上，
/// 滑入动画画在网页里也不会穿到隔壁屏幕。
pub const PANEL_MARGIN: f64 = 20.0;
const PANEL_GAP: f64 = PANEL_MARGIN;
const PILL_W: f64 = 52.0;
const PILL_H: f64 = 104.0;
/// 按下后移动超过这么多才算拖动，手抖一下仍然是点击
const DRAG_START: f64 = 5.0;
const BUBBLE_W: f64 = 316.0;
const BUBBLE_H: f64 = 128.0;
/// 挂件的窗口贴到屏幕最边上；视觉上的缝隙画在窗口里面
const PILL_GAP: f64 = 0.0;

fn px(v: f64, scale: f64) -> i32 {
    (v * scale).round() as i32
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
    let (w, h) = (px(BUBBLE_W, m.scale), px(BUBBLE_H, m.scale));
    let x = match edge {
        Edge::Left => pill.right(),
        Edge::Right => pill.x - w,
    };
    let y = (pill.y + pill.h / 2 - h / 2).clamp(m.work.y, (m.work.bottom() - h).max(m.work.y));
    Rect { x, y, w, h }
}

/// 面板展开后的位置，垂直方向尽量和挂件对齐，并保证整块都在工作区内。
pub fn panel_rect(m: &Monitor, edge: Edge, pos: f64, wide: bool) -> Rect {
    let gap = px(PANEL_GAP, m.scale);
    let (w, h) = if wide { (WIDE_W, WIDE_MAX_H) } else { (PANEL_W, PANEL_MAX_H) };
    let w = px(w, m.scale).min(m.work.w - 2 * gap);
    let h = px(h, m.scale).min(m.work.h - 2 * gap);
    let x = match edge {
        Edge::Left => m.work.x + gap,
        Edge::Right => m.work.right() - gap - w,
    };
    let pill = pill_rect(m, edge, pos);
    let centre = pill.y + pill.h / 2;
    let top = m.work.y + gap;
    let y = (centre - h / 2).clamp(top, (m.work.bottom() - gap - h).max(top));
    Rect { x, y, w, h }
}

/// 面板所在的窗口：面板加上一圈透明边。
pub fn panel_window(m: &Monitor, edge: Edge, pos: f64, wide: bool) -> Rect {
    let r = panel_rect(m, edge, pos, wide);
    let pad = px(PANEL_MARGIN, m.scale);
    Rect { x: r.x - pad, y: r.y - pad, w: r.w + 2 * pad, h: r.h + 2 * pad }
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

/// 鼠标在这个范围内就算还在面板上：面板四周留一点余量，并一直延伸到屏幕边缘。
pub fn keep_open_zone(m: &Monitor, edge: Edge, pos: f64, wide: bool) -> Rect {
    let r = panel_rect(m, edge, pos, wide);
    let pad = px(10.0, m.scale);
    let (left, right) = match edge {
        Edge::Left => (m.full.x, r.right() + pad),
        Edge::Right => (r.x - pad, m.full.right()),
    };
    Rect { x: left, y: r.y - pad, w: right - left, h: r.h + 2 * pad }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mon(x: i32, y: i32, w: i32, h: i32, scale: f64, primary: bool) -> Monitor {
        Monitor {
            full: Rect { x, y, w, h },
            work: Rect { x, y, w, h: h - px(48.0, scale) },
            scale,
            primary,
            name: [0; 32],
        }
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
            for edge in [Edge::Left, Edge::Right] {
                for pos in [-1.0, 0.0, 0.35, 0.5, 1.0, 2.0] {
                    assert!(inside(m.work, panel_window(&m, edge, pos, false)), "{w}x{h}@{s} {edge:?} {pos}");
                    let (small, wide) = (panel_window(&m, edge, pos, false), panel_window(&m, edge, pos, true));
                    assert!(inside(m.work, wide) && wide.w >= small.w && wide.h >= small.h, "{w}x{h}@{s} {edge:?} {pos}");
                    assert!(inside(m.work, pill_rect(&m, edge, pos)));
                }
            }
        }
    }

    #[test]
    fn panel_window_touches_the_docked_edge() {
        let m = mon(0, 0, 1920, 1080, 1.25, true);
        assert_eq!(panel_window(&m, Edge::Right, 0.5, true).right(), 1920);
        assert_eq!(panel_window(&m, Edge::Left, 0.5, false).x, 0);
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
        let (m, e, _) = dock_at(&ms, Rect { x: 1200, y: 300, w: 52, h: 104 }).unwrap();
        assert_eq!((m.name().as_str(), e), ("A", Edge::Right));
        let (m, e, p) = dock_at(&ms, Rect { x: -400, y: 5000, w: 52, h: 104 }).unwrap();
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
            let (r, p) = (bubble_window(&m, Edge::Right, pos), pill_rect(&m, Edge::Right, pos));
            assert_eq!(r.right(), p.x);
            assert!(inside(m.work, r) && r.y <= p.y + p.h / 2 && r.bottom() >= p.y + p.h / 2);
            assert_eq!(bubble_window(&m, Edge::Left, pos).x, pill_rect(&m, Edge::Left, pos).right());
        }
    }

    #[test]
    fn keep_open_zone_reaches_the_screen_edge() {
        let m = mon(0, 0, 1920, 1080, 1.0, true);
        let z = keep_open_zone(&m, Edge::Right, 0.5, false);
        let p = pill_rect(&m, Edge::Right, 0.5);
        assert!(z.contains(1919, p.y + 10));
        assert!(!z.contains(1000, p.y + 10));
    }
}

//! 面板什么时候自动收起。只看输入，不碰窗口，方便测试。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenedBy {
    /// 拖着文件碰到挂件：不抢焦点，鼠标离开就收起
    FileDrag,
    /// 快捷键、托盘或点击挂件：拿到焦点，点到别处才收起
    Focus,
}

#[derive(Debug, Clone, Copy)]
pub struct Input {
    pub now_ms: u64,
    pub cursor_inside: bool,
    pub focused: bool,
    /// 正在输入文字、录快捷键或选文件夹
    pub hold: bool,
    pub pinned: bool,
    /// 按着鼠标键，例如正在拖文件或拖滑杆
    pub mouse_down: bool,
}

pub const LEAVE_DELAY_MS: u64 = 450;

#[derive(Debug, Clone)]
pub struct AutoHide {
    by: OpenedBy,
    entered: bool,
    had_focus: bool,
    away_since: Option<u64>,
}

impl AutoHide {
    pub fn new(by: OpenedBy) -> Self {
        Self { by, entered: false, had_focus: false, away_since: None }
    }

    /// 返回 true 表示现在该收起。
    pub fn tick(&mut self, i: Input) -> bool {
        self.entered |= i.cursor_inside;
        self.had_focus |= i.focused;
        let away = match self.by {
            OpenedBy::FileDrag => self.entered && !i.cursor_inside,
            OpenedBy::Focus => self.had_focus && !i.focused && !i.cursor_inside,
        };
        if !away || i.hold || i.pinned || i.mouse_down {
            self.away_since = None;
            return false;
        }
        let since = *self.away_since.get_or_insert(i.now_ms);
        // 失去焦点已经是明确的动作，不用再等
        self.by == OpenedBy::Focus || i.now_ms.saturating_sub(since) >= LEAVE_DELAY_MS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(now_ms: u64, cursor_inside: bool) -> Input {
        Input { now_ms, cursor_inside, focused: false, hold: false, pinned: false, mouse_down: false }
    }

    #[test]
    fn file_drag_closes_after_a_short_delay() {
        let mut a = AutoHide::new(OpenedBy::FileDrag);
        assert!(!a.tick(at(0, true)));
        assert!(!a.tick(at(100, false)));
        assert!(!a.tick(at(400, false)));
        assert!(a.tick(at(100 + LEAVE_DELAY_MS, false)));
    }

    #[test]
    fn coming_back_resets_the_delay() {
        let mut a = AutoHide::new(OpenedBy::FileDrag);
        a.tick(at(0, true));
        a.tick(at(100, false));
        assert!(!a.tick(at(400, true)));
        assert!(!a.tick(at(700, false)));
        assert!(!a.tick(at(1000, false)));
        assert!(a.tick(at(1200, false)));
    }

    #[test]
    fn typing_pinning_and_dragging_keep_it_open() {
        for f in [
            |i: &mut Input| i.hold = true,
            |i: &mut Input| i.pinned = true,
            |i: &mut Input| i.mouse_down = true,
        ] {
            let mut a = AutoHide::new(OpenedBy::FileDrag);
            a.tick(at(0, true));
            for t in 1..100 {
                let mut i = at(t * 100, false);
                f(&mut i);
                assert!(!a.tick(i));
            }
        }
    }

    #[test]
    fn shortcut_open_waits_for_focus_loss_not_for_the_mouse() {
        let mut a = AutoHide::new(OpenedBy::Focus);
        assert!(!a.tick(at(0, false))); // 还没拿到焦点
        let mut i = at(5000, false);
        i.focused = true;
        assert!(!a.tick(i)); // 鼠标一直在外面也不收
        assert!(a.tick(at(5100, false)));
    }

    #[test]
    fn shortcut_open_survives_a_click_that_lands_inside() {
        let mut a = AutoHide::new(OpenedBy::Focus);
        let mut i = at(0, true);
        i.focused = true;
        a.tick(i);
        assert!(!a.tick(at(100, true)));
    }
}

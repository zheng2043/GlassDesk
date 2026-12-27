//! 面板什么时候自动收起。只看输入，不碰窗口，方便测试。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenedBy {
    /// 拖着文件碰到挂件：不抢焦点，鼠标离开就收起
    FileDrag,
    /// 快捷键、托盘或点击挂件：拿到焦点，点到别处马上收起；只是鼠标移开的话等几秒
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
    /// 键盘正在往里面打字
    pub typing: bool,
    /// 开着自己的对话框，或者还在第一次设置：鼠标离开不算走开
    pub busy: bool,
}

pub const LEAVE_DELAY_MS: u64 = 450;
/// 鼠标移走这么久，就当是用完了
pub const LINGER_MS: u64 = 3000;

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
        // 失去焦点已经是明确的动作，不用再等
        let left = self.by == OpenedBy::Focus && self.had_focus && !i.focused;
        // 鼠标从来没进来过的不算移走，例如用快捷键打开、只用键盘
        let away = !i.cursor_inside && (left || self.entered && !i.busy && !i.typing);
        if !away || i.hold || i.pinned || i.mouse_down {
            self.away_since = None;
            return false;
        }
        let since = *self.away_since.get_or_insert(i.now_ms);
        let wait = if self.by == OpenedBy::FileDrag { LEAVE_DELAY_MS } else { LINGER_MS };
        left || i.now_ms.saturating_sub(since) >= wait
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(now_ms: u64, cursor_inside: bool) -> Input {
        Input { now_ms, cursor_inside, focused: false, hold: false, pinned: false, mouse_down: false, typing: false, busy: false }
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

    /// 点开以后还拿着焦点
    fn focused(now_ms: u64, cursor_inside: bool) -> Input {
        Input { focused: true, ..at(now_ms, cursor_inside) }
    }

    #[test]
    fn moving_the_mouse_away_closes_after_a_few_seconds() {
        let mut a = AutoHide::new(OpenedBy::Focus);
        a.tick(focused(0, true));
        assert!(!a.tick(focused(1000, false)));
        assert!(!a.tick(focused(1000 + LINGER_MS - 1, false)));
        // 回来一下就重新算
        assert!(!a.tick(focused(4000, true)));
        assert!(!a.tick(focused(4100, false)));
        assert!(!a.tick(focused(4100 + LINGER_MS - 1, false)));
        assert!(a.tick(focused(4100 + LINGER_MS, false)));
    }

    #[test]
    fn moving_away_is_fine_while_pinned_typing_or_in_a_dialog() {
        for f in [
            |i: &mut Input| i.pinned = true,
            |i: &mut Input| i.hold = true,
            |i: &mut Input| i.mouse_down = true,
            |i: &mut Input| i.typing = true,
            |i: &mut Input| i.busy = true,
        ] {
            let mut a = AutoHide::new(OpenedBy::Focus);
            a.tick(focused(0, true));
            for t in 1..100 {
                let mut i = focused(t * 100, false);
                f(&mut i);
                assert!(!a.tick(i));
            }
            // 做完以后从头等
            assert!(!a.tick(focused(10_000, false)));
            assert!(a.tick(focused(10_000 + LINGER_MS, false)));
        }
    }

    #[test]
    fn clicking_elsewhere_still_closes_at_once() {
        let mut a = AutoHide::new(OpenedBy::Focus);
        a.tick(focused(0, true));
        a.tick(focused(100, false));
        assert!(a.tick(at(200, false)));
    }

    #[test]
    fn shortcut_open_waits_for_focus_loss_until_the_mouse_has_been_there() {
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

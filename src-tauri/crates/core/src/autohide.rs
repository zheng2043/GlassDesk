//! 面板什么时候自动收起。只看输入，不碰窗口，方便测试。

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenedBy {
    /// 拖着文件碰到挂件：不抢焦点
    FileDrag,
    /// 快捷键、托盘或点击挂件：拿到焦点
    Focus,
}

#[derive(Debug, Clone, Copy)]
pub struct Input {
    pub now_ms: u64,
    /// 鼠标就在面板上
    pub cursor_inside: bool,
    /// 鼠标在面板上，或者离得还不远
    pub cursor_near: bool,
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

/// 停下打字这么久，才算打完了
pub const TYPED_MS: u64 = 2000;

/// 点到别处，或者鼠标来过又离远了，就马上收起。
#[derive(Debug, Clone, Default)]
pub struct AutoHide {
    entered: bool,
    had_focus: bool,
    typed_at: Option<u64>,
}

impl AutoHide {
    pub fn new() -> Self {
        Self::default()
    }

    /// 面板自己换了大小或位置：鼠标没动却落到了外面，不算走开。
    pub fn resized(&mut self) {
        self.entered = false;
    }

    /// 返回 true 表示现在该收起。
    pub fn tick(&mut self, i: Input) -> bool {
        self.entered |= i.cursor_inside;
        self.had_focus |= i.focused;
        if i.typing {
            self.typed_at = Some(i.now_ms);
        }
        // 选完文件回来时鼠标多半在外面，要等它再进来过、再离开才算走
        if (i.hold || i.busy) && !i.cursor_near {
            self.entered = false;
        }
        let clicked_away = self.had_focus && !i.focused && !i.cursor_inside;
        // 鼠标从来没进来过的不算移走，例如用快捷键打开、只用键盘
        let moved_away = self.entered && !i.cursor_near && self.typed_at.is_none_or(|t| i.now_ms.saturating_sub(t) >= TYPED_MS);
        (clicked_away || moved_away) && !i.hold && !i.pinned && !i.mouse_down
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 点开以后还拿着焦点，鼠标在上面或者离远了
    fn at(now_ms: u64, inside: bool) -> Input {
        Input { now_ms, cursor_inside: inside, cursor_near: inside, focused: true, hold: false, pinned: false, mouse_down: false, typing: false, busy: false }
    }

    #[test]
    fn moving_far_enough_away_closes_at_once() {
        let mut a = AutoHide::new();
        assert!(!a.tick(at(0, true)));
        // 只是滑出去一点，还在附近
        assert!(!a.tick(Input { cursor_near: true, ..at(80, false) }));
        assert!(!a.tick(at(160, true)));
        assert!(a.tick(at(240, false)));
    }

    #[test]
    fn works_the_same_when_a_file_drag_opened_it() {
        let mut a = AutoHide::new();
        let drag = |t, inside| Input { focused: false, mouse_down: true, ..at(t, inside) };
        a.tick(drag(0, true));
        assert!(!a.tick(drag(80, false)), "还拖着文件");
        assert!(a.tick(Input { focused: false, ..at(160, false) }));
    }

    #[test]
    fn pinned_or_dragging_keeps_it_open() {
        for f in [|i: &mut Input| i.pinned = true, |i: &mut Input| i.mouse_down = true] {
            let mut a = AutoHide::new();
            a.tick(at(0, true));
            for t in 1..100 {
                let mut i = at(t * 100, false);
                f(&mut i);
                assert!(!a.tick(i));
            }
            assert!(a.tick(at(10_000, false)));
        }
    }

    #[test]
    fn typing_is_not_cut_short() {
        let mut a = AutoHide::new();
        a.tick(at(0, true));
        for t in 1..20 {
            // 每秒打一个字，中间的空当也不收
            assert!(!a.tick(Input { typing: true, ..at(t * 1000, false) }));
            assert!(!a.tick(at(t * 1000 + 500, false)));
        }
        assert!(!a.tick(at(19_000 + TYPED_MS - 1, false)));
        assert!(a.tick(at(19_000 + TYPED_MS, false)));
    }

    #[test]
    fn coming_back_from_a_dialog_does_not_close_it() {
        for f in [|i: &mut Input| i.hold = true, |i: &mut Input| i.busy = true] {
            let mut a = AutoHide::new();
            a.tick(at(0, true));
            let mut i = at(100, false);
            f(&mut i);
            assert!(!a.tick(i));
            assert!(!a.tick(at(200, false)), "对话框刚关，鼠标还在外面");
            assert!(!a.tick(at(300, true)));
            assert!(a.tick(at(400, false)));
        }
    }

    #[test]
    fn clicking_elsewhere_closes_even_right_beside_it() {
        let mut a = AutoHide::new();
        a.tick(at(0, true));
        assert!(a.tick(Input { cursor_near: true, focused: false, ..at(100, false) }));
    }

    #[test]
    fn a_shortcut_open_waits_until_the_mouse_has_been_there() {
        let mut a = AutoHide::new();
        assert!(!a.tick(Input { focused: false, ..at(0, false) })); // 还没拿到焦点
        assert!(!a.tick(at(5000, false))); // 鼠标一直在外面也不收
        assert!(a.tick(Input { focused: false, ..at(5100, false) }));
    }

    #[test]
    fn folding_the_ai_away_under_the_mouse_does_not_close_the_panel() {
        let mut a = AutoHide::new();
        a.tick(at(0, true));
        a.resized();
        assert!(!a.tick(at(100, false)));
        assert!(!a.tick(at(200, true)));
        assert!(a.tick(at(300, false)));
    }

    #[test]
    fn survives_a_click_that_lands_inside() {
        let mut a = AutoHide::new();
        a.tick(at(0, true));
        assert!(!a.tick(Input { focused: false, ..at(100, true) }));
    }
}

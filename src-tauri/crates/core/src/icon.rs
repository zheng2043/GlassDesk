//! 从图标文件或程序里挑一张大小最合适的图。一个图标里通常有 16 到 256 好几种大小。

/// 界面上最大用到这么多点（48 点的图标在 200% 缩放下）
const WANT: u32 = 96;

#[derive(Debug, Clone, Copy, PartialEq)]
struct Entry {
    side: u32,
    bits: u16,
    len: u32,
    /// `.ico` 里是位置，程序里是编号
    at: u32,
}

fn entries(b: &[u8], step: usize) -> Vec<Entry> {
    let u16_at = |i: usize| Some(u16::from_le_bytes(b.get(i..i + 2)?.try_into().ok()?));
    let u32_at = |i: usize| Some(u32::from_le_bytes(b.get(i..i + 4)?.try_into().ok()?));
    if u16_at(0) != Some(0) || u16_at(2) != Some(1) {
        return vec![];
    }
    let one = |i: usize| {
        let at = 6 + i * step;
        let (side, colours) = (*b.get(at)?, *b.get(at + 2)?);
        // 没写色数的，按有没有调色板猜
        let bits = u16_at(at + 6)?.max(if colours == 0 { 24 } else { 4 });
        let place = if step == 16 { u32_at(at + 12)? } else { u16_at(at + 12)?.into() };
        Some(Entry { side: if side == 0 { 256 } else { side.into() }, bits, len: u32_at(at + 8)?, at: place })
    };
    (0..u16_at(4).unwrap_or(0) as usize).map_while(one).collect()
}

/// 够大的里挑最小的，都不够大就挑最大的；一样大时颜色多的优先。
fn best(all: &[Entry]) -> Option<Entry> {
    all.iter()
        .copied()
        .max_by_key(|e| if e.side >= WANT { (1, -(e.side as i64), e.bits) } else { (0, e.side as i64, e.bits) })
}

/// `.ico` 文件里最合适的一张，返回边长和内容。
pub fn from_ico(b: &[u8]) -> Option<(u32, &[u8])> {
    let e = best(&entries(b, 16))?;
    Some((e.side, b.get(e.at as usize..(e.at as usize).checked_add(e.len as usize)?)?))
}

/// 程序里的一组图标，返回边长和要取的编号。
pub fn from_group(b: &[u8]) -> Option<(u32, u16)> {
    best(&entries(b, 14)).map(|e| (e.side, e.at as u16))
}

/// 换算成网页要的红绿蓝和不透明度。`multiplied` 表示颜色乘过不透明度；
/// `mask` 是老图标另存的透明部分。小图标周围一大圈空白也裁掉。
pub fn tidy(w: usize, h: usize, mut px: Vec<u8>, multiplied: bool, mask: Option<&[u8]>) -> (u32, Vec<u8>) {
    let no_alpha = px.chunks_exact(4).all(|p| p[3] == 0);
    for (i, p) in px.chunks_exact_mut(4).enumerate() {
        let a = match mask {
            _ if !no_alpha => p[3],
            Some(m) if m.get(i * 4).is_some_and(|v| *v != 0) => 0,
            _ => 255,
        };
        let full = |c: u8| if a == 0 { 0 } else if multiplied { (c as u32 * 255 / a as u32).min(255) as u8 } else { c };
        (p[0], p[1], p[2], p[3]) = (full(p[2]), full(p[1]), full(p[0]), a);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if px[(y * w + x) * 4 + 3] > 8 {
                (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x + 1), y1.max(y + 1));
            }
        }
    }
    let side = x1.saturating_sub(x0).max(y1.saturating_sub(y0));
    if side == 0 || w != h || side * 10 > w * 7 {
        return (w as u32, px);
    }
    let from = |a: usize, b: usize| ((a + b) / 2).saturating_sub(side / 2).min(w - side);
    let (left, top) = (from(x0, x1), from(y0, y1));
    let cut = (top..top + side).flat_map(|y| px[(y * w + left) * 4..(y * w + left + side) * 4].to_vec()).collect();
    (side as u32, cut)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// (边长, 色深)，内容是它的序号
    fn ico(all: &[(u8, u16)]) -> Vec<u8> {
        let mut b = vec![0, 0, 1, 0, all.len() as u8, 0];
        for (i, (side, bits)) in all.iter().enumerate() {
            b.extend([*side, *side, 0, 0, 1, 0]);
            b.extend(bits.to_le_bytes());
            b.extend(1u32.to_le_bytes());
            b.extend((6 + 16 * all.len() as u32 + i as u32).to_le_bytes());
        }
        b.extend(0..all.len() as u8);
        b
    }

    #[test]
    fn picks_the_size_that_stays_sharp() {
        let pick = |all: &[(u8, u16)]| from_ico(&ico(all)).map(|(s, b)| (s, b[0]));
        // 0 表示 256
        assert_eq!(pick(&[(16, 32), (32, 32), (48, 32), (0, 32)]), Some((256, 3)));
        assert_eq!(pick(&[(0, 32), (128, 32), (48, 32)]), Some((128, 1)));
        assert_eq!(pick(&[(16, 32), (48, 8), (48, 32), (32, 32)]), Some((48, 2)));
        assert_eq!(pick(&[]), None);
        assert_eq!(from_ico(b"not an icon"), None);
        // 写坏的长度不会越界
        let mut bad = ico(&[(48, 32)]);
        bad[14..18].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(from_ico(&bad), None);
    }

    #[test]
    fn small_icons_are_cut_out_and_colours_restored() {
        // 10×10 里只有中间 2×2 有东西，半透明的红
        let mut px = vec![0u8; 400];
        for (x, y) in [(4, 4), (5, 4), (4, 5), (5, 5)] {
            px[(y * 10 + x) * 4..][..4].copy_from_slice(&[0, 0, 128, 128]);
        }
        assert_eq!(tidy(10, 10, px.clone(), true, None), (2, [255, 0, 0, 128].repeat(4)));
        assert_eq!(tidy(10, 10, px, false, None), (2, [128, 0, 0, 128].repeat(4)));
        // 没有透明度的老图标，看另存的那一份
        let old = [3, 2, 1, 0].repeat(4);
        assert_eq!(tidy(2, 2, old.clone(), false, None), (2, [1, 2, 3, 255].repeat(4)));
        let mask = [[0, 0, 0, 0], [255, 255, 255, 0], [0, 0, 0, 0], [0, 0, 0, 0]].concat();
        assert_eq!(tidy(2, 2, old, false, Some(&mask)).1[4..8], [0, 0, 0, 0]);
    }
}

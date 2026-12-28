import type { Block } from './backend'

/** 离屏幕边至少这么远，和后台 geometry.rs 里的一致 */
const GAP = 20

/** 面板的主体能移动多远还在屏幕里 */
export function clampMove(b: Block, window: Block, dx: number, dy: number): [number, number] {
  const keep = (from: number, long: number, room: number, d: number) => Math.min(Math.max(d, GAP - from), Math.max(GAP - from, room - GAP - long - from))
  return [keep(b.x, b.w, window.w, dx), keep(b.y, b.h, window.h, dy)]
}

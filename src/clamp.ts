import type { Block } from './backend'

/** 离屏幕边至少这么远，和后台 geometry.rs 里的一致 */
const GAP = 20

/** 面板的主体能移动多远还在屏幕里 */
export function clampMove(b: Block, window: Block, dx: number, dy: number): [number, number] {
  const keep = (from: number, long: number, room: number, d: number) => Math.min(Math.max(d, GAP - from), Math.max(GAP - from, room - GAP - long - from))
  return [keep(b.x, b.w, window.w, dx), keep(b.y, b.h, window.h, dy)]
}

/** 滑多久，越远稍微久一点 */
const timeFor = (far: number) => 300 + Math.min(220, far / 4)

/**
 * 吸到屏幕边上：`ms` 毫秒时还剩几成的路，停稳了是 0。
 * 到了会冲过头一点再弹回来，但不超过 12 像素，不会撞出屏幕。
 */
export function glide(ms: number, far: number): number {
  const t = ms / timeFor(far)
  if (t >= 1) return 0
  const left = Math.exp(-5.4 * t) * Math.cos(6.4 * t)
  return Math.max(left, -12 / far) * (1 - t ** 6)
}

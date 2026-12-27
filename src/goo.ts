/** AI 从面板旁边弹出来、收回去时玻璃的形状。全是纯计算，单位是窗口里的 CSS 像素。 */
import type { Block, Blocks } from './backend'

/** off 是没开，side 在旁边，below 在导航下面 */
export type Shape = 'off' | 'side' | 'below'

interface Box {
  x0: number
  x1: number
  y0: number
  y1: number
  r: number
}
export interface Frame {
  panel: Block
  /** 连在一起画的几块，第一块是面板 */
  boxes: Box[]
  /** 靠近时粘在一起的程度 */
  k: number
  /** 面板变大了多少，0 到 1；玻璃的明暗跟着换 */
  grown: number
  /** AI 那块内容摆在哪里、有多清楚 */
  at: 'side' | 'below'
  ai: number
  /** 页面内容 */
  page: number
}

const mix = (a: number, b: number, t: number) => a + (b - a) * t
/** t 走到 a 和 z 之间的第几成 */
const part = (t: number, a: number, z: number) => Math.min(1, Math.max(0, (t - a) / (z - a)))
const ease = (t: number) => t * t * (3 - 2 * t)
const out = (t: number) => 1 - (1 - t) ** 3
/** 超出一点再弹回来，像气泡 */
const spring = (t: number) => (t >= 1 ? 1 : 1 - Math.exp(-6.4 * t) * Math.cos(5.4 * t))

const ROUND = 30
/** 小脖子的中间离面板顶上多远，正对着 AI 按钮 */
const NECK = 36
const box = (b: Block, r = ROUND): Box => ({ x0: b.x, x1: b.x + b.w, y0: b.y, y1: b.y + b.h, r })
const block = (b: Box): Block => ({ x: b.x0, y: b.y0, w: b.x1 - b.x0, h: b.y1 - b.y0 })
const flip = (b: Block, w: number): Block => ({ ...b, x: w - b.x - b.w })

/** 每一段路怎么走。反过来走就是倒着放 */
export type Leg = 'pop' | 'tuck' | 'fold'
export const LEGS: Record<Leg, { from: Shape; to: Shape; ms: number; back: number }> = {
  pop: { from: 'off', to: 'side', ms: 750, back: 550 },
  tuck: { from: 'side', to: 'below', ms: 750, back: 700 },
  fold: { from: 'off', to: 'below', ms: 420, back: 360 },
}
export const legOf = (a: Shape, b: Shape): Leg | null => (Object.keys(LEGS) as Leg[]).find((l) => [LEGS[l].from, LEGS[l].to].includes(a) && [LEGS[l].from, LEGS[l].to].includes(b) && a !== b) ?? null

/** 走到 `t`（0 到 1）时的样子。`slot` 是导航下面留给 AI 的那一块。靠左停靠时左右反过来 */
export function frameOf(leg: Leg, t: number, blocks: Blocks, left: boolean): Frame {
  if (!left) return right(leg, t, blocks)
  const w = blocks.window.w
  const f = right(leg, t, { window: blocks.window, narrow: flip(blocks.narrow, w), wide: flip(blocks.wide, w), beside: blocks.beside && flip(blocks.beside, w) })
  return { ...f, panel: flip(f.panel, w), boxes: f.boxes.map((b) => ({ ...b, x0: w - b.x1, x1: w - b.x0 })) }
}

function right(leg: Leg, t: number, { narrow, wide, beside }: Blocks): Frame {
  const small = box(narrow)
  const big = box(wide)
  const grow = (x: number, y: number): Box => ({ x0: mix(small.x0, big.x0, x), x1: small.x1, y0: mix(small.y0, big.y0, y), y1: mix(small.y1, big.y1, y), r: ROUND })
  if (leg === 'fold' || !beside) {
    const p = grow(ease(t), ease(t))
    return { panel: block(p), boxes: [p], k: 1, grown: t, at: 'below', ai: ease(part(t, 0.6, 1)), page: 1 - part(t, 0, 0.35) }
  }
  const side = box(beside)
  const middle = small.y0 + NECK
  const neck = (thick: number, end: number, p: Box): Box => ({ x0: Math.min(end - 26, p.x0 - 10), x1: p.x0 + 24, y0: middle - thick, y1: middle + thick, r: 22 })
  if (leg === 'pop') {
    // 先从面板边上鼓出一小滴，再往旁边和下面撑开
    const born = out(part(t, 0, 0.3))
    const seed = mix(4, 34, born)
    const x1 = mix(small.x0 + 34, side.x1, out(part(t, 0.02, 0.42)))
    const drop: Box = {
      x0: mix(x1 - 2 * seed, side.x0, spring(part(t, 0.24, 1))),
      x1,
      y0: mix(middle - seed, side.y0, out(part(t, 0.2, 0.6))),
      y1: mix(middle + seed, side.y1, ease(out(part(t, 0.16, 0.95)))),
      r: mix(130, ROUND, ease(part(t, 0.35, 0.95))),
    }
    return { panel: narrow, boxes: t > 0 ? [small, drop, neck(mix(5, 22, born), x1, small)] : [small], k: 18 + 34 * Math.sin(Math.PI * t), grown: 0, at: 'side', ai: ease(part(t, 0.6, 1)), page: 1 }
  }
  // 往回流进面板，面板同时变宽，接住它
  const p = grow(spring(part(t, 0.12, 1)), ease(part(t, 0.1, 0.9)))
  const m = ease(part(t, 0, 0.8))
  const gone: Box = {
    x0: mix(side.x0, big.x0 + 16, m),
    x1: mix(side.x1, big.x1 - 16, m),
    y0: mix(side.y0, big.y0 + 205, ease(part(t, 0.1, 0.75))),
    y1: mix(side.y1, big.y1 - 14, m),
    r: mix(ROUND, 18, m),
  }
  const boxes = [p]
  if (t < 0.97) boxes.push(gone)
  if (t < 0.4) boxes.push(neck(22 * (1 - part(t, 0, 0.4)), gone.x1, p))
  return { panel: block(p), boxes, k: 18 + 30 * Math.sin(Math.PI * t), grown: part(t, 0.12, 0.8), at: t < 0.45 ? 'side' : 'below', ai: Math.max(1 - part(t, 0, 0.18), ease(part(t, 0.72, 1))), page: 1 - part(t, 0, 0.28) }
}

/** 到圆角矩形边上的距离，里面是负的 */
function distance(x: number, y: number, b: Box): number {
  const w = (b.x1 - b.x0) / 2
  const h = (b.y1 - b.y0) / 2
  const r = Math.max(0, Math.min(b.r, w, h))
  const dx = Math.abs(x - (b.x0 + b.x1) / 2) - w + r
  const dy = Math.abs(y - (b.y0 + b.y1) / 2) - h + r
  return Math.hypot(Math.max(dx, 0), Math.max(dy, 0)) + Math.min(Math.max(dx, dy), 0) - r
}

/** 每一格多大，和一大片格子一起跳过时一片有几格 */
const STEP = 3
const TILE = 8

/** 几块粘在一起以后的外形，直接给 SVG 或 clip-path 用。 */
export function outline({ boxes, k }: Pick<Frame, 'boxes' | 'k'>): string {
  const top = Math.min(...boxes.map((b) => b.y0))
  const bottom = Math.max(...boxes.map((b) => b.y1))
  const from = Math.min(...boxes.map((b) => b.x0))
  const to = Math.max(...boxes.map((b) => b.x1))
  // 粘合会让边稍微鼓出去，上下和两头仍然是平的
  const field = (x: number, y: number) => {
    let d = distance(x, y, boxes[0])
    for (let i = 1; i < boxes.length; i++) {
      const e = distance(x, y, boxes[i])
      const h = Math.max(k - Math.abs(d - e), 0) / k
      d = Math.min(d, e) - (h * h * k) / 4
    }
    return Math.max(d, top - y, y - bottom, from - x, x - to)
  }
  const x0 = from - 2 * STEP
  const y0 = top - 2 * STEP
  const nx = Math.ceil((to - x0) / STEP) + 3
  const ny = Math.ceil((bottom - y0) / STEP) + 3
  const f = new Float32Array(nx * ny).fill(NaN)
  const at = (i: number, j: number) => {
    const n = j * nx + i
    if (Number.isNaN(f[n])) f[n] = field(x0 + i * STEP, y0 + j * STEP) || 1e-4
    return f[n]
  }
  // 每条边从哪里到哪里，里面总在同一侧，首尾接起来就是一圈
  const next = new Map<number, number>()
  const spot = new Map<number, string>()
  const edge = (i: number, j: number, down: boolean) => {
    const id = (j * nx + i) * 2 + (down ? 1 : 0)
    if (!spot.has(id)) {
      const a = at(i, j)
      const t = a / (a - (down ? at(i, j + 1) : at(i + 1, j)))
      spot.set(id, `${(x0 + (i + (down ? 0 : t)) * STEP).toFixed(1)} ${(y0 + (j + (down ? t : 0)) * STEP).toFixed(1)}`)
    }
    return id
  }
  const reach = (TILE * STEP * Math.SQRT2) / 2 + 1
  for (let tj = 0; tj < ny - 1; tj += TILE)
    for (let ti = 0; ti < nx - 1; ti += TILE) {
      // 离边很远的一整片不用一格格看
      if (Math.abs(field(x0 + (ti + TILE / 2) * STEP, y0 + (tj + TILE / 2) * STEP)) > reach) continue
      for (let j = tj; j < Math.min(tj + TILE, ny - 1); j++)
        for (let i = ti; i < Math.min(ti + TILE, nx - 1); i++) {
          const kind = (at(i, j) < 0 ? 8 : 0) + (at(i + 1, j) < 0 ? 4 : 0) + (at(i + 1, j + 1) < 0 ? 2 : 0) + (at(i, j + 1) < 0 ? 1 : 0)
          if (kind === 0 || kind === 15) continue
          for (const [a, b] of TURNS[kind]) next.set(side(a, i, j, edge), side(b, i, j, edge))
        }
    }
  let path = ''
  while (next.size) {
    const start = next.keys().next().value!
    let now: number | undefined = start
    let ring = ''
    while (now !== undefined && next.has(now)) {
      ring += `${ring ? 'L' : 'M'}${spot.get(now)}`
      const after: number | undefined = next.get(now)
      next.delete(now)
      now = after
    }
    path += ring + 'Z'
  }
  return path
}

type Side = 'T' | 'R' | 'B' | 'L'
const side = (s: Side, i: number, j: number, edge: (i: number, j: number, down: boolean) => number) => (s === 'T' ? edge(i, j, false) : s === 'B' ? edge(i, j + 1, false) : s === 'L' ? edge(i, j, true) : edge(i + 1, j, true))
/** 四个角里哪几个在里面，边就从哪一侧进、哪一侧出 */
const TURNS: Record<number, [Side, Side][]> = {
  1: [['L', 'B']], 2: [['B', 'R']], 3: [['L', 'R']], 4: [['R', 'T']], 5: [['L', 'T'], ['R', 'B']], 6: [['B', 'T']], 7: [['L', 'T']],
  8: [['T', 'L']], 9: [['T', 'B']], 10: [['T', 'R'], ['B', 'L']], 11: [['T', 'R']], 12: [['R', 'L']], 13: [['R', 'B']], 14: [['B', 'L']],
}

/** AI 从面板旁边弹出来、收回去时玻璃的形状。全是纯计算，单位是窗口里的 CSS 像素。 */
import type { Block, Blocks } from './backend'
import { arc, burst } from './burst'

/** off 是没开，side 在旁边，below 在导航下面 */
export type Shape = 'off' | 'side' | 'below'

interface Box {
  x0: number
  x1: number
  y0: number
  y1: number
  r: number
}
type Point = [number, number]
/** 几块玻璃各在哪里 */
type Places = Omit<Blocks, 'ball' | 'left' | 'free'>
export interface Frame {
  panel: Block
  /** 连在一起画的几块，第一块是面板 */
  boxes: Box[]
  /** 靠近时粘在一起的程度 */
  k: number
  /** 每一块各画各的边时，一块一圈；有它就不看上面两个 */
  rings?: Point[][]
  /** 画在最上面的高光和碎片，一段 SVG */
  bits?: string
  /** 面板里的内容左右晃多少 */
  sway?: number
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
export type Leg = 'pop' | 'tuck' | 'fold' | 'burst'
export const LEGS: Record<Leg, { from: Shape; to: Shape; ms: number; back: number }> = {
  pop: { from: 'off', to: 'side', ms: 750, back: 550 },
  tuck: { from: 'side', to: 'below', ms: 750, back: 700 },
  fold: { from: 'off', to: 'below', ms: 420, back: 360 },
  burst: { from: 'side', to: 'off', ms: 1330, back: 1330 },
}
/** 关掉旁边的 AI 时不倒着放，气泡缩小、破裂 */
export const legOf = (a: Shape, b: Shape): Leg | null => {
  if (a === 'side' && b === 'off') return 'burst'
  const ends = (l: Leg) => [LEGS[l].from, LEGS[l].to]
  return (Object.keys(LEGS) as Leg[]).find((l) => a !== b && ends(l).includes(a) && ends(l).includes(b)) ?? null
}

/** 走到 `t`（0 到 1）时的样子。`slot` 是导航下面留给 AI 的那一块。靠左停靠时左右反过来 */
export function frameOf(leg: Leg, t: number, blocks: Places, left: boolean): Frame {
  if (!left) return right(leg, t, blocks)
  const w = blocks.window.w
  const f = right(leg, t, { window: blocks.window, narrow: flip(blocks.narrow, w), wide: flip(blocks.wide, w), beside: blocks.beside && flip(blocks.beside, w) })
  return {
    ...f,
    panel: flip(f.panel, w),
    boxes: f.boxes.map((b) => ({ ...b, x0: w - b.x1, x1: w - b.x0 })),
    rings: f.rings?.map((ring) => ring.map(([x, y]): Point => [w - x, y])),
    bits: f.bits && `<g transform="translate(${w} 0) scale(-1 1)">${f.bits}</g>`,
    sway: f.sway && -f.sway,
  }
}

function right(leg: Leg, t: number, { narrow, wide, beside }: Places): Frame {
  const small = box(narrow)
  const big = box(wide)
  const grow = (x: number, y: number): Box => ({ x0: mix(small.x0, big.x0, x), x1: small.x1, y0: mix(small.y0, big.y0, y), y1: mix(small.y1, big.y1, y), r: ROUND })
  if (leg === 'burst' && beside) return closing(t * LEGS.burst.ms, narrow, beside)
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
    const boxes = t > 0 ? [small, drop] : [small]
    let k = 18 + 34 * Math.sin(Math.PI * Math.min(t, 0.5))
    if (t > 0) {
      // 脖子越拉越细，断开，两头缩回去，成了两个气泡
      k = mix(k, 12, ease(part(t, 0.5, 0.74)))
      const thin = mix(22, 2.2, ease(part(t, 0.5, 0.84)))
      if (t < 0.84) boxes.push(neck(Math.min(thin, mix(5, 22, born)), x1, small))
      else if (t < 0.97) {
        const tip = 6.4 * (1 - out(part(t, 0.84, 0.97)))
        const end = { y0: middle - 3, y1: middle + 3, r: 3 }
        boxes.push({ ...end, x0: small.x0 - tip, x1: small.x0 + 24 }, { ...end, x0: side.x1 - 24, x1: side.x1 + tip })
      }
      k = mix(k, 1, part(t, 0.86, 1))
    }
    return { panel: narrow, boxes, k, grown: 0, at: 'side', ai: ease(part(t, 0.6, 1)), page: 1 }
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
  // 先从中间连上，再粘成一整块
  if (t > 0.02 && t < 0.4) boxes.push(neck(22 * Math.sin(Math.PI * part(t, 0.02, 0.4)), gone.x1, p))
  const k = mix(1, 18 + 30 * Math.sin(Math.PI * t), part(t, 0, 0.12))
  return { panel: block(p), boxes, k, grown: part(t, 0.12, 0.8), at: t < 0.45 ? 'side' : 'below', ai: Math.max(1 - part(t, 0, 0.18), ease(part(t, 0.72, 1))), page: 1 - part(t, 0, 0.28) }
}

/** 气泡缩到这么大、在面板顶上往下这么远的地方破裂，是第几毫秒 */
const SPOT = 92
const SMALL = 50
const BURST = 430
/** 气泡压在面板边上多深，把边吸得鼓出来多少，两条边中间一直留多宽的缝 */
const PRESS = 15
const TUG = 5
const GAP = 2.5

/** 关掉旁边的 AI：气泡贴着面板左上角越缩越快，一到最小就破裂；面板的边像果冻一样弹几下。`ms` 是第几毫秒 */
function closing(ms: number, narrow: Block, beside: Block): Frame {
  const small = box(narrow)
  const side = box(beside)
  const wall = small.x0
  const y = small.y0 + SPOT
  const still = { panel: narrow, k: 1, grown: 0, at: 'side' as const, page: 1 }
  if (ms < BURST) {
    const shrink = 1 - (1 - part(ms, 20, BURST) ** 1.5) ** 1.15
    const w = mix(beside.w, 2 * SMALL, shrink)
    const h = mix(beside.h, 2 * SMALL, shrink)
    const x1 = mix(side.x1, wall + PRESS, ease(part(ms, 120, 300)))
    const cy = mix((side.y0 + side.y1) / 2, y, shrink)
    const bubble = { x0: x1 - w, x1, y0: cy - h / 2, y1: cy + h / 2, r: mix(ROUND, Math.min(w, h) / 2, ease(part(ms, 60, 360))) }
    const reach = TUG * ease(part(ms, 220, BURST))
    const shine = 0.34 * ease(part(ms, 250, 400))
    return {
      ...still,
      boxes: [small, bubble],
      rings: [jelly(small, y, reach, 0, 0), pressed(bubble, (at) => wall - reach * near(at - y) - GAP)],
      bits: shine ? `<path d="${arc(x1 - w / 2, cy, SMALL * 0.8, 202, 250)}" fill="none" stroke="#e6f0fc" stroke-opacity="${shine.toFixed(3)}" stroke-width="4" stroke-linecap="round" filter="url(#burst-soft)"/>` : '',
      ai: 1 - part(ms, 0, 120),
    }
  }
  const u = ms - BURST
  const bump = Math.exp(-u / 170) * (TUG * Math.cos(u / 38) - 14 * Math.sin(u / 38))
  return {
    ...still,
    boxes: [small],
    rings: [jelly(small, y, bump, u / 40, 5.2 * Math.exp(-u / 240) * part(u, 0, 60))],
    bits: burst(wall + PRESS - SMALL, y, SMALL, (u + 8) / 360, 1),
    sway: 2.6 * Math.exp(-u / 190) * Math.sin(u / 36),
    ai: 0,
  }
}

/** 离气泡越近，边被带动得越多 */
const near = (dy: number) => Math.exp(-(dy ** 2) / (2 * 46 ** 2))

/** 沿着圆角矩形走一圈，每个点带着朝外的方向 */
function around(b: Box, step: number, add: (x: number, y: number, nx: number, ny: number) => void) {
  const r = Math.min(b.r, (b.x1 - b.x0) / 2, (b.y1 - b.y0) / 2)
  const corners: [number, number, number][] = [[b.x0 + r, b.y0 + r, 180], [b.x1 - r, b.y0 + r, 270], [b.x1 - r, b.y1 - r, 0], [b.x0 + r, b.y1 - r, 90]]
  corners.forEach(([cx, cy, from], i) => {
    const turns = Math.max(4, Math.ceil((r * Math.PI) / 2 / Math.min(step, 4)))
    for (let n = 0; n <= turns; n++) {
      const a = ((from + (n * 90) / turns) * Math.PI) / 180
      add(cx + r * Math.cos(a), cy + r * Math.sin(a), Math.cos(a), Math.sin(a))
    }
    // 到下一个角之间的直边
    const [nx, ny] = [[0, -1], [1, 0], [0, 1], [-1, 0]][i]
    const [tx, ty] = corners[(i + 1) % 4]
    const long = Math.abs(tx - cx) + Math.abs(ty - cy)
    for (let d = step; d < long; d += step) add(cx + nx * r + Math.sign(tx - cx) * d, cy + ny * r + Math.sign(ty - cy) * d, nx, ny)
  })
}

/** 面板的外框。`bump` 是左边 `at` 那里鼓出去多少，另外有一道波沿着边传开 */
function jelly(b: Box, at: number, bump: number, phase: number, amp: number): Point[] {
  const ring: Point[] = []
  around(b, 6, (x, y, nx, ny) => {
    const far = Math.hypot(x - b.x0, y - at)
    const wave = amp * Math.exp(-far / 330) * Math.cos(far / 62 - phase)
    const push = x < b.x0 + b.r ? bump * near(y - at) : 0
    ring.push([x + nx * (wave + push), y + ny * wave])
  })
  return ring
}

/** 气泡贴在墙上：碰到的那一面压平，圆角收得很柔，自己的边是完整的一圈 */
function pressed(b: Box, wall: (y: number) => number): Point[] {
  const SOFT = 9
  const ring: Point[] = []
  around(b, 5, (x, y) => {
    const w = wall(y)
    const h = Math.max(SOFT - Math.abs(x - w), 0) / SOFT
    ring.push([Math.min(x, w) - (h * h * SOFT) / 4, y])
  })
  return ring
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
export function outline({ boxes, k, rings }: Pick<Frame, 'boxes' | 'k' | 'rings'>): string {
  if (rings) return rings.map((ring) => `M${ring.map(([x, y]) => `${x.toFixed(1)} ${y.toFixed(1)}`).join('L')}Z`).join('')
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

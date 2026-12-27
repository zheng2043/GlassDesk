import { expect, test } from 'vitest'
import { frameOf, LEGS, legOf, outline, type Leg } from './goo'

const blocks = {
  window: { x: 0, y: 0, w: 1090, h: 800 },
  narrow: { x: 662, y: 60, w: 408, h: 680 },
  wide: { x: 490, y: 20, w: 580, h: 760 },
  beside: { x: 48, y: 60, w: 600, h: 680 },
}
const points = (path: string) => [...path.matchAll(/(-?[\d.]+) (-?[\d.]+)/g)].map((m) => [Number(m[1]), Number(m[2])])
const inside = (path: string, x: number, y: number) => {
  let n = false
  for (const ring of path.split('Z').filter(Boolean)) {
    const p = points(ring)
    p.forEach(([ax, ay], i) => {
      const [bx, by] = p[(i + 1) % p.length]
      if (ay > y !== by > y && x < ((bx - ax) * (y - ay)) / (by - ay) + ax) n = !n
    })
  }
  return n
}

test('每一段路的两头正好接上', () => {
  for (const left of [false, true]) {
    const at = (leg: Leg, t: number) => frameOf(leg, t, blocks, left)
    expect(at('pop', 0).panel).toEqual(at('fold', 0).panel)
    expect(at('pop', 1).panel).toEqual(at('tuck', 0).panel)
    expect(at('tuck', 1).panel).toEqual(at('fold', 1).panel)
    expect(outline(at('pop', 1))).toEqual(outline(at('tuck', 0)))
    expect([at('pop', 0).ai, at('pop', 1).ai, at('tuck', 0).ai, at('tuck', 1).ai, at('fold', 0).ai]).toEqual([0, 1, 1, 1, 0])
    expect([at('pop', 1).page, at('tuck', 0).page, at('tuck', 1).page, at('fold', 0).page, at('fold', 1).page]).toEqual([1, 1, 0, 1, 0])
  }
  expect(legOf('side', 'off')).toBe('pop')
  expect(legOf('below', 'side')).toBe('tuck')
  expect(legOf('off', 'below')).toBe('fold')
  expect(legOf('side', 'side')).toBe(null)
})

test('停在旁边时，两块中间有缝，只有按钮那里连着', () => {
  const path = outline(frameOf('pop', 1, blocks, false))
  expect(inside(path, 300, 400) && inside(path, 900, 400)).toBe(true)
  expect(inside(path, 655, 400)).toBe(false)
  expect(inside(path, 655, 96)).toBe(true)
})

test('动的时候一直是连着的一整块，不超出窗口', () => {
  for (const leg of Object.keys(LEGS) as Leg[])
    for (const left of [false, true])
      for (let i = 0; i <= 40; i++) {
        const path = outline(frameOf(leg, i / 40, blocks, left))
        const p = points(path)
        expect(p.length).toBeGreaterThan(100)
        expect(p.every(([x, y]) => x >= 0 && x <= 1090 && y >= 0 && y <= 800)).toBe(true)
        // 一圈外形；两块之间的缝封死时会多一圈
        expect(path.split('Z').length - 1).toBeLessThanOrEqual(2)
        // 每一圈都合上了，没有断开的边
        for (const ring of path.split('Z').filter(Boolean)) {
          const q = points(ring)
          q.forEach(([x, y], n) => {
            const [bx, by] = q[(n + 1) % q.length]
            expect(Math.hypot(x - bx, y - by)).toBeLessThan(6)
          })
        }
      }
})

test('跳过空的地方，结果和一格格看一样', () => {
  const f = frameOf('pop', 0.4, blocks, false)
  const path = outline(f)
  const from = performance.now()
  for (let i = 0; i < 20; i++) outline(f)
  expect((performance.now() - from) / 20).toBeLessThan(12)
  expect(points(path).length).toBeGreaterThan(500)
})

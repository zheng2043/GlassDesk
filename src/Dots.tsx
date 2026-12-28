import { useEffect, useRef } from 'react'

/**
 * 第几个、前后还有几个。上面的圆点是前面的，下面的是后面的，两边最多各两个。
 *
 * 全部走在和边框圆头同心的圆上：0 度是现在这一个，拉长成一段弯的白条；其他缩成圆点，一个压一个往里叠。
 */
const LONG = 27
/** 每一层的角度、粗细、明暗 */
const DEEP: [number, number, number][] = [[0, 6, 1], [47, 5.7, 0.66], [66, 4.9, 0.4], [82, 4, 0.2], [180, 3.2, 0.16]]
const TURN = 560
const ROUNDTRIP = 980
const calm = matchMedia('(prefers-reduced-motion: reduce)')

interface Ball {
  /** 从多少度转到多少度 */
  from: number
  to: number
  /** 白条有多长，开始和结束 */
  long0: number
  long1: number
  /** 看不看得见，开始和结束 */
  a: number
  b: number
}

const turn = (deg: number) => Math.abs(((((deg + 180) % 360) + 360) % 360) - 180)
const look = (deg: number) => {
  const a = turn(deg)
  const i = Math.max(1, DEEP.findIndex(([x]) => x >= a))
  const [p, q] = [DEEP[i - 1], DEEP[i]]
  const k = (a - p[0]) / (q[0] - p[0])
  return { wide: p[1] + (q[1] - p[1]) * k, lit: p[2] + (q[2] - p[2]) * k }
}
/** 前面的（d 小于 0）在上面 */
const slot = (d: number) => -Math.sign(d) * DEEP[Math.min(3, Math.abs(d))][0]
const ease = (k: number) => k * k * (3 - 2 * k)
const part = (k: number, a: number, b: number) => Math.min(1, Math.max(0, (k - a) / (b - a)))

export function Dots({ at, n, height, still }: { at: number; n: number; height: number; still: boolean }) {
  const box = useRef<SVGSVGElement>(null)
  const real = ((at % n) + n) % n
  const old = useRef(real)
  useEffect(() => {
    const was = old.current
    old.current = real
    const wrap = n > 1 && (was === n - 1 && real === 0 ? 1 : was === 0 && real === n - 1 && n > 2 ? -1 : 0)
    const balls: Ball[] = []
    if (wrap) {
      // 整串绕着圆走：最远的那个绕到前面变成白条，原来的白条变成最后一个圆点
      const k = Math.min(2, n - 1)
      for (let i = 0; i <= k; i++) balls.push({ from: slot(-i * wrap), to: wrap * 360 + slot((k - i) * wrap), long0: i ? 0 : LONG, long1: i === k ? LONG : 0, a: 1, b: 1 })
    } else
      for (let j = 0; j < n; j++) {
        const [p, q] = [j - was, j - real]
        if (Math.abs(p) > 2 && Math.abs(q) > 2) continue
        balls.push({ from: slot(p), to: slot(q), long0: p ? 0 : LONG, long1: q ? 0 : LONG, a: Math.abs(p) > 2 ? 0 : 1, b: Math.abs(q) > 2 ? 0 : 1 })
      }
    const el = box.current!
    const R = height / 2 - 6.7
    const paint = (k: number) => {
      const e = ease(k)
      const drawn = balls
        .map((b) => {
          const deg = b.from + (b.to - b.from) * e
          // 先缩成圆点，另一个再拉长，中间不会有两条白条
          const long = b.long0 * (1 - ease(part(k, 0, 0.5))) + b.long1 * ease(part(k, 0.45, 1))
          return { deg, long, show: b.a + (b.b - b.a) * e, ...look(deg) }
        })
        .sort((x, y) => turn(y.deg) - turn(x.deg))
      el.querySelectorAll<SVGGElement>('g').forEach((g, i) => {
        const b = drawn[i]
        g.style.opacity = b ? b.show.toFixed(3) : '0'
        if (!b) return
        const arc = (r: number, more: number) => {
          const [s, t] = [b.deg - b.long - more, b.deg + b.long + more].map((d) => (d * Math.PI) / 180)
          return `M${(r * Math.cos(s)).toFixed(2)} ${(-r * Math.sin(s)).toFixed(2)}A${r} ${r} 0 0 0 ${(r * Math.cos(t)).toFixed(2)} ${(-r * Math.sin(t)).toFixed(2)}`
        }
        const tone = (l: number) => `rgb(${[22, 24, 31].map((c) => Math.round(c + (255 - c) * l)).join(' ')})`
        const [shade, body, shine] = g.querySelectorAll('path')
        shade.setAttribute('d', arc(R, 0.05))
        shade.setAttribute('stroke-width', (b.wide + 1.6).toFixed(2))
        body.setAttribute('d', arc(R, 0.05))
        body.setAttribute('stroke-width', b.wide.toFixed(2))
        body.setAttribute('stroke', tone(b.lit * 0.9))
        shine.setAttribute('d', arc(R + b.wide * 0.12, 0.05))
        shine.setAttribute('stroke-width', (b.wide * 0.5).toFixed(2))
        shine.setAttribute('stroke', tone(b.lit))
      })
    }
    if (was === real || still || calm.matches) return paint(1)
    const t0 = performance.now()
    const time = wrap ? ROUNDTRIP : TURN
    let id = 0
    const step = (now: number) => {
      const k = Math.min(1, Math.max(0, (now - t0) / time))
      paint(k)
      if (k < 1) id = requestAnimationFrame(step)
    }
    step(t0)
    return () => cancelAnimationFrame(id)
  }, [real, n, height])
  const h = height / 2
  return (
    <svg className="dots" ref={box} viewBox={`${-h} ${-h} ${2 * h} ${2 * h}`} width={2 * h} height={2 * h} aria-hidden>
      {[0, 1, 2, 3, 4, 5].map((i) => (
        <g key={i} fill="none" strokeLinecap="round">
          <path stroke="rgb(0 0 0 / 0.42)" />
          <path />
          <path />
        </g>
      ))}
    </svg>
  )
}

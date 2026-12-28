import { useEffect, useRef, type PointerEvent } from 'react'
import { Ball, lookOf } from './Ball'
import { backend, useAppState, useNow } from './backend'

const OUT = 500
const BACK = 260
const still = matchMedia('(prefers-reduced-motion: reduce)')
const ease = (t: number) => t * t * (3 - 2 * t)
/** 飘过头一点再回来，像浮在水里 */
const float = (t: number) => (t >= 1 ? 1 : 1 - Math.exp(-4.6 * t) * Math.cos(7.2 * t))

/** 停在屏幕边上的气泡。平时藏着三分之一，鼠标滑过来才飘出来；停着时不画也不算。 */
export function Pill() {
  const now = useNow()
  const state = useAppState(now)
  const left = state?.settings.edge === 'left'
  const look = lookOf(state, now)
  const box = useRef<HTMLButtonElement>(null)
  /** 现在飘出来多少，正往哪边去 */
  const at = useRef({ f: 0, to: 0, frame: 0 })

  const put = (f: number) => {
    at.current.f = f
    box.current?.style.setProperty('--f', f.toFixed(4))
  }
  const go = (to: 0 | 1, jump = false) => {
    const s = at.current
    if (s.to === to && !jump) return
    s.to = to
    cancelAnimationFrame(s.frame)
    const rest = () => {
      put(to)
      // 靠回去以后，挂件的窗口只留露在外面的那一截
      if (!to) backend.float(false)
    }
    if (to) backend.float(true)
    if (jump || still.matches) return rest()
    const from = s.f
    const start = performance.now()
    const step = (time: number) => {
      const t = Math.min(1, Math.max(0, (time - start) / (to ? OUT : BACK)))
      if (s.to !== to) return
      if (t === 1) return rest()
      put(from + (to - from) * (to ? float(t) : ease(t)))
      s.frame = requestAnimationFrame(step)
    }
    s.frame = requestAnimationFrame(step)
  }
  const live = useRef(go)
  live.current = go

  useEffect(() => {
    const stops = [
      // 拖着文件碰到挂件就展开，这样可以直接放进面板
      backend.onFileDrag((e) => e.type === 'over' && backend.openPanel(false)),
      // 面板缩成了飘在外面的气泡，从那里接着靠回去
      backend.onPillOut(() => live.current(1, true)),
      backend.onPillDock(() => live.current(0)),
    ]
    return () => stops.forEach((stop) => stop())
  }, [])

  const press = (e: PointerEvent) => {
    if (e.button !== 0) return
    // 点到感叹号或考试上，直接打开对应的那一页
    backend.press((e.target as Element).closest<SVGElement>('[data-section]')?.dataset.section ?? null)
  }
  return (
    <button
      ref={box}
      className="pill"
      title="点击展开，按住可以拖动"
      aria-label={`展开 GlassDesk，${look.says}`}
      onPointerEnter={() => go(1)}
      onPointerLeave={() => go(0)}
      onPointerDown={press}
      // 没有经过鼠标的点击，例如读屏软件触发的
      onClick={(e) => e.detail === 0 && backend.openPanel(true)}
    >
      <Ball look={look} left={left} />
    </button>
  )
}

import { useLayoutEffect, useRef, type ReactNode } from 'react'
import { OPEN, SHUT, opening, shutting, type Move } from './railmove'

const still = matchMedia('(prefers-reduced-motion: reduce)')
/** 考试条单独一行时，和加上导航以后，一共多高 */
const LOW = 38
const TALL = 118

/** 考试提醒和导航。`mini` 时导航缩成一个小按钮，放在考试提醒左边，给下面腾出地方。 */
export function Rail({ mini, strip, nav, button }: { mini: boolean; strip: ReactNode; nav: ReactNode; button: ReactNode }) {
  const box = useRef<HTMLDivElement>(null)
  const first = useRef(true)
  useLayoutEffect(() => {
    const el = box.current!
    const [move, end] = mini ? [shutting, SHUT] : [opening, OPEN]
    let tall = mini ? TALL : LOW
    let frame = 0
    const put = (m: Move) => {
      // 下面的内容只往一个方向让，不会来回跳
      const low = Math.min(TALL, Math.max(LOW, m.y + m.h))
      tall = mini ? Math.min(tall, low) : Math.max(tall, low)
      const px = { strip: m.strip, x: m.x, y: m.y, w: m.w, h: m.h, r: Math.min(m.h / 2, m.w / 2, 26), tall }
      for (const [k, v] of Object.entries(px)) el.style.setProperty(`--m-${k}`, `${v.toFixed(2)}px`)
      for (const [k, v] of Object.entries({ icons: m.icons, mini: m.mini, fit: Math.min(1, m.w / 54, m.h / 34) })) el.style.setProperty(`--m-${k}`, v.toFixed(3))
    }
    const rest = () => put(move(end, el.clientWidth))
    if (first.current || still.matches) {
      first.current = false
      rest()
    } else {
      const from = performance.now()
      const step = (now: number) => {
        const t = Math.min(end, Math.max(0, now - from))
        put(move(t, el.clientWidth))
        frame = t < end ? requestAnimationFrame(step) : 0
      }
      step(from)
    }
    // 停着的时候，面板变宽变窄，导航也跟着
    const see = new ResizeObserver(() => frame || rest())
    see.observe(el)
    return () => {
      cancelAnimationFrame(frame)
      see.disconnect()
    }
  }, [mini])
  return (
    <div className="rail" ref={box} data-mini={mini || undefined}>
      {strip}
      <div className="rail-nav">
        <div className="contents" inert={mini}>{nav}</div>
        <div className="contents" inert={!mini}>{button}</div>
      </div>
    </div>
  )
}

import { useCallback, useEffect, useLayoutEffect, useRef, useState, type RefObject } from 'react'
import { backend, type Block, type Blocks } from './backend'
import { frameOf, legOf, LEGS, outline, type Frame, type Leg, type Shape } from './goo'

interface Parts {
  stage: RefObject<HTMLDivElement | null>
  panel: RefObject<HTMLElement | null>
  /** 导航下面放内容的地方，AI 收回来时放在这里 */
  slot: RefObject<HTMLDivElement | null>
  ai: RefObject<HTMLDivElement | null>
}
interface Now {
  at: Shape
  /** 正在走的那一段，`t` 走到哪了，往哪头走 */
  run: { leg: Leg; t: number; forward: boolean; last: number } | null
  /** 走完这段还要去的地方 */
  after: Shape | null
}

const still = matchMedia('(prefers-reduced-motion: reduce)')
const EDGE = 16

/**
 * AI 在旁边、在导航下面，还是没开，以及中间的动画。
 *
 * 动画每一帧直接改样式，不经过 React；停下来以后不再有任何重复的工作。
 */
export function useShape(blocks: Blocks | null, left: boolean, open: boolean, parts: Parts, page: string) {
  const [at, setAt] = useState<Shape>('off')
  const [moving, setMoving] = useState(false)
  const now = useRef<Now>({ at: 'off', run: null, after: null })
  const world = useRef({ blocks, left })
  world.current = { blocks, left }

  const paint = useCallback(() => {
    const { blocks, left } = world.current
    const { run, at } = now.current
    if (!blocks || !parts.stage.current || !parts.panel.current) return
    const f = run ? frameOf(run.leg, run.t, blocks, left) : at === 'side' ? frameOf('pop', 1, blocks, left) : frameOf('fold', at === 'below' ? 1 : 0, blocks, left)
    draw(f, blocks, left, !!run || at === 'side', parts)
  }, [parts])

  /** 去另一个样子。`jump` 是不用动画，直接就是 */
  const go = useCallback(
    (to: Shape, jump = false) => {
      const s = now.current
      const { blocks } = world.current
      if (to === 'side' && blocks && !blocks.beside) to = 'below'
      if (!s.run && s.at === to) return
      const rest = () => {
        s.run = null
        paint()
        void backend.shape(s.at, false)
        const next = s.after
        s.after = null
        if (next && next !== s.at) return start(next)
        setMoving(false)
      }
      const step = (time: number) => {
        const r = s.run
        if (!r) return
        // 上一帧太久也不跳过一大段
        const dt = Math.min(time - r.last, 34)
        r.last = time
        const { ms, back } = LEGS[r.leg]
        r.t = Math.min(1, Math.max(0, r.t + (r.forward ? dt / ms : -dt / back)))
        if (r.t === (r.forward ? 1 : 0)) return rest()
        paint()
        requestAnimationFrame(step)
      }
      const start = (to: Shape) => {
        const leg = legOf(s.at, to)!
        const forward = LEGS[leg].to === to
        s.at = to
        s.run = { leg, t: forward ? 0 : 1, forward, last: 0 }
        setAt(to)
        setMoving(true)
        // 等窗口让出地方再动，免得开头被切掉
        void backend.shape(to, true).then(() => {
          if (!s.run) return
          s.run.last = performance.now()
          requestAnimationFrame(step)
        })
      }
      if (jump || still.matches) {
        s.after = null
        s.at = to
        setAt(to)
        return rest()
      }
      if (!s.run) return start(to)
      // 气泡已经在缩小、破裂了，没法倒着放：直接算关好了，从头再来
      if (s.run.leg === 'burst') {
        if (to === 'off') return void (s.after = null)
        s.run = null
        s.after = null
        return start(to)
      }
      // 还在动时又点了：在这段路上就掉头，不在就走完再去
      const { from, to: end } = LEGS[s.run.leg]
      s.after = null
      if (to === from || to === end) {
        if (s.at !== to) void backend.shape(to, true)
        s.at = to
        s.run.forward = to === end
      } else s.after = to
      setAt(to)
    },
    [paint],
  )

  // 收起时不用再看着它动完
  useEffect(() => {
    if (!open && now.current.run) go(now.current.after ?? now.current.at, true)
  }, [open, go])
  // 换到放不下的屏幕上，AI 就回到导航下面
  useEffect(() => {
    if (blocks && !blocks.beside && now.current.at === 'side') go('below', true)
  }, [blocks, go])
  useLayoutEffect(paint, [paint, blocks, left, at, moving, page])
  // 上面的提醒多一条少一条时，AI 跟着挪
  useEffect(() => {
    const slot = parts.slot.current
    if (at !== 'below' || moving || !slot) return
    const watch = new ResizeObserver(paint)
    watch.observe(slot)
    return () => watch.disconnect()
  }, [at, moving, paint, parts])

  return { at, moving, go, paint }
}

function put(el: HTMLElement, b: Block) {
  el.style.left = `${b.x}px`
  el.style.top = `${b.y}px`
  el.style.width = `${b.w}px`
  el.style.height = `${b.h}px`
}

function draw(f: Frame, blocks: Blocks, left: boolean, goo: boolean, { stage, panel, slot, ai }: Parts) {
  const all = stage.current!.style
  const main = panel.current!
  const p = f.panel
  put(main, p)
  const vars = { '--x': `${p.x}px`, '--y': `${p.y}px`, '--cx': `${p.x + p.w / 2}px`, '--cy': `${p.y + p.h / 2}px` }
  for (const [k, v] of Object.entries(vars)) main.style.setProperty(k, v)
  all.setProperty('--ww', `${blocks.window.w}px`)
  all.setProperty('--wh', `${blocks.window.h}px`)
  // 两块玻璃的明暗各看各的背景，在中间的缝里过渡
  all.setProperty('--from', left ? '270deg' : '90deg')
  all.setProperty('--seam', `${left ? blocks.window.w - p.x - p.w : p.x}px`)
  all.setProperty('--grown', f.grown.toFixed(3))
  stage.current!.toggleAttribute('data-goo', goo)
  main.style.translate = f.sway ? `${f.sway.toFixed(2)}px` : ''
  const bits = stage.current!.querySelector('.goo-bits')
  if (bits && (f.bits || bits.firstChild)) bits.innerHTML = f.bits ?? ''
  if (goo) {
    const d = outline(f)
    all.setProperty('--outline', `path("${d}")`)
    stage.current!.querySelectorAll('.goo path:not(.goo-bits *)').forEach((e) => e.setAttribute('d', d))
  }
  const page = slot.current?.querySelector<HTMLElement>('.page')
  if (page) {
    page.style.opacity = f.page < 1 ? f.page.toFixed(3) : ''
    // 正在淡掉的页面点不到，一直看得清的照常能用
    page.style.pointerEvents = f.page < 1 ? 'none' : ''
  }
  if (!ai.current) return
  ai.current.style.opacity = f.ai < 1 ? f.ai.toFixed(3) : ''
  ai.current.style.visibility = f.ai ? '' : 'hidden'
  const b = blocks.beside
  if (f.at === 'side' && b) put(ai.current, { x: b.x + EDGE, y: b.y + EDGE + 2, w: b.w - 2 * EDGE, h: b.h - 2 * EDGE - 2 })
  else if (slot.current) {
    const s = slot.current
    put(ai.current, { x: p.x + s.offsetLeft + EDGE, y: p.y + s.offsetTop, w: s.offsetWidth - 2 * EDGE, h: s.offsetHeight - EDGE })
  }
}

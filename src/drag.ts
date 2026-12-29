import { useEffect, useRef, useState, type PointerEvent, type RefObject } from 'react'
import { flushSync } from 'react-dom'
import { backend, type Blocks } from './backend'
import { clampMove, glide } from './clamp'
import type { Shape } from './goo'

/** 按下后移动超过这么多才算拖动 */
const START = 5
const still = matchMedia('(prefers-reduced-motion: reduce)')

interface Move {
  x: number
  y: number
  dx: number
  dy: number
  on: boolean
  /** 窗口让出了地方，可以动了 */
  free: Promise<void> | null
  ready: boolean
}

/**
 * 按住面板顶部拖动。按着图钉就停在松手的地方；没按就保持高度，滑到最近的一侧，挂件也换过去。
 *
 * 窗口铺满屏幕但只露出面板那一块，拖动时整个留出来，面板只在网页里移动，所以画面不会抖，玻璃后面也一直是对的。
 */
export function useDrag(stage: RefObject<HTMLDivElement | null>, blocks: Blocks | null, at: Shape, pinned: boolean, able: boolean, setBlocks: (b: Blocks) => void) {
  /** 从开始拖到滑过去停稳，AI 的网页都先藏着 */
  const [dragging, setDragging] = useState(false)
  const now = useRef<Move | null>(null)
  const frame = useRef(0)
  const live = useRef({ blocks, at, pinned, able })
  live.current = { blocks, at, pinned, able }

  const shift = (dx: number, dy: number) => {
    const s = stage.current?.style
    if (!s) return
    for (const [k, v] of [['--dx', dx], ['--dy', dy]] as const) if (dx || dy) s.setProperty(k, `${v.toFixed(2)}px`)
    else s.removeProperty(k)
  }
  const stop = () => {
    cancelAnimationFrame(frame.current)
    frame.current = 0
    now.current = null
    shift(0, 0)
    setDragging(false)
  }
  /** 从现在的位置滑到后台算好的新位置 */
  const land = (next: Blocks, dx: number, dy: number) => {
    const { blocks, at } = live.current
    const main = (b: Blocks) => (at === 'below' ? b.wide : b.narrow)
    const [from, to] = [main(blocks!), main(next)]
    const [x, y] = [from.x + dx - to.x, from.y + dy - to.y]
    // 新位置和剩下的路一起换，中间不会跳
    flushSync(() => setBlocks(next))
    shift(x, y)
    const far = Math.hypot(x, y)
    const rest = () => {
      stop()
      backend.settlePanel()
    }
    if (far < 1.5 || still.matches) return rest()
    const start = performance.now()
    const step = (time: number) => {
      const left = glide(Math.max(0, time - start), far)
      if (left === 0) return rest()
      shift(x * left, y * left)
      frame.current = requestAnimationFrame(step)
    }
    frame.current = requestAnimationFrame(step)
  }
  const drop = async () => {
    const d = now.current
    now.current = null
    if (!d?.on) return
    // 按下就甩出去时，先等窗口让出地方，两边的顺序不能反
    await d.free
    const { blocks, at, pinned, able } = live.current
    if (!blocks || !able) return
    const [n, w] = [blocks.narrow, blocks.wide]
    // AI 在导航下面时面板更宽：停在原地时，靠边的那一侧和平时对齐，没动过的方向照旧；要靠边时，看它的中间离哪边近
    const wide = at === 'below'
    const x = !wide ? n.x : !pinned ? w.x + (w.w - n.w) / 2 : d.dx ? (blocks.left ? w.x : w.x + w.w - n.w) : n.x
    const y = wide && d.dy ? w.y + (w.h - n.h) / 2 : n.y
    const next = await backend.dropPanel(x + d.dx, y + d.dy).catch(() => null)
    if (!live.current.able) return
    if (next) return land(next, d.dx, d.dy)
    stop()
    backend.settlePanel()
  }
  /** 松开图钉：停在半路的面板靠到最近的一侧 */
  const dock = async () => {
    if (now.current || frame.current || !live.current.able || !live.current.blocks?.free) return
    now.current = { x: 0, y: 0, dx: 0, dy: 0, on: true, free: backend.dragPanel(), ready: true }
    setDragging(true)
    await drop()
  }
  const end = useRef(drop)
  end.current = drop

  // 拖到一半面板收起了
  useEffect(() => {
    if (!able) stop()
  }, [able])

  return {
    dragging,
    dock,
    handle: {
      onPointerDown(e: PointerEvent<HTMLElement>) {
        if (e.button !== 0 || frame.current || !live.current.able || !live.current.blocks || (e.target as Element).closest('button, input, select, a')) return
        e.currentTarget.setPointerCapture(e.pointerId)
        now.current = { x: e.clientX, y: e.clientY, dx: 0, dy: 0, on: false, free: null, ready: false }
      },
      onPointerMove(e: PointerEvent<HTMLElement>) {
        const d = now.current
        const { blocks, at } = live.current
        if (!d || !blocks) return
        const [dx, dy] = [e.clientX - d.x, e.clientY - d.y]
        if (!d.on) {
          if (Math.hypot(dx, dy) <= START) return
          d.on = true
          setDragging(true)
          // 等窗口让出地方再动，免得边上被切掉
          d.free = backend.dragPanel().then(() => {
            d.ready = true
            if (now.current === d) shift(d.dx, d.dy)
          })
        }
        ;[d.dx, d.dy] = clampMove(at === 'below' ? blocks.wide : blocks.narrow, blocks.window, dx, dy)
        if (d.ready) shift(d.dx, d.dy)
      },
      onPointerUp: () => void end.current(),
      onPointerCancel: () => void end.current(),
    },
  }
}

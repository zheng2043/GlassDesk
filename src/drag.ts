import { useEffect, useRef, useState, type PointerEvent, type RefObject } from 'react'
import { flushSync } from 'react-dom'
import { backend, type Blocks } from './backend'
import { clampMove } from './clamp'
import type { Shape } from './goo'

/** 按下后移动超过这么多才算拖动 */
const START = 5
/**
 * 按住面板顶部拖动，松手就停在那里，下次展开还在。
 *
 * 窗口铺满屏幕但只露出面板那一块，拖动时整个留出来，面板只在网页里移动，所以画面不会抖，玻璃后面也一直是对的。
 */
export function useDrag(stage: RefObject<HTMLDivElement | null>, blocks: Blocks | null, at: Shape, able: boolean, setBlocks: (b: Blocks) => void) {
  const [dragging, setDragging] = useState(false)
  const now = useRef<{ x: number; y: number; dx: number; dy: number; on: boolean; free: boolean } | null>(null)
  const live = useRef({ blocks, at, able })
  live.current = { blocks, at, able }

  const shift = (dx: number, dy: number) => {
    const s = stage.current?.style
    if (!s) return
    for (const [k, v] of [['--dx', dx], ['--dy', dy]] as const) if (dx || dy) s.setProperty(k, `${v}px`)
    else s.removeProperty(k)
  }
  const drop = async () => {
    const d = now.current
    now.current = null
    if (!d?.on) return
    const { blocks } = live.current
    let next: Blocks | null = null
    if (blocks) {
      const [n, w] = [blocks.narrow, blocks.wide]
      // AI 在导航下面时面板更宽，靠边的那一侧和平时对齐；没动过的方向照旧
      const wide = live.current.at === 'below'
      const x = wide && d.dx ? (blocks.left ? w.x : w.x + w.w - n.w) : n.x
      const y = wide && d.dy ? w.y + (w.h - n.h) / 2 : n.y
      next = await backend.dropPanel(x + d.dx, y + d.dy).catch(() => null)
    }
    // 新位置和拖动的偏移一起换，中间不会跳
    flushSync(() => {
      if (next) setBlocks(next)
      setDragging(false)
    })
    shift(0, 0)
  }
  const end = useRef(drop)
  end.current = drop

  // 拖到一半面板收起了
  useEffect(() => {
    if (able || !now.current) return
    now.current = null
    setDragging(false)
    shift(0, 0)
  }, [able])

  return {
    dragging,
    handle: {
      onPointerDown(e: PointerEvent<HTMLElement>) {
        if (e.button !== 0 || !live.current.able || !live.current.blocks || (e.target as Element).closest('button, input, select, a')) return
        e.currentTarget.setPointerCapture(e.pointerId)
        now.current = { x: e.clientX, y: e.clientY, dx: 0, dy: 0, on: false, free: false }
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
          void backend.dragPanel().then(() => {
            d.free = true
            if (now.current === d) shift(d.dx, d.dy)
          })
        }
        ;[d.dx, d.dy] = clampMove(at === 'below' ? blocks.wide : blocks.narrow, blocks.window, dx, dy)
        if (d.free) shift(d.dx, d.dy)
      },
      onPointerUp: () => void end.current(),
      onPointerCancel: () => void end.current(),
    },
  }
}

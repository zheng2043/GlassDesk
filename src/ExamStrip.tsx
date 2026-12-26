import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent, type WheelEvent } from 'react'
import type { Exam } from './backend'
import { countdown, KINDS, loopOf } from './exams'
import { Plus } from './icons'

const ROW = 38

const EVERY = 5000
const SLIDE = 420

/**
 * 导航上方的考试提醒，每 5 秒往上翻一条，翻完从头再来。鼠标放上去就停，也能用滚轮、拖动或方向键切换。
 *
 * 首尾各多放一份副本，最后一条之后接着往上滑到第一条的副本，再悄悄换回真正的第一条，看起来没有接缝。
 */
export function ExamStrip({ exams, now, open, onOpen }: { exams: Exam[]; now: Date; open: boolean; onOpen: () => void }) {
  const list = loopOf(exams, now)
  const n = list.length
  const rows = n > 1 ? [list[n - 1], ...list, list[0]] : list
  // `at` 从 0 到 n-1；-1 和 n 是两头的副本
  const [{ at, jump }, setPos] = useState({ at: 0, jump: false })
  const [drag, setDrag] = useState<number | null>(null)
  const [busy, setBusy] = useState(false)
  const start = useRef({ y: 0, moved: false })
  const wheeled = useRef(0)
  const real = n ? ((at % n) + n) % n : 0
  const go = (step: number) => n > 1 && at === real && setPos({ at: at + step, jump: false })

  useEffect(() => {
    if (at === real) return
    const t = setTimeout(() => setPos({ at: real, jump: true }), SLIDE)
    return () => clearTimeout(t)
  }, [at, real])
  useEffect(() => {
    if (busy || !open || n < 2 || at !== real) return
    const t = setTimeout(() => setPos({ at: at + 1, jump: false }), EVERY)
    return () => clearTimeout(t)
  }, [at, real, busy, open, n])

  if (!list.length) {
    return (
      <button className="strip strip-empty" onClick={onOpen}>
        <Plus width={16} height={16} />
        添加考试提醒
      </button>
    )
  }

  const onWheel = (e: WheelEvent) => {
    // 触控板一次会发很多下，隔一小会儿才认下一次
    if (Math.abs(e.deltaY) < 4 || e.timeStamp - wheeled.current < 220) return
    wheeled.current = e.timeStamp
    go(Math.sign(e.deltaY))
  }
  const onPointerDown = (e: PointerEvent) => {
    e.currentTarget.setPointerCapture(e.pointerId)
    start.current = { y: e.clientY, moved: false }
    setDrag(0)
  }
  const onPointerMove = (e: PointerEvent) => {
    if (drag === null) return
    const dy = e.clientY - start.current.y
    start.current.moved ||= Math.abs(dy) > 5
    setDrag(Math.max(-ROW, Math.min(ROW, dy)))
  }
  const onPointerUp = () => {
    if (drag !== null && Math.abs(drag) > ROW / 3) go(-Math.sign(drag))
    setDrag(null)
  }
  const onKeyDown = (e: KeyboardEvent) => {
    const step = { ArrowDown: 1, ArrowUp: -1 }[e.key]
    if (!step) return
    e.preventDefault()
    go(step)
  }

  return (
    <button
      className="strip"
      data-exam={list[real].kind}
      title="点击查看和修改考试"
      onClick={() => !start.current.moved && onOpen()}
      onWheel={onWheel}
      onPointerDown={onPointerDown}
      onPointerMove={onPointerMove}
      onPointerUp={onPointerUp}
      onPointerCancel={() => setDrag(null)}
      onPointerEnter={() => setBusy(true)}
      onPointerLeave={() => setBusy(false)}
      onFocus={() => setBusy(true)}
      onBlur={() => setBusy(false)}
      onKeyDown={onKeyDown}
    >
      <span className="strip-list" data-still={jump || drag !== null || undefined} style={{ transform: `translateY(${-(n > 1 ? at + 1 : 0) * ROW + (drag ?? 0)}px)` }}>
        {rows.map((e, i) => (
          <span className="strip-row" key={i} aria-hidden={i !== (n > 1 ? at + 1 : 0)}>
            <b>{KINDS[e.kind]}</b>
            <span className="strip-course">{e.course}</span>
            <span className="strip-left">{countdown(e, now)}</span>
          </span>
        ))}
      </span>
      {n > 1 && (
        <span className="strip-dots" aria-hidden>
          {n > 6 ? `${real + 1}/${n}` : list.map((e, i) => <i key={e.id} data-on={i === real || undefined} />)}
        </span>
      )}
    </button>
  )
}

import { useCallback, useEffect, useRef, useState, type CSSProperties, type DragEvent, type MouseEvent, type ReactNode } from 'react'
import { backend, type Put } from './backend'
import { Undo } from './icons'
import { undone } from './undo'

interface Options<T> {
  /** 鼠标下的元素对应放到哪里，放不了时返回 null */
  target: (el: Element | null) => T | null
  drop: (paths: string[], target: T, copy: boolean) => Promise<Put | string>
  /** 放完或撤销后重新读取 */
  reload: () => Promise<unknown>
}

interface Message {
  text: string
  tone: 'plain' | 'done' | 'failed'
  undo: boolean
  /** 什么时候出现的，细线按它走 */
  at: number
}

export interface FileDrop<T> {
  hover: { target: T; copy: boolean } | null
  message: Message | null
  /** 正在撤销，箭头转着 */
  turning: boolean
  /** 放进去要一会儿，例如很大的文件夹 */
  busy: boolean
  run: (work: Promise<Put | string>) => Promise<void>
  undo: () => Promise<void>
}

const TURN = 560
/** 能撤销的时间。过了整条都消失，之后也不再出现 */
const STAY = 10_000
const still = matchMedia('(prefers-reduced-motion: reduce)')

/** 正从面板往外拖自己的东西。这期间面板不接，放回来等于没拖 */
let outgoing = false
export const draggingOut = () => outgoing
/** 拖完松手有时还会来一次点击，不当成点击 */
let dragged = false

/** 让一行或一个图标能拖出面板。`start` 松手后才完成，`after` 用来重新读取 */
export function dragSource(start: () => Promise<void>, say: (e: unknown) => void, after?: () => unknown) {
  return {
    draggable: true,
    onPointerDown: () => void (dragged = false),
    onClickCapture: (e: MouseEvent) => dragged && e.detail > 0 && e.stopPropagation(),
    onDragStart: (e: DragEvent<HTMLElement>) => {
      // 不用网页自己的拖动，改由 Windows 拖真正的文件
      e.preventDefault()
      if (outgoing) return
      outgoing = dragged = true
      const el = e.currentTarget
      el.dataset.out = ''
      void start()
        .catch(say)
        .finally(() => {
          delete el.dataset.out
          after?.()
          // 松手前后的拖动消息可能晚一点才到；资源管理器也可能过一下才搬完
          setTimeout(() => (outgoing = false), 400)
          if (after) setTimeout(after, 1000)
        })
    },
  }
}

/** 从外面拖文件进来：默认移动，按住 Ctrl 是复制。 */
export function useFileDrop<T>(options: Options<T>): FileDrop<T> {
  const now = useRef(options)
  now.current = options
  const [hover, setHover] = useState<{ target: T; copy: boolean } | null>(null)
  const [message, setMessage] = useState<Message | null>(null)
  const [turning, setTurning] = useState(false)
  const [busy, setBusy] = useState(false)
  const copy = useRef(false)

  const run = useCallback(async (work: Promise<Put | string>) => {
    // 很快就好的不闪这一下
    const slow = setTimeout(() => (setMessage(null), setBusy(true)), 350)
    const put = await work.catch(String)
    clearTimeout(slow)
    setBusy(false)
    const { said, undo } = typeof put === 'string' ? { said: put, undo: false } : put
    // 又放了一次就重新计时，撤销的是最后放的这次
    setMessage(said ? { text: said, tone: 'plain', undo, at: Date.now() } : null)
    await now.current.reload()
  }, [])

  const undoing = useRef(false)
  const undo = useCallback(async () => {
    if (undoing.current) return
    undoing.current = true
    setTurning(true)
    const work = backend.undoDrop().catch((e) => ({ back: 0, binned: 0, failed: [String(e)], again: true }))
    // 等箭头转完一圈再说结果
    const [result] = await Promise.all([work, new Promise((done) => setTimeout(done, still.matches ? 0 : TURN))])
    // 还能再试的，再给 10 秒
    setMessage({ ...undone(result), undo: result.again, at: Date.now() })
    setTurning(false)
    undoing.current = false
    await now.current.reload()
  }, [])

  useEffect(
    () =>
      backend.onFileDrag((e) => {
        if (e.type === 'leave' || outgoing) return setHover(null)
        const el = document.elementFromPoint(e.x, e.y)
        // 页面收起时，或者拖到旁边的 AI 上，都不是给这一页的
        const target = !el?.closest('main') || !document.querySelector('.page:not([hidden])') ? null : now.current.target(el)
        if (e.type === 'over') {
          void backend.copyKeyDown().then((down) => (copy.current = down))
          return setHover(target === null ? null : { target, copy: copy.current })
        }
        setHover(null)
        if (target !== null) void backend.copyKeyDown().then((down) => run(now.current.drop(e.paths, target, down)))
      }),
    [run],
  )

  useEffect(() => {
    if (!message || turning) return
    const t = setTimeout(() => setMessage(null), message.at + (message.tone === 'done' ? 3000 : STAY) - Date.now())
    return () => clearTimeout(t)
  }, [message, turning])

  return { hover, message, turning, busy, run, undo }
}

/** 面板底部的一条：拖着时说会放到哪里，放完说放了什么，旁边是撤销。 */
export function DropBar({ drop, to, verb }: { drop: FileDrop<unknown>; to?: ReactNode; verb?: string }) {
  const { hover, message, turning, busy, undo } = drop
  if (hover) {
    return (
      <p className="bar">
        <span>
          松手{verb ?? (
            <>
              {hover.copy ? '复制' : '移动'}到 {to}
              {!hover.copy && '，按住 Ctrl 为复制'}
            </>
          )}
        </span>
      </p>
    )
  }
  if (busy) return <p className="bar" role="status"><span><i className="spin" aria-hidden />正在放进去，文件多时要等一下</span></p>
  if (!message) return null
  return (
    <div className="bar" data-tone={message.tone} role="status">
      <span key={message.at}>
        {message.tone === 'done' && <i aria-hidden />}
        {message.text}
      </span>
      {message.undo && (
        <div className="undo" data-turning={turning || undefined}>
          <button className="chip" title="放回原来的地方，10 秒内有效" onClick={() => void undo()}>
            <Undo width={16} height={16} />
            撤销
          </button>
          <Line key={message.at} at={message.at} />
        </div>
      )}
    </div>
  )
}

/** 剩下的时间：10 秒里从满到空，走完撤销也就没了 */
function Line({ at }: { at: number }) {
  // 中途又拖着别的文件经过时，这一条会重新出现，要接着走，不是从头走
  const [gone] = useState(() => at - Date.now())
  return <i className="undo-line" aria-hidden style={{ '--gone': `${gone}ms`, '--stay': `${STAY}ms` } as CSSProperties} />
}

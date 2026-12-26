import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import { backend } from './backend'

interface Options<T> {
  /** 鼠标下的元素对应放到哪里，放不了时返回 null */
  target: (el: Element | null) => T | null
  drop: (paths: string[], target: T, copy: boolean) => Promise<string>
  /** 放完或撤销后重新读取 */
  reload: () => Promise<unknown>
}

/** 从外面拖文件进来：默认移动，按住 Ctrl 是复制；结果留 10 秒，方便撤销。 */
export function useFileDrop<T>(options: Options<T>) {
  const now = useRef(options)
  now.current = options
  const [hover, setHover] = useState<{ target: T; copy: boolean } | null>(null)
  const [message, setMessage] = useState('')
  const copy = useRef(false)

  const run = useCallback(async (work: Promise<string>) => {
    setMessage(await work.catch(String))
    await now.current.reload()
  }, [])

  useEffect(
    () =>
      backend.onFileDrag((e) => {
        if (e.type === 'leave') return setHover(null)
        const target = now.current.target(document.elementFromPoint(e.x, e.y))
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
    if (!message) return
    const t = setTimeout(() => setMessage(''), 10_000)
    return () => clearTimeout(t)
  }, [message])

  return { hover, message, run }
}

export function DropToast(props: { hover: { copy: boolean } | null; to: ReactNode; message: string; canUndo: boolean; onUndo: () => void; verb?: string }) {
  const { hover, to, message, canUndo, onUndo } = props
  const undo = (label: string) => (
    <button className="link shrink-0" onClick={onUndo}>
      {label}
    </button>
  )
  if (hover && props.verb) return <p className="toast">松手{props.verb}</p>
  if (hover)
    return (
      <p className="toast">
        松手{hover.copy ? '复制' : '移动'}到 {to}
        {!hover.copy && '，按住 Ctrl 为复制'}
      </p>
    )
  if (message)
    return (
      <p className="toast" role="status">
        <span className="min-w-0 flex-1">{message}</span>
        {canUndo && undo('撤销')}
      </p>
    )
  return canUndo ? <div className="text-center">{undo('撤销上次拖入')}</div> : null
}

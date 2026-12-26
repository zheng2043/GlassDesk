import { useEffect, useState, type CSSProperties } from 'react'
import { backend, useAppState, type Bubble as Data } from './backend'
import { bubbleText } from './exams'
import { glassStyle } from './glass'

const STAY = 8000
const LEAVE = 220
/** 气泡的外形，尾巴朝右。窗口 316×128，四周留白 */
const SHAPE = 'M36 14H272A22 22 0 0 1 294 36V54L304 64L294 74V92A22 22 0 0 1 272 114H36A22 22 0 0 1 14 92V36A22 22 0 0 1 36 14Z'
const MIRROR = 'M280 14H44A22 22 0 0 0 22 36V54L12 64L22 74V92A22 22 0 0 0 44 114H280A22 22 0 0 0 302 92V36A22 22 0 0 0 280 14Z'

/** 切回桌面时从挂件旁边冒出来的提醒，过几秒自己消失，不抢键盘焦点。 */
export function Bubble() {
  const [shown] = useState(() => new Date())
  const state = useAppState(shown)
  const [data, setData] = useState<Data | null>(null)
  const [hover, setHover] = useState(false)
  const [leaving, setLeaving] = useState(false)

  useEffect(() => void backend.bubble().then(setData), [])
  useEffect(() => {
    if (!data || hover || leaving) return
    const t = setTimeout(() => setLeaving(true), STAY)
    return () => clearTimeout(t)
  }, [data, hover, leaving])
  useEffect(() => {
    if (!leaving) return
    const t = setTimeout(() => backend.bubbleDone(false), LEAVE)
    return () => clearTimeout(t)
  }, [leaving])

  if (!data || !state) return null
  const { exam, edge, backdrop } = data
  // 和导航一样，深浅主题下都是深色
  document.documentElement.dataset.theme = 'dark'
  const { title, text } = bubbleText(exam, new Date())
  const shape = edge === 'left' ? MIRROR : SHAPE
  const style = { ...glassStyle(backdrop, true, Number(state.settings.clarity ?? 0.8)), '--shape': `path("${shape}")` }

  return (
    <div className="bubble" data-edge={edge} data-exam={exam.kind} data-leaving={leaving || undefined} style={style as CSSProperties}>
      <div className="bubble-glass" data-solid={!backdrop || undefined} aria-hidden />
      <div className="bubble-beam" aria-hidden />
      <svg className="bubble-rim" viewBox="0 0 316 128" aria-hidden>
        <path d={shape} />
      </svg>
      <button className="bubble-body" title="查看考试" onPointerEnter={() => setHover(true)} onPointerLeave={() => setHover(false)} onClick={() => backend.bubbleDone(true)}>
        <b>{title}</b>
        <span>{text}</span>
      </button>
      <button className="round bubble-close" title="知道了" onClick={() => setLeaving(true)}>×</button>
    </div>
  )
}

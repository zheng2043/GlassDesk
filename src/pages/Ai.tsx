import { useCallback, useEffect, useRef, useState } from 'react'
import { AIS, chosen, inEdge, type AiId } from '../ai'
import { backend, type AppState } from '../backend'
import { Reload } from '../icons'

/** 和面板滑出的动画一样长，停稳了再把网页放上去 */
const SLIDE = 320

/** 面板里的 AI 对话。网页本身由后台放在 `.ai-frame` 那一块上面，这里只管留出位置和说明情况。 */
export function Ai({ state, open, onSettings }: { state: AppState; open: boolean; onSettings: () => void }) {
  const ai = chosen(state.settings)
  const inside = !!ai && !inEdge(state.settings, ai)
  useEffect(() => {
    if (!inside) return
    backend.wide(true)
    return () => backend.wide(false)
  }, [inside])
  const choose = (id: AiId) => void backend.set('ai', id)
  if (!ai)
    return (
      <div className="ai-note">
        <h3>想用哪个 AI？</h3>
        <p>用你自己的账号登录，登录一次就行。选好之前不会联网，以后在设置里可以换。</p>
        <div className="flex flex-wrap justify-center gap-2">
          {(Object.keys(AIS) as AiId[]).map((id) => (
            <button key={id} className="chip !px-5" onClick={() => choose(id)}>{AIS[id]}</button>
          ))}
        </div>
      </div>
    )
  return (
    <div className="ai">
      <div className="ai-bar">
        <div className="segmented" role="radiogroup" aria-label="用哪个 AI">
          {(Object.keys(AIS) as AiId[]).map((id) => (
            <button key={id} role="radio" aria-checked={id === ai} onClick={() => choose(id)}>{AIS[id]}</button>
          ))}
        </div>
      </div>
      {!inside ? <InEdge key={ai} ai={ai} onSettings={onSettings} /> : <Chat key={ai} ai={ai} open={open} edges={state.settings.ai_edge ?? ''} />}
    </div>
  )
}

function InEdge({ ai, onSettings }: { ai: AiId; onSettings: () => void }) {
  const [error, setError] = useState('')
  return (
    <div className="ai-note">
      <h3>{AIS[ai]} 用一个小窗口打开</h3>
      <p>
        你选了用 Google 登录，Google 不允许在别的程序里登录，所以放不进面板。以后点上面的 AI 按钮会直接打开它。
      </p>
      <button className="primary px-6" onClick={() => void backend.aiWindow().then(() => setError(''), (e) => setError(String(e)))}>打开 {AIS[ai]}</button>
      <button className="chip" onClick={onSettings}>改回放在面板里</button>
      {error && <p className="warn" role="alert">{error}</p>}
    </div>
  )
}

function Chat({ ai, open, edges }: { ai: AiId; open: boolean; edges: string }) {
  const frame = useRef<HTMLDivElement>(null)
  const settled = useRef(false)
  const [ready, setReady] = useState(false)
  const [failed, setFailed] = useState('')
  const [google, setGoogle] = useState(false)

  const show = useCallback(() => {
    const r = frame.current?.getBoundingClientRect()
    if (!r || !settled.current || r.height < 80) return
    const dark = document.documentElement.dataset.theme !== 'light'
    void backend.aiShow({ x: r.left, y: r.top, w: r.width, h: r.height, r: 16, dark }).catch((e) => setFailed(String(e)))
  }, [])

  useEffect(
    () =>
      backend.onAi((e) => {
        if (e.ai !== ai) return
        if (e.state === 'google') return setGoogle(true)
        setReady(e.state === 'ready')
        setFailed(e.state === 'failed' ? e.message : '')
      }),
    [ai],
  )
  // 面板还在滑的时候不放网页，它不会跟着滑
  useEffect(() => {
    if (!open) return
    const t = setTimeout(() => {
      settled.current = true
      show()
    }, SLIDE)
    const watch = new ResizeObserver(show)
    watch.observe(frame.current!)
    addEventListener('resize', show)
    return () => {
      clearTimeout(t)
      settled.current = false
      watch.disconnect()
      removeEventListener('resize', show)
      backend.aiHide()
    }
  }, [open, show])

  const reload = async () => {
    setReady(false)
    setFailed('')
    setGoogle(false)
    await backend.aiReload()
    show()
  }
  return (
    <>
      <button className="round small ai-reload" title="重新载入，登录还在" onClick={() => void reload()}>
        <Reload />
      </button>
      {google && (
        <div className="ai-google" role="alert">
          <p>
            Google 和 Apple 不允许在别的程序里登录。在下面的邮箱框里填同一个邮箱就能登录{ai === 'claude' && '：用浏览器打开邮件里的链接，显示验证码的话填回这里'}。
          </p>
          <div className="flex gap-2">
            <button className="chip" onClick={() => setGoogle(false)}>知道了，用邮箱</button>
            <button className="chip" onClick={() => void backend.set('ai_edge', [...edges.split(',').filter((x) => x && x !== ai), ai].join(',')).then(() => backend.aiWindow()).catch((e) => setFailed(String(e)))}>改用 Edge 小窗口登录</button>
          </div>
        </div>
      )}
      <div className="ai-frame" ref={frame} data-ready={ready || undefined}>
        {failed ? (
          <>
            <p className="warn" role="alert">{failed}</p>
            <button className="chip !px-5" onClick={() => void reload()}>再试一次</button>
          </>
        ) : (
          !ready && <p className="dim">正在打开 {AIS[ai]}…</p>
        )}
      </div>
    </>
  )
}

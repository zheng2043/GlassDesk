import { useEffect, useState, type ReactNode } from 'react'
import { AIS, chosen, inEdge } from '../ai'
import { backend, type AppState } from '../backend'
import { FolderButton, type FolderSetting } from './FolderButton'
import { ShortcutRow } from './ShortcutRow'
import { TermForm } from './TermForm'

const SHORTCUT_LABELS = { toggle: '展开或收起面板', study: '打开学习', games: '打开游戏', claude: '打开或收起 AI 对话' }

export function Settings({ state, onAi }: { state: AppState; onAi: () => void }) {
  const get = (key: string, fallback: string) => state.settings[key] ?? fallback
  return (
    <div className="grid gap-5 pb-4">
      <Group title="文件夹">
        <FolderRow state={state} setting="study_root" label="学习" />
        <FolderRow state={state} setting="games_root" label="游戏" />
        <FolderRow state={state} setting="workspace_root" label="工作台" />
      </Group>
      <Group title="本学期" note="Week 从开学那一周的周一算起。假期周默认不算进 Week 数。">
        <TermForm term={state.term} />
      </Group>
      <Group title="外观与停靠" note={get('glass', 'auto') === 'auto' ? '主题选自动时，亮的桌面配浅色玻璃，暗的配深色玻璃，这样最通透。' : undefined}>
        <Choice label="停靠在" value={get('edge', 'right')} options={{ left: '左侧', right: '右侧' }} onChange={(v) => backend.set('edge', v)} />
        <Slider label="挂件高度" setting="pill_pos" value={Number(get('pill_pos', '0.4'))} />
        <Choice label="背景" value={get('glass', 'auto')} options={{ auto: '玻璃', solid: '纯色' }} onChange={(v) => backend.set('glass', v)} />
        {get('glass', 'auto') === 'auto' && <Slider label="通透" setting="clarity" value={Number(get('clarity', '0.8'))} />}
        <Choice label="主题" value={get('theme', 'auto')} options={{ auto: '自动', light: '浅色', dark: '深色' }} onChange={(v) => backend.set('theme', v)} />
      </Group>
      <Group title="提醒" note="每场考试一天最多一次，全屏时不弹。">
        <label className="row">
          <span>切回桌面时弹出考试提醒</span>
          <input type="checkbox" className="switch" checked={get('bubble', 'on') === 'on'} onChange={(e) => void backend.set('bubble', e.target.checked ? 'on' : 'off')} />
        </label>
      </Group>
      <Notifications exam={get('notify_exam', '7d,1d,2h')} assignment={get('notify_assignment', '7d,1d')} />
      <AiSetup state={state} onAi={onAi} />
      <Group title="快捷键">
        {state.shortcuts.map((s) => (
          <ShortcutRow key={s.id} label={SHORTCUT_LABELS[s.id]} shortcut={s} />
        ))}
      </Group>
      <Group title="启动">
        <label className="row">
          <span>随 Windows 启动</span>
          <input type="checkbox" className="switch" checked={state.autostart} onChange={(e) => void backend.setAutostart(e.target.checked)} />
        </label>
      </Group>
      <Diagnostics state={state} />
    </div>
  )
}

function AiSetup({ state, onAi }: { state: AppState; onAi: () => void }) {
  const [error, setError] = useState('')
  const ai = chosen(state.settings) ?? 'claude'
  const edge = inEdge(state.settings, ai)
  const setEdge = (on: boolean) => void backend.set('ai_edge', [...(state.settings.ai_edge ?? '').split(',').filter((id) => id && id !== ai), ...(on ? [ai] : [])].join(','))
  const go = () => {
    if (edge) return void backend.aiWindow().then(() => setError(''), (e) => setError(String(e)))
    // 没点过选项就直接登录的，记下默认的那个
    void backend.set('ai', ai).then(onAi)
  }
  return (
    <Group
      title="AI 对话"
      note="登录一次就行，之后点上面的 AI 按钮直接打开对话。两个的登录分开保存，换来换去不用重新登录。打开它之前不联网，网页看不到 GlassDesk 里的课程和文件。"
    >
      <Choice label="用哪个" value={ai} options={AIS} onChange={(v) => (setError(''), void backend.set('ai', v))} />
      <label className="row">
        <span>
          用 Edge 小窗口打开
          <span className="block text-[12px] dim">只能用 Google 登录时才需要，打开后不在面板里</span>
        </span>
        <input type="checkbox" className="switch" checked={edge} onChange={(e) => setEdge(e.target.checked)} />
      </label>
      <Action onClick={go}>登录或打开 {AIS[ai]}</Action>
      {error && <p className="warn px-3 pb-2.5" role="alert">{error}</p>}
    </Group>
  )
}

const STAGES: [string, string][] = [['7d', '7 天前'], ['3d', '3 天前'], ['1d', '1 天前'], ['2h', '2 小时前']]

function Notifications({ exam, assignment }: { exam: string; assignment: string }) {
  const [blocked, setBlocked] = useState(false)
  const [error, setError] = useState('')
  useEffect(() => void backend.notifyBlocked().then(setBlocked), [])
  const test = () =>
    void backend.notifyTest().then(
      () => setError(''),
      (e) => setError(String(e)),
    )
  return (
    <Group title="Windows 通知" note="按天提醒的在当天早上 9 点弹。没开 GlassDesk 时 Windows 也会弹；关机错过的，下次打开时补上。">
      <Stages label="考试" setting="notify_exam" value={exam} />
      <Stages label="作业截止" setting="notify_assignment" value={assignment} />
      <Action onClick={test}>弹一条试试</Action>
      {(error || blocked) && <p className="warn px-3 pb-2.5" role="alert">{error || 'GlassDesk 的通知被关掉了，在 Windows 设置 > 系统 > 通知里可以打开'}</p>}
    </Group>
  )
}

function Stages({ label, setting, value }: { label: string; setting: string; value: string }) {
  const on = value.split(',').filter(Boolean)
  const toggle = (id: string) => void backend.set(setting, STAGES.map(([s]) => s).filter((s) => (s === id) !== on.includes(s)).join(','))
  return (
    <div className="row flex-wrap" role="group" aria-label={label}>
      <span>{label}</span>
      <div className="flex gap-1.5">
        {STAGES.map(([id, text]) => (
          <button key={id} className="chip small" aria-pressed={on.includes(id)} onClick={() => toggle(id)}>{text}</button>
        ))}
      </div>
    </div>
  )
}

function Group({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  return (
    <section>
      <h2>{title}</h2>
      <div className="group">{children}</div>
      {note && <p className="note">{note}</p>}
    </section>
  )
}

function Action({ onClick, children }: { onClick: () => void; children: ReactNode }) {
  return (
    <div className="row">
      <button className="chip" onClick={onClick}>{children}</button>
    </div>
  )
}

function FolderRow({ state, setting, label }: { state: AppState; setting: FolderSetting; label: string }) {
  const path = state.settings[setting]
  const [missing, setMissing] = useState(false)
  useEffect(() => {
    let live = true
    if (path) void backend.folderExists(path).then((ok) => live && setMissing(!ok))
    else setMissing(false)
    return () => void (live = false)
  }, [path])
  return (
    <div className="row flex-wrap">
      <span>{label}</span>
      <FolderButton state={state} setting={setting} />
      {missing && <p className="warn basis-full text-[12px]" role="alert">找不到这个文件夹，可能被移动或改名了</p>}
    </div>
  )
}

function Choice(props: { label: string; value: string; options: Record<string, string>; onChange: (v: string) => void }) {
  return (
    <div className="row" role="radiogroup" aria-label={props.label}>
      <span>{props.label}</span>
      <div className="segmented">
        {Object.entries(props.options).map(([id, text]) => (
          <button key={id} role="radio" aria-checked={id === props.value} onClick={() => props.onChange(id)}>
            {text}
          </button>
        ))}
      </div>
    </div>
  )
}

/** 拖动时只改显示，松手才保存，免得面板追着鼠标跑。 */
function Slider({ label, setting, value }: { label: string; setting: string; value: number }) {
  const [v, setV] = useState(value)
  useEffect(() => setV(value), [value])
  const commit = () => v !== value && void backend.set(setting, String(v))
  return (
    <label className="row">
      <span>{label}</span>
      <input type="range" min={0} max={1} step={0.05} value={v} aria-valuetext={`${Math.round(v * 100)}%`} onChange={(e) => setV(Number(e.target.value))} onPointerUp={commit} onKeyUp={commit} onBlur={commit} />
    </label>
  )
}

/** 出问题时把这一段发过来，就不用来回猜。 */
function Diagnostics({ state }: { state: AppState }) {
  const [copied, setCopied] = useState(false)
  const { glass, seeThrough, scale } = state.health
  const text = [
    `GlassDesk ${state.version}`,
    `Windows ${state.windowsBuild}`,
    `WebView2 ${state.webview}`,
    `缩放 ${Math.round(scale * 100)}%`,
    `背景：${glass}`,
    `窗口透明：${seeThrough === null ? '还没检测' : seeThrough ? '正常' : '异常'}`,
  ].join('\n')
  const copy = async () => {
    await navigator.clipboard.writeText(text)
    setCopied(true)
    setTimeout(() => setCopied(false), 2000)
  }
  return (
    <Group title="诊断" note="显示不对时，点复制再发给我。里面没有文件名或个人信息。">
      <pre className="px-3 py-2.5 text-[12px] leading-relaxed whitespace-pre-wrap">{text}</pre>
      <Action onClick={copy}>{copied ? '已复制' : '复制'}</Action>
    </Group>
  )
}

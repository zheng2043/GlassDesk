import { useEffect, useState, type CSSProperties, type ReactNode } from 'react'
import { AIS, chosen, inEdge } from '../ai'
import { backend, type AppState, type Sem } from '../backend'
import { Bell, Calendar, Chat, Folder, Gear } from '../icons'
import { activeSem } from '../school'
import { FolderButton, type FolderSetting } from './FolderButton'
import { ShortcutRow } from './ShortcutRow'
import { BLANK_PLAN, PlanForm } from './PlanForm'

const SHORTCUT_LABELS = { toggle: '展开或收起面板', study: '打开学习', games: '打开游戏', claude: '打开或收起 AI 对话' }

type Cat = 'folder' | 'exam' | 'remind' | 'ai' | 'system'
const CATS: { id: Cat; name: string; Icon: typeof Folder }[] = [
  { id: 'folder', name: '文件夹', Icon: Folder },
  { id: 'exam', name: '考试', Icon: Calendar },
  { id: 'remind', name: '提醒', Icon: Bell },
  { id: 'ai', name: 'AI', Icon: Chat },
  { id: 'system', name: '系统', Icon: Gear },
]
/** 换到别的页再回来时，仍停在同一类 */
let lastCat: Cat = 'folder'
/** 下次打开设置时停在这一类 */
export const startAt = (cat: Cat) => void (lastCat = cat)

/** 左边是分类，右边只有这一类，也只在这一类里滚动。 */
export function Settings({ state, onAi, onSem, onSchool, onSetup }: { state: AppState; onAi: () => void; onSem: () => void; onSchool: () => void; onSetup: () => void }) {
  const [cat, setCat] = useState(lastCat)
  /** 定位块往上还是往下滑：先到的那一头快，另一头跟上 */
  const [up, setUp] = useState(false)
  const at = CATS.findIndex((c) => c.id === cat)
  const pick = (id: Cat) => {
    startAt(id)
    setUp(CATS.findIndex((c) => c.id === id) < at)
    setCat(id)
  }
  return (
    <div className="cfg">
      <nav className="cfg-list" aria-label="设置分类">
        <i className="cfg-spot" data-up={up || undefined} style={{ '--at': at / (CATS.length - 1), '--of': CATS.length } as CSSProperties} aria-hidden />
        {CATS.map(({ id, name, Icon }) => (
          <button key={id} aria-current={cat === id || undefined} onClick={() => pick(id)}>
            <Icon width={19} height={19} />
            <span>{name}</span>
          </button>
        ))}
      </nav>
      <div className="cfg-page" key={cat}>
        {cat === 'folder' ? (
          <Folders state={state} onSchool={onSchool} onSetup={onSetup} />
        ) : cat === 'exam' ? (
          <ExamSetup state={state} onSem={onSem} />
        ) : cat === 'remind' ? (
          <Notifications exam={state.settings.notify_exam ?? '7d,1d,2h'} assignment={state.settings.notify_assignment ?? '7d,1d'} memo={state.settings.notify_memo ?? '1d,2h'} />
        ) : cat === 'ai' ? (
          <AiSetup state={state} onAi={onAi} />
        ) : (
          <System state={state} />
        )}
      </div>
    </div>
  )
}

function Folders({ state, onSchool, onSetup }: { state: AppState; onSchool: () => void; onSetup: () => void }) {
  const sem = activeSem(state) ?? state.sem
  /** 第一次打开时全跳过了，一个文件夹都还没选 */
  const bare = !state.school && !sem?.folder && !state.settings.games_root && !state.settings.workspace_root
  return (
    <Group title="文件夹">
      {bare && (
        <div className="row">
          <span className="dim min-w-0 !shrink text-[12.5px]">还没有选文件夹</span>
          <button className="chip" onClick={onSetup}>帮我建好</button>
        </div>
      )}
      {state.school ? (
        <div className="row">
          <span>学校</span>
          <button className="folder" title={state.school.root} onClick={onSchool}>
            <Folder width={18} height={18} />
            <span>{state.school.root.split(/[\\/]/).filter(Boolean).pop()}{sem?.year ? ` · ${sem.label}` : ''}</span>
          </button>
        </div>
      ) : (
        <>
          <FolderRow state={state} setting="study_root" label="学习" />
          <div className="row">
            <span className="dim min-w-0 !shrink text-[12.5px]">每个新学期自己换文件夹</span>
            <button className="chip" onClick={onSchool}>按学年管理</button>
          </div>
        </>
      )}
      <FolderRow state={state} setting="games_root" label="游戏" />
      <FolderRow state={state} setting="workspace_root" label="工作台" />
      <FolderRow state={state} setting="life_root" label="生活" />
    </Group>
  )
}

/** 学期时间、假期，和切回桌面时的考试气泡 */
function ExamSetup({ state, onSem }: { state: AppState; onSem: () => void }) {
  return (
    <>
      {state.sem && <TermSettings key={state.sem.id} title={state.active === null ? '上个学期' : '本学期'} sem={state.sem} />}
      {state.next ? (
        <TermSettings key={state.next.id} title="下个学期" sem={state.next} onRemove={() => void backend.semCancel()} />
      ) : (
        <button className="secondary !flex-none" onClick={onSem}>添加新学期</button>
      )}
      <Group title="考试气泡" note="每场考试一天最多一次，全屏时不弹。">
        <label className="row">
          <span>切回桌面时弹出考试提醒</span>
          <input type="checkbox" className="switch" checked={(state.settings.bubble ?? 'on') === 'on'} onChange={(e) => void backend.set('bubble', e.target.checked ? 'on' : 'off')} />
        </label>
      </Group>
    </>
  )
}

function System({ state }: { state: AppState }) {
  const get = (key: string, fallback: string) => state.settings[key] ?? fallback
  return (
    <>
      <Group title="外观与停靠" note={get('glass', 'auto') === 'auto' ? '主题选自动时，亮的桌面配浅色玻璃，暗的配深色玻璃，这样最通透。' : undefined}>
        <Choice label="停靠在" value={get('edge', 'right')} options={{ left: '左侧', right: '右侧' }} onChange={(v) => backend.set('edge', v)} />
        <Slider label="挂件高度" setting="pill_pos" value={Number(get('pill_pos', '0.4'))} />
        <div className="row">
          <span>
            界面位置
            <span className="block text-[12px] dim">按住顶部拖动，松手靠边；按了图钉就停在原地</span>
          </span>
        </div>
        <Choice label="背景" value={get('glass', 'auto')} options={{ auto: '玻璃', solid: '纯色' }} onChange={(v) => backend.set('glass', v)} />
        {get('glass', 'auto') === 'auto' && <Slider label="通透" setting="clarity" value={Number(get('clarity', '0.8'))} />}
        <Choice label="主题" value={get('theme', 'auto')} options={{ auto: '自动', light: '浅色', dark: '深色' }} onChange={(v) => backend.set('theme', v)} />
        <label className="row" title="每页下面教怎么用的小字">
          <span>用户指引提示</span>
          <input type="checkbox" className="switch" checked={get('hints', 'on') === 'on'} onChange={(e) => void backend.set('hints', e.target.checked ? 'on' : 'off')} />
        </label>
      </Group>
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
      <p className="note pt-0 text-center">GlassDesk {state.version}</p>
    </>
  )
}

/** 改完整、日期也合理就存下 */
function TermSettings({ title, sem, onRemove }: { title: string; sem: Sem; onRemove?: () => void }) {
  const [error, setError] = useState('')
  return (
    <section>
      <h2 className="flex justify-between">
        {title}
        <span className="font-normal">{sem.label}</span>
      </h2>
      <PlanForm plan={sem.plan ?? BLANK_PLAN} onChange={(plan, dates) => dates && void backend.semSave(sem.id, plan).then(() => setError(''), (e) => setError(String(e)))} />
      {error && <p className="warn px-1 pt-2" role="alert">{error}</p>}
      {onRemove && <button className="chip danger mt-3" onClick={onRemove}>先不加这个学期</button>}
    </section>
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
      note="登录一次就行，之后点上面的 AI 按钮直接打开对话。每个的登录分开保存，换来换去不用重新登录。打开它之前不联网，网页看不到 GlassDesk 里的课程和文件。"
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

function Notifications({ exam, assignment, memo }: { exam: string; assignment: string; memo: string }) {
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
      <Stages label="其他提醒" setting="notify_memo" value={memo} />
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
      {note && <p className="note hint">{note}</p>}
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
  const path = setting === 'study_root' ? (activeSem(state) ?? state.sem)?.folder : state.settings[setting]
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

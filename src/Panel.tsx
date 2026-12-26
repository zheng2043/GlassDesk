import { useEffect, useState, type CSSProperties, type ReactNode } from 'react'
import { backend, useAppState, useNow, type Backdrop, type Opened } from './backend'
import { ExamStrip } from './ExamStrip'
import { MemoStrip } from './MemoStrip'
import { glassStyle, prefersDark } from './glass'
import { Book, Chat, Check, Code, Collapse, Cup, Gamepad, Gear, Paper, Pin, Plus } from './icons'
import { chosen, inEdge } from './ai'
import { draggingOut } from './drop'
import { Ai } from './pages/Ai'
import { Assignments } from './pages/Assignments'
import { Exams } from './pages/Exams'
import { Games } from './pages/Games'
import { Life } from './pages/Life'
import { NewSem } from './pages/NewSem'
import { SchoolPage } from './pages/SchoolPage'
import { Settings } from './pages/Settings'
import { Study } from './pages/Study'
import { Todo } from './pages/Todo'
import { Welcome } from './pages/Welcome'
import { Workspace } from './pages/Workspace'
import { SpotlightNav, type NavItem } from './SpotlightNav'
import { clock, headline, phaseOf, shortDate, type Phase } from './week'

type Tab = 'games' | 'todo' | 'study' | 'assignments' | 'workspace' | 'life'
const NAV: NavItem<Tab>[] = [
  { id: 'study', label: '学习', Icon: Book },
  { id: 'todo', label: '待办', Icon: Check },
  { id: 'assignments', label: '作业', Icon: Paper },
  { id: 'workspace', label: '工作台', Icon: Code },
  { id: 'life', label: '生活', Icon: Cup },
  { id: 'games', label: '游戏', Icon: Gamepad },
]
type Page = Tab | 'exams' | 'settings' | 'ai' | 'sem' | 'school'
const isTab = (s: string | null): s is Tab => NAV.some((n) => n.id === s)
const isPage = (s: string | null): s is Page => s === 'settings' || s === 'exams' || s === 'ai' || s === 'sem' || s === 'school' || isTab(s)
const isField = (t: EventTarget | null) => t instanceof HTMLTextAreaElement || (t instanceof HTMLInputElement && !['range', 'checkbox'].includes(t.type))

const systemDark = matchMedia('(prefers-color-scheme: dark)')

export function Panel() {
  const now = useNow()
  const state = useAppState(now)
  const [page, setPage] = useState<Page>('study')
  const [pinned, setPinned] = useState(false)
  const [open, setOpen] = useState(false)
  const [backdrop, setBackdrop] = useState<Backdrop | null>(null)
  const [dark, setDark] = useState(systemDark.matches)

  useEffect(() => {
    const show = (e: Opened) => {
      setBackdrop(e.backdrop)
      if (isPage(e.section)) setPage(e.section)
      setOpen(true)
    }
    const stops = [
      backend.onOpened(show),
      backend.onSection((s) => isPage(s) && setPage(s)),
      backend.onBackdrop(setBackdrop),
      backend.onClosed(() => {
        setOpen(false)
        // 收起后别留着输入框的焦点，否则下次展开会以为还在输入
        ;(document.activeElement as HTMLElement | null)?.blur()
      }),
      // 考试和设置页接不了文件。拖着文件经过导航时，可以在它们之间切换
      backend.onFileDrag((e) => {
        if (e.type !== 'over' || draggingOut()) return
        const tab = document.elementFromPoint(e.x, e.y)?.closest<HTMLElement>('[data-tab]')?.dataset.tab
        const takes = (p: string | undefined) => p === 'study' || p === 'todo' || p === 'assignments' || p === 'workspace' || p === 'life' || p === 'games'
        setPage((p) => (takes(tab) ? (tab as Page) : takes(p) || p === 'ai' ? p : 'study'))
      }),
    ]
    // 第一次展开可能早于网页加载完
    void backend.opened().then((e) => e && show(e))
    const onKey = (e: KeyboardEvent) => {
      if (e.key === 'Escape' && !e.defaultPrevented && !draggingOut()) backend.closePanel()
    }
    // 正在填写时，鼠标移开也不收起
    const onIn = (e: FocusEvent) => isField(e.target) && backend.hold(true)
    const onOut = (e: FocusEvent) => isField(e.target) && backend.hold(false)
    const onTheme = () => setDark(systemDark.matches)
    addEventListener('keydown', onKey)
    addEventListener('focusin', onIn)
    addEventListener('focusout', onOut)
    systemDark.addEventListener('change', onTheme)
    return () => {
      stops.forEach((stop) => stop())
      removeEventListener('keydown', onKey)
      removeEventListener('focusin', onIn)
      removeEventListener('focusout', onOut)
      systemDark.removeEventListener('change', onTheme)
    }
  }, [])

  const theme = state?.settings.theme
  const isDark = theme === 'dark' || (theme !== 'light' && (backdrop ? prefersDark(backdrop) : dark))
  useEffect(() => {
    document.documentElement.dataset.theme = isDark ? 'dark' : 'light'
  }, [isDark])

  if (!state) return null
  const welcome = !state.settings.onboarded
  const edge = state.settings.edge === 'left' ? 'left' : 'right'
  const ai = chosen(state.settings)
  const { phase } = phaseOf(now, state.sem, state.next)
  const holiday = phase.kind === 'holiday' || phase.kind === 'over'
  const openAi = () => {
    if (page === 'ai') return setPage('study')
    // 放不进面板的直接叫出小窗口；打不开时到 AI 页说明原因
    if (ai && inEdge(state.settings, ai)) return void backend.aiWindow().catch(() => setPage('ai'))
    setPage('ai')
  }
  const togglePin = () => {
    backend.pin(!pinned)
    setPinned(!pinned)
  }

  return (
    <div className="stage" data-open={open || undefined} data-edge={edge}>
      <main className="panel" data-hints={state.settings.hints} style={glassStyle(backdrop, isDark, Number(state.settings.clarity ?? 0.8)) as CSSProperties}>
        <div className="glass" data-solid={!backdrop || undefined} aria-hidden>
          <div className="glass-view" />
          <div className="glass-lens" />
          <div className="glass-veil" />
        </div>
        <Header phase={phase} now={now}>
          <button className="round" aria-pressed={pinned} title={pinned ? '取消固定' : '固定面板，不自动收起'} onClick={togglePin}>
            <Pin />
          </button>
          {!welcome && (
            <button className="round" aria-pressed={page === 'ai'} title="AI 对话" onClick={openAi}>
              <Chat />
            </button>
          )}
          {!welcome && (
            <button className="round" aria-pressed={page === 'settings'} title="设置" onClick={() => setPage(page === 'settings' ? 'study' : 'settings')}>
              <Gear />
            </button>
          )}
          <button className="round" title="收起" onClick={backend.closePanel}>
            <Collapse style={edge === 'left' ? { transform: 'scaleX(-1)' } : undefined} />
          </button>
        </Header>
        {welcome ? (
          <Welcome state={state} onDone={() => setPage('study')} />
        ) : (
          <>
            {phase.kind === 'over' && page !== 'sem' && (
              <button className="primary new-sem" onClick={() => setPage('sem')}>
                <Plus width={18} height={18} />
                添加新学期
              </button>
            )}
            <MemoStrip memos={state.memos} now={now} open={open} onOpen={() => setPage('exams')} />
            <ExamStrip exams={state.exams} now={now} open={open} holiday={holiday} onOpen={() => setPage('exams')} />
            <SpotlightNav items={NAV} active={isTab(page) ? page : null} onSelect={setPage} />
            <div className="page" data-ai={page === 'ai' || undefined} key={page}>
              {page === 'study' ? (
                <Study state={state} open={open} phase={phase} onAdd={() => setPage('sem')} onExams={() => setPage('exams')} onSchool={() => setPage('school')} />
              ) : page === 'todo' ? (
                <Todo state={state} open={open} />
              ) : page === 'settings' ? (
                <Settings state={state} onAi={() => setPage('ai')} onSem={() => setPage('sem')} onSchool={() => setPage('school')} />
              ) : page === 'sem' ? (
                <NewSem state={state} onDone={() => setPage('study')} onBack={() => setPage('study')} />
              ) : page === 'school' ? (
                <SchoolPage state={state} onDone={() => setPage('study')} />
              ) : page === 'ai' ? (
                <Ai state={state} open={open} onSettings={() => setPage('settings')} />
              ) : page === 'exams' ? (
                <Exams exams={state.exams} memos={state.memos} known={state.courses} now={now} holiday={holiday} />
              ) : page === 'assignments' ? (
                <Assignments state={state} now={now} open={open} />
              ) : page === 'workspace' ? (
                <Workspace state={state} open={open} />
              ) : page === 'life' ? (
                <Life state={state} open={open} />
              ) : (
                <Games state={state} open={open} />
              )}
            </div>
          </>
        )}
      </main>
    </div>
  )
}

function Header({ phase, now, children }: { phase: Phase; now: Date; children: ReactNode }) {
  return (
    <header>
      <div className="flex items-start justify-between gap-3">
        <h1>
          <strong>{headline(phase)}</strong>
          <time dateTime={now.toISOString()}>
            {shortDate(now)} {clock(now)}
          </time>
        </h1>
        <div className="flex shrink-0 gap-1.5">{children}</div>
      </div>
      {'cells' in phase && (
        <div className="weeks" role="img" aria-label={`本学期共 ${phase.cells.length} 周`}>
          {phase.cells.map((c, i) => (
            <i key={i} data-cell={c.state} data-part={c.part} />
          ))}
        </div>
      )}
    </header>
  )
}

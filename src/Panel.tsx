import { useEffect, useMemo, useRef, useState, type CSSProperties, type ReactNode } from 'react'
import { backend, useAppState, useNow, type Backdrop, type Blocks, type Opened } from './backend'
import { ExamStrip } from './ExamStrip'
import { MemoStrip } from './MemoStrip'
import { Rail } from './Rail'
import { glassStyle, gooStyle, prefersDark } from './glass'
import { Goo } from './Goo'
import { Book, Chat, Check, Chevron, Code, Collapse, Cup, Gamepad, Gear, Paper, Pin, Plus } from './icons'
import { chosen, inEdge } from './ai'
import { Ball, lookOf } from './Ball'
import { useDrag } from './drag'
import { draggingOut } from './drop'
import { useEntrance, type Opening } from './entrance'
import { Ai } from './pages/Ai'
import { Assignments } from './pages/Assignments'
import { Exams } from './pages/Exams'
import { Games } from './pages/Games'
import { Life } from './pages/Life'
import { NewSem } from './pages/NewSem'
import { SchoolPage } from './pages/SchoolPage'
import { Settings, startAt } from './pages/Settings'
import { Study } from './pages/Study'
import { Todo } from './pages/Todo'
import { Welcome } from './pages/Welcome'
import { Workspace } from './pages/Workspace'
import { useShape } from './shape'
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
type Page = Tab | 'exams' | 'settings' | 'sem' | 'school' | 'setup'
const isTab = (s: string | null): s is Tab => NAV.some((n) => n.id === s)
const isPage = (s: string | null): s is Page => s === 'settings' || s === 'exams' || s === 'sem' || s === 'school' || isTab(s)
const isField = (t: EventTarget | null) => t instanceof HTMLTextAreaElement || (t instanceof HTMLInputElement && !['range', 'checkbox'].includes(t.type))

const systemDark = matchMedia('(prefers-color-scheme: dark)')

export function Panel() {
  const now = useNow()
  const state = useAppState(now)
  const [page, setPage] = useState<Page>('study')
  const [pinned, setPinned] = useState(false)
  const [opening, setOpening] = useState<Opening>({ turn: 0, open: false, floating: null })
  const { open } = opening
  const [backdrop, setBackdrop] = useState<Backdrop | null>(null)
  const [dark, setDark] = useState(systemDark.matches)
  const [blocks, setBlocks] = useState<Blocks | null>(null)
  const stage = useRef<HTMLDivElement>(null)
  const panel = useRef<HTMLElement>(null)
  const slot = useRef<HTMLDivElement>(null)
  const beside = useRef<HTMLDivElement>(null)
  /** 去设置之前在哪一页，导航缩成的按钮上画的也是它 */
  const last = useRef<Tab>('study')
  const door = useRef<HTMLDivElement>(null)
  const bits = useRef<SVGGElement>(null)
  const parts = useMemo(() => ({ stage, panel, slot, ai: beside, door, bits }), [])
  /** 面板靠着哪一侧。自己拖过的话，和挂件停靠的那一侧可能不一样 */
  const left = blocks?.left ?? state?.settings.edge === 'left'
  const docked = state?.settings.edge === 'left'
  const { at, moving, go, paint } = useShape(blocks, left, open, parts, `${!!state} ${state?.settings.onboarded} ${page}`)
  const rested = useEntrance(opening, blocks, docked, at, parts, paint, !!state)
  const { dragging, dock, handle } = useDrag(stage, blocks, at, pinned, rested && !moving, setBlocks)

  /** 打开一页。AI 占着导航下面时，让它到旁边去；旁边放不下就收起来 */
  const visit = (to: Page) => {
    setPage(to)
    if (at === 'below') go(blocks?.beside ? 'side' : 'off')
  }
  /** 点导航。AI 在旁边时再点一下现在这一页，页面收起，AI 回到导航下面 */
  const select = (to: Tab) => (at === 'side' && to === page ? go('below') : visit(to))
  /** 点导航缩成的按钮：导航回来，AI 到旁边去；从设置里就回到刚才那一页 */
  const back = () => visit(page === 'settings' ? last.current : page)
  const live = useRef({ visit, back, at, open })
  live.current = { visit, back, at, open }

  useEffect(() => {
    const goto = (section: string | null, jump: boolean) => {
      if (section === 'ai') {
        if (live.current.at === 'off') go('side', jump)
      } else if (isPage(section)) live.current.visit(section)
    }
    const show = (e: Opened) => {
      setBackdrop(e.backdrop)
      setBlocks(e.blocks)
      setOpening((o) => ({ turn: o.turn + 1, open: true, floating: e.floating }))
      goto(e.section, true)
    }
    const stops = [
      backend.onOpened(show),
      backend.onSection((s) => goto(s, false)),
      backend.onBackdrop(setBackdrop),
      backend.onBlocks(setBlocks),
      backend.onClosed(() => {
        setOpening((o) => ({ ...o, open: false }))
        // 收起后别留着输入框的焦点，否则下次展开会以为还在输入
        ;(document.activeElement as HTMLElement | null)?.blur()
      }),
      // 考试和设置页接不了文件。拖着文件经过导航时，可以在它们之间切换
      backend.onFileDrag((e) => {
        if (e.type !== 'over' || draggingOut()) return
        const under = document.elementFromPoint(e.x, e.y)
        const tab = under?.closest<HTMLElement>('[data-tab]')?.dataset.tab
        if (under?.closest('.mini-nav')) live.current.back()
        else if (isTab(tab ?? null)) live.current.visit(tab as Tab)
        else if (live.current.at !== 'below') setPage((p) => (isTab(p) ? p : 'study'))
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
  }, [go])

  const theme = state?.settings.theme
  const isDark = theme === 'dark' || (theme !== 'light' && (backdrop ? prefersDark(backdrop) : dark))
  useEffect(() => {
    document.documentElement.dataset.theme = isDark ? 'dark' : 'light'
  }, [isDark])

  if (!state) return null
  const welcome = !state.settings.onboarded
  const ai = chosen(state.settings)
  const { phase } = phaseOf(now, state.sem, state.next)
  const holiday = phase.kind === 'holiday' || phase.kind === 'over'
  const openAi = () => {
    if (at !== 'off') return go('off')
    // 放不进面板的直接叫出小窗口；打不开时到 AI 那里说明原因
    if (ai && inEdge(state.settings, ai)) return void backend.aiWindow().catch(() => go('side'))
    go('side')
  }
  const togglePin = () => {
    setPinned(!pinned)
    // 松开图钉时，停在半路的面板靠到最近的一侧
    void backend.pin(!pinned).then(() => {
      if (pinned) void dock()
    })
  }

  const clarity = Number(state.settings.clarity ?? 0.8)
  const below = at === 'below'
  const gone = below && !moving
  const showing = open && !below
  if (isTab(page)) last.current = page
  const mini = below || page === 'settings'
  const Last = NAV.find((n) => n.id === last.current)!.Icon

  return (
    <>
      <div className="stage" ref={stage} data-gone="" data-moving={moving || undefined} data-dragging={dragging || undefined} data-hints={state.settings.hints} style={gooStyle(backdrop, isDark, clarity) as CSSProperties}>
        <Goo solid={!backdrop} />
        <main className="panel" ref={panel} style={glassStyle(backdrop, isDark, clarity, below ? backdrop?.wide ?? backdrop : backdrop) as CSSProperties}>
          <div className="glass" data-solid={!backdrop || undefined} aria-hidden>
            <div className="glass-view" />
            <div className="glass-lens" />
            <div className="glass-veil" />
          </div>
          <Header phase={phase} now={now} handle={handle}>
            <button className="round" aria-pressed={pinned} title={pinned ? '取消固定，靠回最近的一侧' : '固定面板，拖到哪里就停在哪里，鼠标移开也不收起'} onClick={togglePin}>
              <Pin />
            </button>
            {!welcome && (
              <button className="round" aria-pressed={at !== 'off'} title="AI 对话" onClick={openAi}>
                <Chat />
              </button>
            )}
            {!welcome && (
              <button className="round" aria-pressed={page === 'settings' && !below} title="设置" onClick={() => visit(page === 'settings' && !below ? last.current : 'settings')}>
                <Gear />
              </button>
            )}
            <button className="round" title="收起" onClick={backend.closePanel}>
              <Collapse style={left ? { transform: 'scaleX(-1)' } : undefined} />
            </button>
          </Header>
          {welcome ? (
            <Welcome state={state} onDone={() => setPage('study')} />
          ) : (
            <>
              {phase.kind === 'over' && page !== 'sem' && (
                <button className="primary new-sem" onClick={() => visit('sem')}>
                  <Plus width={18} height={18} />
                  添加新学期
                </button>
              )}
              <MemoStrip memos={state.memos} now={now} open={open} onOpen={() => visit('exams')} />
              <Rail
                mini={mini}
                strip={<ExamStrip exams={state.exams} now={now} open={open} holiday={holiday} onOpen={() => visit('exams')} />}
                nav={<SpotlightNav items={NAV} active={isTab(page) ? page : mini ? last.current : null} onSelect={select} />}
                button={
                  <button className="mini-nav" title="展开导航" onClick={back}>
                    <Last width={19} height={19} />
                    <Chevron width={11} height={11} />
                  </button>
                }
              />
              <div className="slot" ref={slot}>
                <div className="page" key={page} hidden={gone} data-page={page}>
                  {page === 'study' ? (
                    <Study state={state} open={showing} phase={phase} onAdd={() => setPage('sem')} onExams={() => setPage('exams')} onSchool={() => setPage('school')} />
                  ) : page === 'todo' ? (
                    <Todo state={state} open={showing} />
                  ) : page === 'settings' ? (
                    <Settings state={state} onAi={() => go('side')} onSem={() => setPage('sem')} onSchool={() => setPage('school')} onSetup={() => setPage('setup')} />
                  ) : page === 'setup' ? (
                    <Welcome state={state} onDone={() => setPage('study')} />
                  ) : page === 'sem' ? (
                    <NewSem state={state} onDone={() => setPage('study')} onBack={() => setPage('study')} />
                  ) : page === 'school' ? (
                    <SchoolPage state={state} onDone={() => setPage('study')} />
                  ) : page === 'exams' ? (
                    <Exams exams={state.exams} memos={state.memos} known={state.courses} now={now} holiday={holiday} />
                  ) : page === 'assignments' ? (
                    <Assignments state={state} now={now} open={showing} />
                  ) : page === 'workspace' ? (
                    <Workspace state={state} open={showing} />
                  ) : page === 'life' ? (
                    <Life state={state} open={showing} />
                  ) : (
                    <Games state={state} open={showing} />
                  )}
                </div>
              </div>
            </>
          )}
        </main>
        {(at !== 'off' || moving) && (
          <div className="beside" ref={beside}>
            <Ai state={state} still={rested && !moving && !dragging} place={`${at} ${JSON.stringify(blocks)}`} onSettings={() => (startAt('ai'), visit('settings'))} />
          </div>
        )}
      </div>
      <div className="door" ref={door} aria-hidden>
        <Ball look={lookOf(state, now)} left={docked} />
      </div>
      <svg className="door-bits" aria-hidden>
        <g ref={bits} />
      </svg>
    </>
  )
}

function Header({ phase, now, handle, children }: { phase: Phase; now: Date; handle: ReturnType<typeof useDrag>['handle']; children: ReactNode }) {
  return (
    <header title="按住可以拖动界面" {...handle}>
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

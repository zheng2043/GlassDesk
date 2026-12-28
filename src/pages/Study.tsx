import { Fragment, useEffect, useState } from 'react'
import { backend, type AppState, type Course, type Item, type Practice, type Role, type Sem } from '../backend'
import { DropBar, dragSource, useFileDrop, type FileDrop } from '../drop'
import { Files } from '../Files'
import { Fold } from '../Fold'
import { Back, Calendar, File, Folder, Note, Plus } from '../icons'
import { activeSem } from '../school'
import { Submit } from '../Submit'
import { bare, offsetLabel, readyAfter, taskName } from '../todo'
import { fail, refresh, useStudy } from '../useStudy'
import type { Phase } from '../week'
import { FolderButton } from './FolderButton'
import { HolidayStudy, SemPicker } from './Holiday'
import { NoteView } from './NoteView'

const ROLES: Record<Role, string> = { chapter: '课件', tutorial: 'Tutorial', lab: 'Lab', assignment: '作业', note: '笔记', extra: '其他资料' }
const SECTIONS: Role[] = ['chapter', 'tutorial', 'lab', 'assignment']

interface Props {
  state: AppState
  open: boolean
  phase: Phase
  onAdd: () => void
  onExams: () => void
  onSchool: () => void
}

/** 换到别的页再回来时，仍停在同一门课 */
let lastCourse: number | null = null
let lastNote: number | null = null
/** 正在翻看的旧学期，换到别的页再回来时还在 */
let lastView: Sem | null = null

export function Study({ state, open, phase, onAdd, onExams, onSchool }: Props) {
  const [view, setView] = useState(lastView)
  const [picking, setPicking] = useState(false)
  const show = (s: Sem | null) => {
    lastView = s?.id === state.active ? null : s
    lastCourse = lastNote = null
    setPicking(false)
    setView(lastView)
  }
  if (picking) return <SemPicker onPick={show} onBack={() => setPicking(false)} />
  if (!view && state.active === null) return <HolidayStudy state={state} phase={phase} onView={show} onAdd={onAdd} onExams={onExams} />
  return (
    <div className="grid h-full content-start gap-3.5" style={{ gridTemplateRows: view || (state.fit && !state.school) ? 'auto 1fr' : '1fr' }}>
      {view ? (
        <div className="viewing">
          <span className="line">正在看 {view.label}</span>
          <button className="chip small" onClick={() => setPicking(true)}>换学期</button>
          <button className="chip small" onClick={() => show(null)}>{state.active === null ? '收起' : '回到现在'}</button>
        </div>
      ) : (
        state.fit && !state.school && !state.settings.school_asked && <Fit fit={state.fit} onOpen={onSchool} />
      )}
      <Courses key={view?.id ?? 'now'} state={state} open={open} view={view} onOlder={state.sem || state.next ? () => setPicking(true) : undefined} />
    </div>
  )
}

/** 从旧版本更新上来：现在的文件夹看着就在学校文件夹里，问要不要按学年管理 */
function Fit({ fit, onOpen }: { fit: NonNullable<AppState['fit']>; onOpen: () => void }) {
  return (
    <div className="group ask">
      <p>你的课件在 <b>Year {fit.year} · sem{fit.num}</b>，要按学年管理吗？以后每个新学期会自己换文件夹，现在的已读和笔记都留着。</p>
      <div>
        <button className="chip !px-3" onClick={() => void backend.set('school_asked', '1')}>以后再说</button>
        <button className="chip yes !px-3" onClick={onOpen}>看看</button>
      </div>
    </div>
  )
}

function Courses({ state, open, view, onOlder }: { state: AppState; open: boolean; view: Sem | null; onOlder?: () => void }) {
  const root = (view ?? activeSem(state))?.folder
  const { data, error, load, attempt } = useStudy(root, open, view?.id)
  const [ready, setReady] = useState('')
  const [creating, setCreating] = useState(false)
  const [selected, setSelected] = useState(lastCourse)
  const select = (id: number | null) => {
    lastCourse = id
    setSelected(id)
    setAsked(null)
    showNote(null)
  }
  /** 正在看哪份课件的笔记 */
  const [noting, setNoting] = useState(lastNote)
  const showNote = (id: number | null) => {
    lastNote = id
    setNoting(id)
  }
  /** 刚勾成已读，问要不要写笔记 */
  const [asked, setAsked] = useState<number | null>(null)

  useEffect(() => {
    if (!ready) return
    const t = setTimeout(() => setReady(''), 8000)
    return () => clearTimeout(t)
  }, [ready])

  const course = data?.courses.find((c) => c.id === selected)
  const chapter = course?.items.find((i) => i.id === noting && i.role === 'chapter')
  // 目标写成「课程编号:分类」，分类为空时按文件名分；在看笔记时是「note:课件编号」
  const drop = useFileDrop<string>({
    target: (el) => {
      const work = el?.closest<HTMLElement>('[data-work]')?.dataset.work
      if (work) return `work:${work}`
      if (chapter) return `note:${chapter.id}`
      const role = el?.closest<HTMLElement>('[data-role]')?.dataset.role ?? ''
      if (course) return `${course.id}:${role}`
      const card = el?.closest<HTMLElement>('[data-course]')?.dataset.course
      return card ? `${card}:` : null
    },
    drop: (paths, target, copy) => {
      const [id, role] = target.split(':')
      if (id === 'work') return backend.workDrop(paths, Number(role), copy)
      if (id === 'note') return backend.noteDrop(paths, Number(role), copy)
      return backend.studyDrop(paths, Number(id), (role as Role) || null, copy)
    },
    reload: load,
  })
  const { hover, message } = drop
  const [hoverCourse, hoverRole] = hover?.target.split(':') ?? []

  // 拖着文件在课程卡片上停一下就打开它，可以接着选放到哪一类
  useEffect(() => {
    if (!hoverCourse || hoverCourse === 'work' || course) return
    const t = setTimeout(() => select(Number(hoverCourse)), 800)
    return () => clearTimeout(t)
  }, [hoverCourse, course])

  if (!root) {
    return (
      <div className="grid h-full place-content-center gap-4 px-6 text-center">
        <p className="text-[15px]">选择放课程的文件夹，里面每个子文件夹是一门课</p>
        <FolderButton state={state} setting="study_root" />
      </div>
    )
  }
  if (error && !data) return <p className="warn px-1" role="alert">{error}</p>
  if (!data) return null
  if (creating) {
    return (
      <NewCourse
        onClose={async (name) => {
          setCreating(false)
          if (!name) return
          select((await load())?.courses.find((c) => c.name === name)?.id ?? null)
        }}
      />
    )
  }

  const read = (item: Item, on: boolean) => {
    if (item.role === 'chapter') setAsked(on && !course?.items.some((n) => n.note_of.includes(item.id!)) ? item.id : null)
    setReady(on && course ? readyAfter(course, item).map(taskName).join('、') : '')
    attempt(backend.studyRead(item.id!, on))
  }
  const to = hoverCourse === 'work' ? '提交过的文件里' : chapter ? `${bare(chapter.name)} 的笔记` : [data.courses.find((c) => String(c.id) === hoverCourse)?.name, hoverRole ? ROLES[hoverRole as Role] : '，按文件名分类'].join(hoverRole ? ' 的 ' : '')
  return (
    <div className="drop !gap-4">
      {error && <p className="warn px-1" role="alert">{error}</p>}
      {course && chapter ? (
        <NoteView key={chapter.id} chapter={chapter} files={course.items.filter((i) => !i.typed && i.note_of.includes(chapter.id!))} hover={!!hover} attempt={attempt} reload={load} onBack={() => showNote(null)} />
      ) : course ? (
        <CourseView course={course} settings={state.settings} dragging={!!hover} hoverRole={hoverCourse === 'work' ? undefined : hoverRole} hoverWork={hoverCourse === 'work' ? Number(hoverRole) : null} drop={drop} attempt={attempt} read={read} asked={asked} dismiss={() => setAsked(null)} openNote={(id) => (setAsked(null), showNote(id))} onBack={() => select(null)} />
      ) : (
        <div className="courses">
          {data.courses.map((c) => (
            <Card key={c.id} course={c} hover={hoverCourse === String(c.id)} onOpen={() => select(c.id)} />
          ))}
          {!view && (
            <button className="course course-new" onClick={() => setCreating(true)}>
              <Plus width={18} height={18} />
              新建课程
            </button>
          )}
        </div>
      )}
      {!course && view && !data.courses.length && <p className="empty">这个学期的文件夹里没有课程</p>}
      {!course && !view && onOlder && (
        <button className="chip small justify-self-center" onClick={onOlder}>
          <Calendar width={14} height={14} />
          看以前的学期
        </button>
      )}
      {ready && !hover && !message && <p className="bar" role="status"><span>可以做 {ready} 了，已放进待办</span></p>}
      <DropBar drop={drop} to={to} />
    </div>
  )
}

const progress = (items: Item[]) => `${items.filter((i) => i.read).length}/${items.length}`

function Card({ course, hover, onOpen }: { course: Course; hover: boolean; onOpen: () => void }) {
  const chapters = course.items.filter((i) => i.role === 'chapter')
  const read = chapters.filter((i) => i.read).length
  const has = (role: Role) => course.folders.some(([, r]) => r === role) || course.items.some((i) => i.role === role)
  return (
    <button className="course" data-course={course.id} data-hover={hover || undefined} onClick={onOpen}>
      <b>{course.name}</b>
      <span>
        <span className="dim flex justify-between text-[12px]">
          <span>{chapters.length ? `已读 ${progress(chapters)}` : '还没有课件'}</span>
          <span>{[has('tutorial') && 'Tut', has('lab') && 'Lab'].filter(Boolean).join(' · ')}</span>
        </span>
        <span className="meter block">
          <i style={{ width: `${chapters.length ? (read / chapters.length) * 100 : 0}%` }} />
        </span>
      </span>
    </button>
  )
}

type Attempt = (work: Promise<void>) => void
type Read = (item: Item, on: boolean) => void
/** 可选的错开数，超出范围的现有值也列出来 */
const offsets = (now: number) => [...new Set([-2, -1, 0, 1, 2, 3, now])].sort((a, b) => a - b)

function CourseView(props: { course: Course; settings: Record<string, string>; dragging: boolean; hoverRole?: string; hoverWork: number | null; drop: FileDrop<string>; attempt: Attempt; read: Read; asked: number | null; dismiss: () => void; openNote: (id: number) => void; onBack: () => void }) {
  const { course, settings, dragging, hoverRole, hoverWork, drop, attempt, read, asked, dismiss, openNote, onBack } = props
  const of = (role: Role) => course.items.filter((i) => i.role === role)
  const shown = (role: Role) => role === 'chapter' || course.folders.some(([, r]) => r === role) || of(role).length > 0
  const extra = of('extra')
  const notes = of('note')
  const notesOf = (id: number) => notes.filter((n) => n.note_of.includes(id))
  const noted = of('chapter').filter((c) => notesOf(c.id!).length > 0)
  const others = notes.filter((n) => !noted.some((c) => n.note_of.includes(c.id!)))
  const practices = (['tutorial', 'lab'] as Practice[]).filter((r) => of(r).length > 0)
  return (
    <>
      <div className="crumb !p-0">
        <button className="round small" title="所有课程" onClick={onBack}>
          <Back />
        </button>
        <span className="line text-[16px]">{course.name}</span>
        <button className="chip" onClick={() => attempt(backend.studyReveal(course.path))}>
          <Folder width={16} height={16} />
          打开文件夹
        </button>
      </div>
      {/* 拖着文件时没法滚动列表，所以把每一类都摆在眼前，还没有的文件夹放进去时会建好 */}
      {dragging && (
        <div className="targets">
          {(Object.keys(ROLES) as Role[]).map((role) => (
            <span key={role} data-role={role} data-hover={hoverRole === role || undefined}>{ROLES[role]}</span>
          ))}
        </div>
      )}
      {SECTIONS.filter(shown).map((role) => (
        <section key={role} className="kind" data-role={role} data-hover={hoverRole === role || undefined}>
          <Fold id={`course-${course.id}-${role}`} settings={settings} title={ROLES[role]} count={of(role).length > 0 && (role === 'assignment' ? of(role).length : progress(of(role)))}>
            <Rows items={of(role)} attempt={attempt} read={read} notes={role === 'chapter' ? { has: (id) => notesOf(id).length > 0, open: openNote, asked, dismiss } : undefined} work={role === 'tutorial' || role === 'lab' ? { hover: hoverWork, drop } : undefined} />
          </Fold>
        </section>
      ))}
      {notes.length > 0 && (
        <section className="kind" data-role="note" data-hover={hoverRole === 'note' || undefined}>
          <Fold id={`course-${course.id}-note`} settings={settings} title="我的笔记" count={noted.length > 0 && `${noted.length} 份课件`}>
            {noted.length > 0 && (
              <div className="group">
                {noted.map((c) => {
                  const mine = notesOf(c.id!)
                  const files = mine.filter((n) => !n.typed)
                  const says = [mine.find((n) => n.typed)?.preview, files.length === 1 ? files[0].name : files.length > 0 && `${files.length} 个文件`].filter(Boolean).join(' · ')
                  return (
                    <div key={c.id} className="row read-row">
                      <Note width={18} height={18} />
                      <button className="!block" onClick={() => openNote(c.id!)}>
                        <span className="line">{bare(c.name)}</span>
                        <span className="line dim text-[12px]">{says}</span>
                      </button>
                    </div>
                  )
                })}
              </div>
            )}
            {others.length > 0 && (
              <>
                {noted.length > 0 && <p className="note pb-1.5">没有对应课件的</p>}
                <Rows items={others} attempt={attempt} read={read} />
              </>
            )}
          </Fold>
        </section>
      )}
      {SECTIONS.some((r) => !shown(r)) && (
        <div className="chips">
          {SECTIONS.filter((r) => !shown(r)).map((role) => (
            <button key={role} className="chip" title={`在课程里建 ${ROLES[role]} 文件夹`} onClick={() => attempt(backend.studyAddFolder(course.id, role))}>
              <Plus width={15} height={15} />
              {ROLES[role]}
            </button>
          ))}
        </div>
      )}
      <details className="kind" data-role="extra" data-hover={hoverRole === 'extra' || undefined}>
        <summary>其他资料（{extra.length}）</summary>
        <Rows items={extra} attempt={attempt} read={read} />
      </details>
      {(course.folders.length > 0 || practices.length > 0) && (
        <details>
          <summary>这门课的设置</summary>
          {practices.length > 0 && (
            <>
              <div className="group">
                {practices.map((role) => (
                  <label key={role} className="row">
                    <span>{ROLES[role]} 编号</span>
                    <select value={course.offsets[role]} onChange={(e) => attempt(backend.studyOffset(course.id, role, Number(e.target.value), true))}>
                      {offsets(course.offsets[role]).map((n) => <option key={n} value={n}>{offsetLabel(role, n)}</option>)}
                    </select>
                  </label>
                ))}
              </div>
              <p className="note hint pb-3">待办按这个编号判断读完哪份课件后可以做。</p>
            </>
          )}
          {course.folders.length > 0 && <div className="group">
            {course.folders.map(([name, role]) => (
              <label key={name} className="row">
                <span className="line !flex-1">{name}</span>
                <select value={role} onChange={(e) => attempt(backend.studyFolderRole(course.id, name, e.target.value as Role))}>
                  {(Object.keys(ROLES) as Role[]).map((r) => <option key={r} value={r}>{ROLES[r]}</option>)}
                </select>
              </label>
            ))}
          </div>}
          {course.folders.length > 0 && <p className="note hint">文件夹认错了就在这里改，不会动里面的文件。</p>}
        </details>
      )}
    </>
  )
}

interface Notes {
  has: (id: number) => boolean
  open: (id: number) => void
  asked: number | null
  dismiss: () => void
}

interface Work {
  /** 正拖着文件经过哪一份 */
  hover: number | null
  drop: FileDrop<string>
}

function Rows({ items, attempt, read, notes, work }: { items: Item[]; attempt: Attempt; read: Read; notes?: Notes; work?: Work }) {
  /** 展开着提交记录的那一份 */
  const [shown, setShown] = useState<number | null>(null)
  if (!items.length) return <p className="group dim px-3 py-3 text-[13px]">把文件拖到这里</p>
  // 来自不同的子文件夹时，才写明是哪个
  const many = new Set(items.map((i) => i.folder)).size > 1
  return (
    <div className="group">
      {items.map((i) => {
        const open = () => attempt(i.dir ? backend.studyReveal(i.path) : backend.studyOpen(i.path))
        return (
          <Fragment key={i.path}>
          <div className="row read-row" data-read={i.read || undefined} {...dragSource(() => backend.dragOut(i.path), fail(attempt), refresh(attempt))}>
            {i.id !== null && i.role !== 'note' ? (
              <input
                type="checkbox"
                className="tick"
                checked={i.read}
                title={i.read ? '改回未读' : i.role === 'chapter' ? '标为已读' : '标为已完成'}
                aria-label={`${i.name} ${i.role === 'chapter' ? '已读' : '已完成'}`}
                onChange={(e) => read(i, e.target.checked)}
              />
            ) : i.dir ? (
              <Folder width={18} height={18} />
            ) : (
              <File width={18} height={18} />
            )}
            {/* 键盘按回车时 detail 是 0，直接打开 */}
            <button title={`${i.name}\n双击打开，按住可以拖出去`} onDoubleClick={open} onClick={(e) => e.detail === 0 && open()}>
              <span className="line">{i.name}</span>
              {many && i.folder && <span className="dim max-w-28 truncate text-[12px]">{i.folder}</span>}
            </button>
            {notes && (
              <button className="note-mark" data-has={notes.has(i.id!) || undefined} title={notes.has(i.id!) ? '看笔记' : '加笔记'} aria-label={`${i.name} 的笔记`} onClick={() => notes.open(i.id!)}>
                <Note width={18} height={18} />
              </button>
            )}
            {work && i.id !== null && (
              <button className="chip small" aria-expanded={shown === i.id} title={i.work.length ? '看自己提交过的' : '提交自己做好的文件'} onClick={() => setShown(shown === i.id ? null : i.id)}>
                {i.work.length ? `已交 ${i.work.length}` : '提交'}
              </button>
            )}
          </div>
          {work && shown === i.id && (
            <div className="work" data-work={i.id} data-hover={work.hover === i.id || undefined}>
              <Files items={i.work} attempt={attempt} remove={(path) => attempt(backend.workRemove(i.id!, path))} />
              <Submit id={i.id!} drop={work.drop} />
            </div>
          )}
          {notes && notes.asked === i.id && (
            <div className="ask-note">
              <span>要加一条自己的笔记吗？</span>
              <button className="chip !px-3" onClick={notes.dismiss}>不用</button>
              <button className="chip yes !px-3" onClick={() => notes.open(i.id!)}>写笔记</button>
            </div>
          )}
          </Fragment>
        )
      })}
    </div>
  )
}

function NewCourse({ onClose }: { onClose: (created: string | null) => void }) {
  const [name, setName] = useState('')
  const [tutorial, setTutorial] = useState(true)
  const [lab, setLab] = useState(false)
  const [error, setError] = useState('')
  const create = async () => {
    try {
      await backend.studyCreate(name.trim(), tutorial, lab)
      onClose(name.trim())
    } catch (e) {
      setError(String(e))
    }
  }
  const folders = ['Lectures', tutorial && 'Tutorials', lab && 'Labs', 'Assignments', 'Reference'].filter(Boolean)
  return (
    <form
      className="grid gap-4"
      onSubmit={(e) => {
        e.preventDefault()
        void create()
      }}
    >
      <div className="group">
        <label className="row">
          <span>课程名</span>
          <input className="min-w-0 flex-1" autoFocus value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label className="row">
          <span>有 Tutorial</span>
          <input type="checkbox" className="switch" checked={tutorial} onChange={(e) => setTutorial(e.target.checked)} />
        </label>
        <label className="row">
          <span>有 Lab</span>
          <input type="checkbox" className="switch" checked={lab} onChange={(e) => setLab(e.target.checked)} />
        </label>
      </div>
      <p className="note !pt-0">会建好 {folders.join('、')}。文件夹已经存在时只补上缺的。</p>
      {error && <p className="warn px-1" role="alert">{error}</p>}
      <div className="flex gap-2">
        <button type="button" className="secondary" onClick={() => onClose(null)}>取消</button>
        <button className="primary flex-1">新建</button>
      </div>
    </form>
  )
}

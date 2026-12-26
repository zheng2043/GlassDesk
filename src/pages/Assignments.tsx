import { useCallback, useEffect, useState } from 'react'
import { dueText, names, nextName, timeLeft, urgency } from '../assignments'
import { backend, type AppState, type Area, type Assignment, type Entry, type Homework } from '../backend'
import { DropToast, useFileDrop } from '../drop'
import { Back, File, Folder, Pencil, Plus, Trash } from '../icons'
import { FolderButton } from './FolderButton'

const BLANK: Assignment = { id: null, course: '', name: '', due_date: null, due_time: null, kind: 'individual', note: '', submitted: false }
const KINDS = { individual: 'Individual', group: 'Group' }
const AREAS: Record<Area, string> = { questions: '题目', work: '我的作业' }

/** 换到别的页再回来时，仍停在同一份作业 */
let last: number | null = null

export function Assignments({ state, now, open }: { state: AppState; now: Date; open: boolean }) {
  const all = state.assignments
  const [draft, setDraft] = useState<Assignment | null>(all.length ? null : BLANK)
  const [selected, setSelected] = useState(last)
  const [files, setFiles] = useState<Homework | null>(null)
  const [error, setError] = useState('')
  const [canUndo, setCanUndo] = useState(false)
  const select = (id: number | null) => {
    last = id
    setFiles(null)
    setError('')
    setSelected(id)
  }
  const item = all.find((a) => a.id === selected)
  const id = item?.id ?? null

  const load = useCallback(async () => {
    if (id === null || !state.settings.study_root) return
    try {
      setFiles(await backend.homework(id))
    } catch (e) {
      setError(String(e))
    }
  }, [id, state.settings.study_root])
  useEffect(() => {
    if (!open) return
    void load()
    const t = setInterval(load, 4000)
    return () => clearInterval(t)
  }, [load, open])

  // 目标写成「作业编号:哪一栏」。放在外面的卡片上算题目
  const { hover, message, run } = useFileDrop<string>({
    target: (el) => {
      if (draft) return null
      if (item) {
        const area = el?.closest<HTMLElement>('[data-area]')?.dataset.area
        return area ? `${item.id}:${area}` : null
      }
      const card = el?.closest<HTMLElement>('[data-task]')?.dataset.task
      return card ? `${card}:questions` : null
    },
    drop: async (paths, target, copy) => {
      const [to, area] = target.split(':')
      const said = await backend.homeworkDrop(paths, Number(to), area as Area, copy)
      setCanUndo(true)
      return said
    },
    reload: load,
  })
  const [hoverId, hoverArea] = hover?.target.split(':') ?? []

  // 拖着文件在一份作业上停一下就打开它，可以接着选放到哪一栏
  useEffect(() => {
    if (!hoverId || item) return
    const t = setTimeout(() => select(Number(hoverId)), 800)
    return () => clearTimeout(t)
  }, [hoverId, item])

  const courses = [...new Set([...state.courses, ...[...all, ...state.exams].map((x) => x.course)])]
  if (draft) {
    return (
      <AssignmentForm
        key={draft.id}
        item={draft}
        all={all}
        courses={courses}
        onClose={() => setDraft(null)}
        onDeleted={() => {
          setDraft(null)
          select(null)
        }}
      />
    )
  }

  const label = names(all)
  const toast = (
    <DropToast
      hover={hover}
      to={hover && (item ? '' : `${label.get(Number(hoverId))} 的`) + AREAS[hoverArea as Area]}
      message={message}
      canUndo={canUndo}
      onUndo={() => {
        setCanUndo(false)
        void run(backend.undoDrop())
      }}
    />
  )
  if (item) {
    return (
      <div className="drop !gap-4">
        <Detail
          state={state}
          item={item}
          title={label.get(item.id!)!}
          now={now}
          files={files}
          error={error}
          dragging={!!hover}
          hoverArea={hoverArea}
          attempt={(work) => void work.then(load, (e) => setError(String(e)))}
          onBack={() => select(null)}
          onEdit={() => setDraft(item)}
        />
        {toast}
      </div>
    )
  }

  const pending = all.filter((a) => !a.submitted)
  const list = (items: Assignment[]) => <List items={items} label={label} now={now} hover={hoverId} onOpen={(a) => select(a.id)} />
  const dated = pending.filter((a) => a.due_date)
  const undated = pending.filter((a) => !a.due_date)
  const done = all.filter((a) => a.submitted).reverse()
  return (
    <div className="drop !gap-4">
      <button className="primary" onClick={() => setDraft(BLANK)}>
        <Plus width={18} height={18} />
        添加作业
      </button>
      {dated.length > 0 && list(dated)}
      {undated.length > 0 && (
        <section>
          <h2>待填写截止日期</h2>
          {list(undated)}
        </section>
      )}
      {done.length > 0 && (
        <section className="opacity-60">
          <h2>已提交</h2>
          {list(done)}
        </section>
      )}
      {toast}
    </div>
  )
}

function Submitted({ item, name }: { item: Assignment; name: string }) {
  return (
    <input
      type="checkbox"
      className="tick"
      checked={item.submitted}
      title={item.submitted ? '改回未提交' : '标为已提交'}
      aria-label={`${name} 已提交`}
      onChange={(e) => void backend.submitAssignment(item.id!, e.target.checked)}
    />
  )
}

function List(props: { items: Assignment[]; label: Map<number, string>; now: Date; hover?: string; onOpen: (a: Assignment) => void }) {
  return (
    <div className="group">
      {props.items.map((a) => {
        const name = props.label.get(a.id!)!
        return (
          <div key={a.id} className="row task" data-task={a.id} data-hover={props.hover === String(a.id) || undefined} data-urgent={urgency(a, props.now) ?? undefined}>
            <Submitted item={a} name={name} />
            <button className="flex min-w-0 flex-1 items-center gap-3 text-left" title={a.note || undefined} onClick={() => props.onOpen(a)}>
              <span className="min-w-0 flex-1">
                <span className="line">{name}</span>
                <span className="line dim text-[12px]">{[dueText(a), a.name && a.course].filter(Boolean).join(' · ') || '还没填截止日期'}</span>
              </span>
              <span className="tag" data-kind={a.kind}>{KINDS[a.kind]}</span>
              {!a.submitted && a.due_date && <span className="task-left">{timeLeft(a, props.now)}</span>}
            </button>
          </div>
        )
      })}
    </div>
  )
}

/** 一份作业：上面是题目，下面是自己写的。 */
function Detail(props: {
  state: AppState
  item: Assignment
  title: string
  now: Date
  files: Homework | null
  error: string
  dragging: boolean
  hoverArea?: string
  attempt: (work: Promise<void>) => void
  onBack: () => void
  onEdit: () => void
}) {
  const { state, item, title, now, files, error, dragging, hoverArea, attempt } = props
  const root = state.settings.study_root
  const known = state.courses.some((c) => c.toLowerCase() === item.course.toLowerCase())
  const ready = root && (known || (files && files.questions.length + files.work.length > 0))
  return (
    <>
      <div className="crumb !p-0">
        <button className="round small" title="所有作业" onClick={props.onBack}>
          <Back />
        </button>
        <span className="line text-[16px]">{title}</span>
        <button className="round small" title="修改" onClick={props.onEdit}>
          <Pencil />
        </button>
        {ready && (
          <button className="round small" title="打开文件夹" onClick={() => attempt(backend.homeworkReveal(item.id!))}>
            <Folder />
          </button>
        )}
      </div>
      <div className="group">
        <div className="row task" data-urgent={urgency(item, now) ?? undefined}>
          <Submitted item={item} name={title} />
          <span className="min-w-0 flex-1">
            <span className="line">{item.course}</span>
            <span className="line dim text-[12px]">{dueText(item) || '还没填截止日期'}</span>
          </span>
          <span className="tag" data-kind={item.kind}>{KINDS[item.kind]}</span>
          {!item.submitted && item.due_date && <span className="task-left">{timeLeft(item, now)}</span>}
        </div>
        {item.note && <p className="row dim whitespace-pre-wrap text-[13px]">{item.note}</p>}
      </div>
      {error && <p className="warn px-1" role="alert">{error}</p>}
      {!root ? (
        <div className="grid justify-items-center gap-3 py-3 text-center">
          <p>选好学习文件夹，就能把题目和作业放进来</p>
          <FolderButton state={state} setting="study_root" />
        </div>
      ) : !ready ? (
        <div className="grid justify-items-center gap-3 py-3 text-center">
          <p>学习文件夹里还没有「{item.course}」这门课，建好后才能放文件</p>
          <button className="chip" onClick={() => attempt(backend.studyCreate(item.course, false, false))}>
            <Plus width={15} height={15} />
            新建这门课
          </button>
        </div>
      ) : (
        <>
          {dragging && (
            <div className="targets !grid-cols-2">
              {(Object.keys(AREAS) as Area[]).map((area) => (
                <span key={area} data-area={area} data-hover={hoverArea === area || undefined}>{AREAS[area]}</span>
              ))}
            </div>
          )}
          {(Object.keys(AREAS) as Area[]).map((area) => (
            <section key={area} className="kind" data-area={area} data-hover={hoverArea === area || undefined}>
              <h2>{AREAS[area]}</h2>
              <Files items={files?.[area] ?? []} empty={area === 'questions' ? '把题目的 PDF 拖到这里' : '把你写的作业拖到这里'} attempt={attempt} />
            </section>
          ))}
        </>
      )}
    </>
  )
}

function Files({ items, empty, attempt }: { items: Entry[]; empty: string; attempt: (work: Promise<void>) => void }) {
  if (!items.length) return <p className="group dim px-3 py-5 text-center text-[13px]">{empty}</p>
  return (
    <div className="group">
      {items.map((i) => {
        const open = () => attempt(i.dir ? backend.studyReveal(i.path) : backend.studyOpen(i.path))
        return (
          <div key={i.path} className="row read-row">
            {i.dir ? <Folder width={18} height={18} /> : <File width={18} height={18} />}
            <button title={`${i.name}\n双击打开`} onDoubleClick={open} onClick={(e) => e.detail === 0 && open()}>
              <span className="line">{i.name}</span>
            </button>
          </div>
        )
      })}
    </div>
  )
}

function AssignmentForm(props: { item: Assignment; all: Assignment[]; courses: string[]; onClose: () => void; onDeleted: () => void }) {
  const { item, all, courses, onClose, onDeleted } = props
  const [a, setA] = useState(item)
  const [error, setError] = useState('')
  const set = (change: Partial<Assignment>) => setA({ ...a, ...change })
  const suggested = nextName(all, a.course)
  const save = async () => {
    if (!a.course.trim()) return setError('请填写课程')
    try {
      await backend.saveAssignment({ ...a, name: a.name.trim() || suggested })
      onClose()
    } catch (x) {
      setError(String(x))
    }
  }
  const remove = async () => {
    await backend.deleteAssignment(item.id!)
    onDeleted()
  }
  return (
    <form
      className="grid gap-4"
      onSubmit={(e) => {
        e.preventDefault()
        void save()
      }}
    >
      <div className="group">
        <div className="row" role="radiogroup" aria-label="类型">
          <div className="segmented w-full">
            {(['individual', 'group'] as const).map((k) => (
              <button type="button" key={k} role="radio" className="flex-1" aria-checked={k === a.kind} onClick={() => set({ kind: k })}>
                {KINDS[k]}
              </button>
            ))}
          </div>
        </div>
        <label className="row">
          <span>课程</span>
          <input className="min-w-0 flex-1" list="courses" autoFocus={!item.id} value={a.course} onChange={(e) => set({ course: e.target.value })} />
          <datalist id="courses">{courses.map((c) => <option key={c} value={c} />)}</datalist>
        </label>
        <label className="row">
          <span>名字</span>
          <input className="min-w-0 flex-1" placeholder={suggested} value={a.name} onChange={(e) => set({ name: e.target.value })} />
        </label>
        <label className="row">
          <span>截止日期</span>
          <input type="date" max="2100-01-01" value={a.due_date ?? ''} onChange={(e) => set({ due_date: e.target.value || null })} />
        </label>
        <label className="row">
          <span>时间</span>
          <input type="time" value={a.due_time ?? ''} onChange={(e) => set({ due_time: e.target.value || null })} />
        </label>
        <label className="row">
          <span>备注</span>
          <input className="min-w-0 flex-1" value={a.note} onChange={(e) => set({ note: e.target.value })} />
        </label>
      </div>
      <p className="note !pt-0">不填时间就算当天 23:59 截止。{item.id !== null && '删除只删记录，里面的文件会留着。'}</p>
      {error && <p className="warn px-1" role="alert">{error}</p>}
      <div className="flex gap-2">
        {item.id !== null && (
          <button type="button" className="secondary !flex-none" title="删除这份作业的记录，文件夹会留着" onClick={remove}>
            <Trash width={18} height={18} />
          </button>
        )}
        <button type="button" className="secondary" onClick={onClose}>取消</button>
        <button className="primary flex-1">保存</button>
      </div>
    </form>
  )
}

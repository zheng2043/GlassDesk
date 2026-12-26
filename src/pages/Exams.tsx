import { useState } from 'react'
import { backend, type Exam, type ExamKind } from '../backend'
import { countdown, isOver, KINDS, when } from '../exams'
import { Plus, Trash } from '../icons'

const BLANK: Exam = { id: null, course: '', kind: 'quiz', date: '', time: null, location: '', note: '' }

export function Exams({ exams, known, now }: { exams: Exam[]; known: string[]; now: Date }) {
  const [draft, setDraft] = useState<Exam | null>(exams.length ? null : BLANK)
  const courses = [...new Set([...known, ...exams.map((e) => e.course)])]
  const ahead = exams.filter((e) => !isOver(e, now))
  const past = exams.filter((e) => isOver(e, now)).reverse()

  if (draft) return <ExamForm key={draft.id} exam={draft} courses={courses} onClose={() => setDraft(null)} />
  return (
    <div className="grid gap-4">
      <button className="primary" onClick={() => setDraft(BLANK)}>
        <Plus width={18} height={18} />
        添加考试
      </button>
      {ahead.length > 0 && <List exams={ahead} now={now} onEdit={setDraft} />}
      {past.length > 0 && (
        <section className="opacity-60">
          <h2>已结束</h2>
          <List exams={past} now={now} onEdit={setDraft} />
        </section>
      )}
    </div>
  )
}

function List({ exams, now, onEdit }: { exams: Exam[]; now: Date; onEdit: (e: Exam) => void }) {
  return (
    <div className="group">
      {exams.map((e) => (
        <button key={e.id} className="row exam" title={e.note || undefined} onClick={() => onEdit(e)}>
          <b className="exam-tag" data-exam={e.kind}>{KINDS[e.kind]}</b>
          <span className="min-w-0 flex-1 text-left">
            <span className="line">{e.course}</span>
            <span className="line dim text-[12px]">{when(e)}</span>
          </span>
          {!isOver(e, now) && <span className="exam-left">{countdown(e, now)}</span>}
        </button>
      ))}
    </div>
  )
}

function ExamForm({ exam, courses, onClose }: { exam: Exam; courses: string[]; onClose: () => void }) {
  const [e, setE] = useState(exam)
  const [error, setError] = useState('')
  const set = (change: Partial<Exam>) => setE({ ...e, ...change })
  const save = async () => {
    if (!e.course.trim()) return setError('请填写课程')
    if (!e.date) return setError('请选择日期')
    try {
      await backend.saveExam(e)
      onClose()
    } catch (x) {
      setError(String(x))
    }
  }
  const remove = async () => {
    await backend.deleteExam(exam.id!)
    onClose()
  }
  return (
    <form
      className="grid gap-4"
      onSubmit={(ev) => {
        ev.preventDefault()
        void save()
      }}
    >
      <div className="group">
        <div className="row" role="radiogroup" aria-label="类型">
          <div className="segmented w-full">
            {(Object.keys(KINDS) as ExamKind[]).map((k) => (
              <button type="button" key={k} role="radio" className="flex-1" aria-checked={k === e.kind} onClick={() => set({ kind: k })}>
                {KINDS[k]}
              </button>
            ))}
          </div>
        </div>
        <label className="row">
          <span>课程</span>
          <input className="min-w-0 flex-1" list="courses" autoFocus={!exam.id} value={e.course} onChange={(ev) => set({ course: ev.target.value })} />
          <datalist id="courses">{courses.map((c) => <option key={c} value={c} />)}</datalist>
        </label>
        <label className="row">
          <span>日期</span>
          <input type="date" max="2100-01-01" value={e.date} onChange={(ev) => set({ date: ev.target.value })} />
        </label>
        <label className="row">
          <span>时间</span>
          <input type="time" value={e.time ?? ''} onChange={(ev) => set({ time: ev.target.value || null })} />
        </label>
        <label className="row">
          <span>地点</span>
          <input className="min-w-0 flex-1" value={e.location} onChange={(ev) => set({ location: ev.target.value })} />
        </label>
        <label className="row">
          <span>备注</span>
          <input className="min-w-0 flex-1" value={e.note} onChange={(ev) => set({ note: ev.target.value })} />
        </label>
      </div>
      {error && <p className="warn px-1" role="alert">{error}</p>}
      <div className="flex gap-2">
        {exam.id !== null && (
          <button type="button" className="secondary danger !flex-none" title="删除这场考试" onClick={remove}>
            <Trash width={18} height={18} />
          </button>
        )}
        <button type="button" className="secondary" onClick={onClose}>取消</button>
        <button className="primary flex-1">保存</button>
      </div>
    </form>
  )
}

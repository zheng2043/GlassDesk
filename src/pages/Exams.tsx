import { useState } from 'react'
import { backend, type Exam, type ExamKind, type Memo } from '../backend'
import { countdown, isOver, KINDS, when } from '../exams'
import { Bell, Plus, Trash } from '../icons'
import { isPast, upcoming } from '../memos'
import { BLANK_MEMO, MemoForm, MemoList } from './Memos'

const BLANK: Exam = { id: null, course: '', kind: 'quiz', date: '', time: null, location: '', note: '' }

/** 考试和其他提醒。`holiday`：假期里没有考试，先列其他提醒 */
export function Exams({ exams, memos, known, now, holiday }: { exams: Exam[]; memos: Memo[]; known: string[]; now: Date; holiday: boolean }) {
  const [draft, setDraft] = useState<Exam | null>(null)
  const [memo, setMemo] = useState<Memo | null>(null)
  const courses = [...new Set([...known, ...exams.map((e) => e.course)])]
  const ahead = exams.filter((e) => !isOver(e, now))
  const past = exams.filter((e) => isOver(e, now)).reverse()

  if (draft) return <ExamForm key={draft.id} exam={draft} courses={courses} onClose={() => setDraft(null)} />
  if (memo) return <MemoForm key={memo.id} memo={memo} onClose={() => setMemo(null)} />
  const [coming, gone] = [upcoming(memos, now), memos.filter((m) => isPast(m, now)).reverse()]
  const others = coming.length > 0 && (
    <section>
      <h2>其他提醒</h2>
      <MemoList memos={coming} now={now} onEdit={setMemo} />
    </section>
  )
  return (
    <div className="grid gap-4">
      <div className="flex gap-2">
        <button className="primary flex-1" onClick={() => setDraft(BLANK)}>
          <Plus width={18} height={18} />
          添加考试
        </button>
        <button className="primary flex-1" onClick={() => setMemo(BLANK_MEMO)}>
          <Bell width={18} height={18} />
          其他提醒
        </button>
      </div>
      {holiday && others}
      {ahead.length > 0 && (
        <section>
          {coming.length > 0 && <h2>考试</h2>}
          <List exams={ahead} now={now} onEdit={setDraft} />
        </section>
      )}
      {!holiday && others}
      {past.length + gone.length > 0 && (
        <section className="grid gap-2 opacity-60">
          <h2 className="!pb-0">已结束</h2>
          {gone.length > 0 && <MemoList memos={gone} now={now} onEdit={setMemo} />}
          {past.length > 0 && <List exams={past} now={now} onEdit={setDraft} />}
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

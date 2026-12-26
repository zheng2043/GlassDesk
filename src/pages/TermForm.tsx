import { useState } from 'react'
import { backend, type Break, type Term } from '../backend'
import { Plus, Trash } from '../icons'

const BLANK: Term = { start_date: '', end_date: '', breaks: [] }

export function TermForm({ term }: { term: Term | null }) {
  const [draft, setDraft] = useState<Term>(term ?? BLANK)
  const [error, setError] = useState('')

  const complete = (t: Term) =>
    t.start_date && t.end_date && t.breaks.every((b) => b.label.trim() && b.start_date && b.end_date)

  const update = (next: Term) => {
    setDraft(next)
    setError('')
    if (!next.start_date && !next.end_date && !next.breaks.length) return void backend.saveTerm(null)
    // 填到一半先不存，填完整了再存
    if (complete(next)) backend.saveTerm(next).catch((e) => setError(String(e)))
  }
  const setBreak = (i: number, change: Partial<Break>) =>
    update({ ...draft, breaks: draft.breaks.map((b, j) => (i === j ? { ...b, ...change } : b)) })

  return (
    <>
      <label className="row">
        <span>开学日期</span>
        <input type="date" value={draft.start_date} max="2100-01-01" onChange={(e) => update({ ...draft, start_date: e.target.value })} />
      </label>
      <label className="row">
        <span>结束日期</span>
        <input type="date" value={draft.end_date} max="2100-01-01" onChange={(e) => update({ ...draft, end_date: e.target.value })} />
      </label>
      {draft.breaks.map((b, i) => (
        <div className="row flex-col !items-stretch" key={i}>
          <div className="flex items-center gap-2">
            <input className="min-w-0 flex-1 !text-left" aria-label="假期名称" placeholder="假期名称，如 Recess Week" value={b.label} onChange={(e) => setBreak(i, { label: e.target.value })} />
            <button className="round small danger" title="删除这个假期" onClick={() => update({ ...draft, breaks: draft.breaks.filter((_, j) => j !== i) })}>
              <Trash width={16} height={16} />
            </button>
          </div>
          <div className="flex items-center gap-2">
            <input className="min-w-0 flex-1" type="date" aria-label="假期开始" min={draft.start_date} max={draft.end_date} value={b.start_date} onChange={(e) => setBreak(i, { start_date: e.target.value })} />
            <span className="dim">至</span>
            <input className="min-w-0 flex-1" type="date" aria-label="假期结束" min={b.start_date || draft.start_date} max={draft.end_date} value={b.end_date} onChange={(e) => setBreak(i, { end_date: e.target.value })} />
          </div>
          <label className="flex items-center justify-between">
            <span className="dim">这一周也算进 Week 数</span>
            <input type="checkbox" className="switch" checked={b.counts_as_week} onChange={(e) => setBreak(i, { counts_as_week: e.target.checked })} />
          </label>
        </div>
      ))}
      {draft.start_date && draft.end_date && (
        <div className="row">
        <button className="chip" onClick={() => setDraft({ ...draft, breaks: [...draft.breaks, { label: '', start_date: '', end_date: '', counts_as_week: false }] })}>
          <Plus width={15} height={15} />
          添加假期周
        </button>
        </div>
      )}
      {error && <p className="row warn" role="alert">{error}</p>}
    </>
  )
}

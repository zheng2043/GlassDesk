import { useState } from 'react'
import { backend, type Memo } from '../backend'
import { Bell, Trash } from '../icons'
import { isPast, memoLeft, memoWhen } from '../memos'

export const BLANK_MEMO: Memo = { id: null, title: '', date: '', time: null }

export function MemoList({ memos, now, onEdit }: { memos: Memo[]; now: Date; onEdit: (m: Memo) => void }) {
  return (
    <div className="group">
      {memos.map((m) => (
        <button key={m.id} className="row exam" title="点击修改" onClick={() => onEdit(m)}>
          <span className="memo-tag"><Bell width={16} height={16} /></span>
          <span className="min-w-0 flex-1 text-left">
            <span className="line">{m.title}</span>
            <span className="line dim text-[12px]">{memoWhen(m)}</span>
          </span>
          {!isPast(m, now) && <span className="exam-left">{memoLeft(m, now)}</span>}
        </button>
      ))}
    </div>
  )
}

export function MemoForm({ memo, onClose }: { memo: Memo; onClose: () => void }) {
  const [m, setM] = useState(memo)
  const [error, setError] = useState('')
  const save = async () => {
    if (!m.title.trim()) return setError('写一下要提醒什么')
    if (!m.date) return setError('请选择日期')
    try {
      await backend.saveMemo(m)
      onClose()
    } catch (e) {
      setError(String(e))
    }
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
        <label className="row">
          <span>提醒</span>
          <input className="min-w-0 flex-1" autoFocus={!memo.id} placeholder="如 交学费" value={m.title} onChange={(e) => setM({ ...m, title: e.target.value })} />
        </label>
        <label className="row">
          <span>日期</span>
          <input type="date" max="2100-01-01" value={m.date} onChange={(e) => setM({ ...m, date: e.target.value })} />
        </label>
        <label className="row">
          <span>时间</span>
          <input type="time" value={m.time ?? ''} onChange={(e) => setM({ ...m, time: e.target.value || null })} />
        </label>
      </div>
      <p className="note hint !pt-0">时间可以不填。到期前会显示在考试提醒上面，过了就自己消失。</p>
      {error && <p className="warn px-1" role="alert">{error}</p>}
      <div className="flex gap-2">
        {memo.id !== null && (
          <button type="button" className="secondary danger !flex-none" title="删除这条提醒" onClick={() => void backend.deleteMemo(memo.id!).then(onClose, (e) => setError(String(e)))}>
            <Trash width={18} height={18} />
          </button>
        )}
        <button type="button" className="secondary" onClick={onClose}>取消</button>
        <button className="primary flex-1">保存</button>
      </div>
    </form>
  )
}

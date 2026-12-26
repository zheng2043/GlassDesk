import { useEffect, useState } from 'react'
import { backend, type AppState, type Sem } from '../backend'
import { Back, Calendar, Plus } from '../icons'
import { shortDay, type Phase } from '../week'

/** 假期里的学习页：不指向任何文件夹，可以翻以前学期的课件 */
export function HolidayStudy({ state, phase, onView, onAdd, onExams }: { state: AppState; phase: Phase; onView: (s: Sem) => void; onAdd: () => void; onExams: () => void }) {
  const [picking, setPicking] = useState(false)
  if (picking) return <SemPicker onPick={onView} onBack={() => setPicking(false)} />
  const last = state.sem
  const over = phase.kind === 'over'
  const until = phase.kind === 'holiday' ? phase.until : null
  const examsLeft = !over && last?.dates?.exam && Date.now() < Date.parse(`${last.dates.exam[1]}T23:59:59`)
  return (
    <div className="holiday">
      <h3>{over ? '新学期准备好了吗' : '好好休息'}</h3>
      <p>
        {over ? '添加新学期后，课程、待办和作业就会换成新的。' : until ? `假期到 ${shortDay(until)}。课程先收起来了，想看可以翻以前的。` : '课程先收起来了，想看可以翻以前的。'}
      </p>
      <div className="grid w-full gap-2.5">
        {last?.folder && (
          <button className="secondary" onClick={() => onView(last)}>
            <Calendar width={18} height={18} />
            上个学期　{last.label}
          </button>
        )}
        <button className="secondary" onClick={() => setPicking(true)}>选以前的学期</button>
        {!over && !state.next && (
          <button className="secondary" onClick={onAdd}>
            <Plus width={17} height={17} />
            提前添加新学期
          </button>
        )}
      </div>
      {examsLeft && <button className="inline dim text-[12.5px]" onClick={onExams}>还有考试没填？加进来就会换回考试周</button>}
    </div>
  )
}

export function SemPicker({ onPick, onBack }: { onPick: (s: Sem) => void; onBack: () => void }) {
  const [list, setList] = useState<Sem[] | null>(null)
  const [error, setError] = useState('')
  useEffect(() => void backend.semList().then(setList, (e) => setError(String(e))), [])
  const years = [...new Set(list?.map((s) => s.year))]
  return (
    <div className="grid gap-4">
      <button className="crumb" onClick={onBack}>
        <Back width={18} height={18} />
        <span className="line">看哪个学期</span>
      </button>
      {error && <p className="warn px-1" role="alert">{error}</p>}
      {list?.length === 0 && <p className="group dim px-3 py-3 text-[13px]">还没有别的学期</p>}
      {years.map((y) => (
        <section key={y}>
          <h2>{y === null ? '其他文件夹' : `Year ${y}`}</h2>
          <div className="chips">
            {list!.filter((s) => s.year === y).map((s) => (
              <button key={s.id} className="chip sem" title={s.folder ?? ''} onClick={() => onPick(s)}>{s.num ? `sem${s.num}` : s.label}</button>
            ))}
          </div>
        </section>
      ))}
    </div>
  )
}

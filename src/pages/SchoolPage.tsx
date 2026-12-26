import { useState } from 'react'
import { backend, type AppState, type Dates, type Plan } from '../backend'
import { Back } from '../icons'
import { activeSem } from '../school'
import { BLANK_PLAN, PlanForm } from './PlanForm'
import { SchoolForm } from './SchoolForm'

/** 设置里改学校文件夹，或从旧版本更新后第一次按学年管理。后一种接着确认这个学期几周 */
export function SchoolPage({ state, onDone }: { state: AppState; onDone: () => void }) {
  const [planning, setPlanning] = useState(false)
  const [first] = useState(!state.school)
  const sem = activeSem(state) ?? state.sem
  const at = sem?.year && sem.num ? { year: sem.year, num: sem.num } : state.fit
  const [draft, setDraft] = useState<{ plan: Plan; dates: Dates | null } | null>(null)
  const [error, setError] = useState('')
  const later = () => void backend.set('school_asked', '1').then(onDone)
  const saved = () => (first && !sem?.plan?.weeks && !sem?.plan?.teach_to ? setPlanning(true) : onDone())
  return (
    <div className="grid gap-3">
      <button className="crumb" onClick={onDone}>
        <Back width={18} height={18} />
        <span className="line">{planning ? '这个学期怎么排' : '学校文件夹'}</span>
      </button>
      {planning && sem ? (
        <>
          <PlanForm plan={sem.plan ?? BLANK_PLAN} onChange={(plan, dates) => setDraft({ plan, dates })} />
          {error && <p className="warn px-1" role="alert">{error}</p>}
          <div className="flex gap-2">
            <button className="secondary !flex-none" onClick={onDone}>以后再说</button>
            <button className="primary flex-1" disabled={!draft?.dates} onClick={() => void backend.semSave(sem.id, draft!.plan).then(onDone, (e) => setError(String(e)))}>保存</button>
          </div>
        </>
      ) : (
        <SchoolForm initial={state.school ?? (state.fit && { root: state.fit.root, sems: [] })} at={at} current={sem?.folder} onSaved={saved} onCancel={first && state.fit ? later : undefined} />
      )}
    </div>
  )
}

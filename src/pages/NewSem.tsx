import { useState } from 'react'
import { backend, type AppState, type Dates, type Plan } from '../backend'
import { Back, Folder } from '../icons'
import { nextSem } from '../school'
import { BLANK_PLAN, PlanForm } from './PlanForm'

const DAY = 86_400_000
const iso = (ms: number) => new Date(ms).toISOString().slice(0, 10)
/** 假期结束后的第一个周一 */
function mondayAfter(date: string): string {
  const t = Date.parse(date) + DAY
  return iso(t + ((8 - (new Date(t).getUTCDay() || 7)) % 7) * DAY)
}

export function NewSem({ state, onDone, onBack }: { state: AppState; onDone: () => void; onBack: () => void }) {
  const { school, sem } = state
  const [at, setAt] = useState(school && nextSem(school, sem))
  const [folder, setFolder] = useState('')
  const until = sem?.dates?.holiday[1]
  const [plan, setPlan] = useState<Plan>({ ...BLANK_PLAN, start_date: until ? mondayAfter(until) : '' })
  const [dates, setDates] = useState<Dates | null>(null)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  const save = async () => {
    setBusy(true)
    try {
      await backend.semAdd(at ?? { folder }, plan)
      onDone()
    } catch (e) {
      setError(String(e))
      setBusy(false)
    }
  }
  const addYear = async () => {
    await backend.schoolSave(school!.root, [...school!.sems, school!.sems[school!.sems.length - 1]], sem!.year!, sem!.num!)
    setAt({ year: school!.sems.length + 1, num: 1 })
  }

  const head = (
    <button className="crumb" onClick={onBack}>
      <Back width={18} height={18} />
      <span className="line">添加新学期</span>
    </button>
  )
  if (school && !at) {
    return (
      <div className="grid gap-4">
        {head}
        <div className="holiday">
          <h3>{school.sems.length} 年都读完了，辛苦了</h3>
          <p>Year {sem?.year} · sem{sem?.num} 是最后一个学期。还要继续读的话，再加一年就好。</p>
          <button className="secondary !flex-none" onClick={() => void addYear().catch((e) => setError(String(e)))}>加一年</button>
          {error && <p className="warn" role="alert">{error}</p>}
        </div>
      </div>
    )
  }
  return (
    <div className="grid gap-3">
      {head}
      {school && at ? (
        <div className="group">
          <div className="row">
            <span>学期</span>
            <span className="flex gap-2">
              <select aria-label="第几年" value={at.year} onChange={(e) => setAt({ year: Number(e.target.value), num: 1 })}>
                {school.sems.map((_, i) => <option key={i} value={i + 1}>Year {i + 1}</option>)}
              </select>
              <select aria-label="第几个学期" value={at.num} onChange={(e) => setAt({ ...at, num: Number(e.target.value) })}>
                {Array.from({ length: school.sems[at.year - 1] }, (_, i) => <option key={i} value={i + 1}>sem{i + 1}</option>)}
              </select>
            </span>
          </div>
        </div>
      ) : (
        <div className="group">
          <div className="row">
            <span>课程文件夹</span>
            <button type="button" className="folder" title={folder} onClick={async () => setFolder((await backend.pickFolder('选择新学期的课程文件夹')) ?? folder)}>
              <Folder width={18} height={18} />
              <span>{folder || '选择文件夹'}</span>
            </button>
          </div>
        </div>
      )}
      <PlanForm plan={plan} onChange={(p, d) => (setPlan(p), setDates(d), setError(''))} />
      {error && <p className="warn px-1" role="alert">{error}</p>}
      <button className="primary" disabled={!dates || busy || (!at && !folder)} onClick={save}>
        {at ? `添加 Year ${at.year} · sem${at.num}` : '添加新学期'}
      </button>
      <p className="note hint !pt-0 text-center">以前的课件、已读和笔记都留着，随时能看。</p>
    </div>
  )
}

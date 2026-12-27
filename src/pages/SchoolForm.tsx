import { useEffect, useState } from 'react'
import { backend, type SchoolYear } from '../backend'
import { Folder } from '../icons'
import { grouped, guessSems, MAX_SEMS, MAX_YEARS, resize } from '../school'
import { Stepper } from '../Stepper'

export interface SchoolDraft {
  root: string
  sems: number[]
  year: number
  num: number
}

const name = (path: string) => path.split(/[\\/]/).filter(Boolean).pop() ?? path

/**
 * 学校文件夹：里面按学年和学期分。填读几年、每年几个学期，缺的文件夹会建好，已有的一概不动。
 * `at` 是从现在的学习文件夹认出来的位置，先替用户填上。
 */
export function SchoolForm({ initial, at, current, made, action = '确定', onSaved, onCancel, cancel = '以后再说' }: {
  initial: { root: string; sems: number[] } | null
  at: { year: number; num: number } | null
  /** 现在的学习文件夹。不在选的学校文件夹里时，说清楚里面的课件不会跟着搬 */
  current?: string | null
  /** 学校文件夹刚帮用户建好，不用再选 */
  made?: boolean
  action?: string
  onSaved: () => void
  onCancel?: () => void
  cancel?: string
}) {
  const [root, setRoot] = useState(initial?.root ?? '')
  const [found, setFound] = useState<SchoolYear[]>([])
  const [sems, setSems] = useState<number[]>(initial?.sems ?? [])
  const [same, setSame] = useState(new Set(initial?.sems).size < 2)
  /** 还没说是不是新生时为空 */
  const [now, setNow] = useState(at)
  const [fresh, setFresh] = useState<boolean | null>(at ? false : null)
  const [missing, setMissing] = useState<string[]>([])
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)

  const scan = (path: string, keep: number[]) =>
    void backend.schoolScan(path).then(
      (years) => {
        setFound(years)
        setSems(keep.length ? keep : guessSems(years, at))
        setError('')
      },
      (e) => setError(String(e)),
    )
  useEffect(() => {
    if (root) scan(root, sems)
  }, [])
  useEffect(() => {
    if (!root || !sems.length) return
    let live = true
    void backend.schoolMissing(root, sems).then((m) => live && setMissing(m), (e) => live && setError(String(e)))
    return () => void (live = false)
  }, [root, sems])

  const pick = async () => {
    const chosen = await backend.pickFolder('选择学校文件夹')
    if (!chosen) return
    setRoot(chosen)
    setNow(null)
    setFresh(null)
    scan(chosen, [])
  }
  const place = fresh ? { year: 1, num: 1 } : now
  const save = async () => {
    if (!place) return
    setBusy(true)
    try {
      await backend.schoolSave(root, sems, place.year, place.num)
      onSaved()
    } catch (e) {
      setError(String(e))
      setBusy(false)
    }
  }
  const years = sems.length
  const outside = !!root && !!current && !`${current}\\`.toLowerCase().startsWith(`${root.replace(/[\\/]+$/, '')}\\`.toLowerCase())
  return (
    <div className="grid gap-3">
      {!made && <div>
        <div className="group">
          <div className="row">
            <span>学校文件夹</span>
            <button type="button" className="folder" title={root} onClick={pick}>
              <Folder width={18} height={18} />
              <span>{root ? name(root) : '选择文件夹'}</span>
            </button>
          </div>
        </div>
        <p className="note">
          {!root
            ? '选放学校课件的那个文件夹，里面再分学年和学期。'
            : found.length
              ? `已经有 ${found.map((y) => y.name + (y.sems.length ? `（${y.sems.map((s) => s.name).join('、')}）` : '')).join('、')}，会直接用，不改名也不移动。`
              : '里面还没有学年文件夹，下面填好就帮你建。'}
        </p>
      </div>}
      {root && years > 0 && (
        <>
          <div className="group">
            <div className="row">
              <span>要读几年</span>
              <Stepper label="读几年" value={years} min={Math.max(1, ...found.map((y) => y.n))} max={MAX_YEARS} unit="年" onChange={(n) => setSems(resize(sems, n))} />
            </div>
            <div className="row">
              <span>{same ? '每年几个 sem' : '每年不一样'}</span>
              {same ? (
                <span className="flex items-center gap-2">
                  <button type="button" className="chip small" onClick={() => setSame(false)}>每年不同</button>
                  <Stepper label="每年几个 sem" value={sems[0]} min={1} max={MAX_SEMS} onChange={(n) => setSems(sems.map(() => n))} />
                </span>
              ) : (
                <button type="button" className="chip small" onClick={() => (setSame(true), setSems(sems.map(() => sems[0])))}>都一样</button>
              )}
            </div>
            {!same && (
              <div className="row year-grid">
                {sems.map((n, i) => (
                  <span key={i} className="flex items-center justify-between">
                    <span className="dim text-[13px]">Year {i + 1}</span>
                    <Stepper label={`Year ${i + 1} 有几个 sem`} value={n} min={1} max={MAX_SEMS} onChange={(v) => setSems(sems.map((x, j) => (j === i ? v : x)))} />
                  </span>
                ))}
              </div>
            )}
          </div>
          <div className="group">
            <div className="row" role="radiogroup" aria-label="现在读到哪里">
              <div className="segmented w-full">
                <button type="button" role="radio" className="flex-1" aria-checked={fresh === true} onClick={() => setFresh(true)}>我是新生</button>
                <button type="button" role="radio" className="flex-1" aria-checked={fresh === false} onClick={() => (setFresh(false), setNow(now ?? at))}>已经在读</button>
              </div>
            </div>
            {fresh === false && (
              <>
                <Pick label="Year" count={years} value={now?.year ?? null} onPick={(year) => setNow({ year, num: Math.min(now?.num ?? 0, sems[year - 1]) })} />
                <Pick label="sem" count={sems[(now?.year ?? 1) - 1]} value={now?.num || null} onPick={(num) => setNow({ year: now?.year ?? 1, num })} />
              </>
            )}
          </div>
          {missing.length > 0 && (
            <div className="group new-folders">
              <b>会新建 {missing.length} 个文件夹</b>
              <span>{grouped(missing).join('　')}</span>
            </div>
          )}
        </>
      )}
      {outside && <p className="note !pt-0">现在的课程在「{name(current!)}」里，不会自动搬过去。想接着用，把里面的课程文件夹搬进这个学期就行，已读和笔记都认得。</p>}
      {error && <p className="warn px-1" role="alert">{error}</p>}
      <div className="flex gap-2">
        {onCancel && <button type="button" className="secondary !flex-none" onClick={onCancel}>{cancel}</button>}
        <button type="button" className="primary flex-1" disabled={!root || !place || !place.num || busy} onClick={save}>{action}</button>
      </div>
    </div>
  )
}

function Pick({ label, count, value, onPick }: { label: string; count: number; value: number | null; onPick: (n: number) => void }) {
  return (
    <div className="row" role="radiogroup" aria-label={label}>
      <span>{label}</span>
      <div className="segmented">
        {Array.from({ length: count }, (_, i) => i + 1).map((n) => (
          <button type="button" key={n} role="radio" className="!px-0 w-9" aria-checked={n === value} onClick={() => onPick(n)}>{n}</button>
        ))}
      </div>
    </div>
  )
}

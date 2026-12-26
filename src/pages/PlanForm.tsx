import { useEffect, useRef, useState } from 'react'
import { backend, type Break, type Dates, type Plan } from '../backend'
import { Plus, Trash } from '../icons'
import { Stepper } from '../Stepper'
import { shortDay } from '../week'

const NO_SPANS = { teach_to: null, review_from: null, review_to: null, exam_from: null, exam_to: null }
export const BLANK_PLAN: Plan = { start_date: '', weeks: null, review: 1, exam: 2, end_date: null, ...NO_SPANS, breaks: [], holiday_weeks: null, holiday_from: null, holiday_to: null }

/** 长学期 1 周复习、2 周考试；短学期不复习、1 周考试。填进去以后都能改 */
const PRESETS = { long: { label: '长学期', review: 1, exam: 2 }, short: { label: '短学期', review: 0, exam: 1 } }

const DAY = 86_400_000
const range = ([a, b]: [string, string]) => `${shortDay(a)} 至 ${shortDay(b)}`

const complete = (p: Plan, dated: boolean) =>
  !!p.start_date &&
  (dated ? !!p.teach_to && !p.review_from === !p.review_to && !p.exam_from === !p.exam_to : p.weeks !== null || !!p.end_date) &&
  p.breaks.every((b) => b.label.trim() && b.start_date && b.end_date) && !p.holiday_from === !p.holiday_to

/**
 * 一个学期的安排：上课、复习和考试各几周，或者各从哪天到哪天；中间的假期周，放假多久。
 * 每次改完都把算好的日期交给 `onChange`；还没填完整或日期不合理时交的是空。
 */
export function PlanForm({ plan, onChange }: { plan: Plan; onChange: (plan: Plan, dates: Dates | null) => void }) {
  const [draft, setDraft] = useState(plan)
  const [dates, setDates] = useState<Dates | null>(null)
  const [error, setError] = useState('')
  const [byDate, setByDate] = useState(!!plan.holiday_from)
  const [dated, setDated] = useState(!!plan.teach_to)
  const turn = useRef(0)

  const check = (next: Plan, tell: boolean, on = dated) => {
    const mine = ++turn.current
    if (!complete(next, on)) {
      setError('')
      setDates(null)
      if (tell) onChange(next, null)
      return
    }
    void backend.semDates(next).then(
      (d) => {
        if (mine !== turn.current) return
        setError('')
        setDates(d)
        if (tell) onChange(next, d)
      },
      (e) => {
        if (mine !== turn.current) return
        setError(String(e))
        setDates(null)
        if (tell) onChange(next, null)
      },
    )
  }
  useEffect(() => check(plan, false), [])
  const update = (change: Partial<Plan>, on = dated) => {
    const next = { ...draft, ...change }
    // 有了新填的日期，旧版本的结束日期就用不上了
    if (on && next.teach_to) next.end_date = null
    setDraft(next)
    check(next, true, on)
  }
  /** 换一种填法时，把已经算好的带过去，不用重填 */
  const switchTo = (on: boolean) => {
    setDated(on)
    if (on) {
      if (old || !dates) return update({ ...NO_SPANS, exam_to: draft.end_date }, on)
      const [review, exam] = [dates.review, dates.exam]
      return update({ weeks: null, teach_to: dates.teach_end, review_from: review?.[0] ?? null, review_to: review?.[1] ?? null, exam_from: exam?.[0] ?? null, exam_to: exam?.[1] ?? null }, on)
    }
    const count = (kind: string) => dates!.weeks.filter((w) => w.kind === kind).length
    update({ ...NO_SPANS, ...(draft.teach_to && dates ? { weeks: count('teach'), review: count('review'), exam: count('exam') } : {}) }, on)
  }
  const setBreak = (i: number, change: Partial<Break>) => update({ breaks: draft.breaks.map((b, j) => (i === j ? { ...b, ...change } : b)) })
  /** 从旧版本带过来的只知道从哪天到哪天，按总周数先算一个上课周数 */
  const guess = () => {
    if (!draft.end_date || !draft.start_date) return 14
    const total = Math.round((Date.parse(draft.end_date) - Date.parse(draft.start_date)) / DAY / 7)
    return Math.max(1, total - draft.review - draft.exam - draft.breaks.filter((b) => !b.counts_as_week).length)
  }
  const preset = (Object.keys(PRESETS) as (keyof typeof PRESETS)[]).find((k) => PRESETS[k].review === draft.review && PRESETS[k].exam === draft.exam)
  const old = !dated && draft.weeks === null && !!draft.end_date

  return (
    <div className="grid gap-3">
      <div className="group">
        <div className="row">
          <span>学期时间</span>
          <HowToFill label="学期怎么填" dated={dated} onChange={switchTo} />
        </div>
        {dated ? (
          <>
            <Span name="上课" from={draft.start_date} to={draft.teach_to} onChange={(a, b) => update({ start_date: a ?? '', teach_to: b })} />
            <Span name="复习周" from={draft.review_from} to={draft.review_to} onChange={(a, b) => update({ review_from: a, review_to: b })} />
            <Span name="考试周" from={draft.exam_from} to={draft.exam_to} onChange={(a, b) => update({ exam_from: a, exam_to: b })} />
          </>
        ) : (
          <>
            <div className="row" role="radiogroup" aria-label="学期长短">
              <div className="segmented w-full">
                {(Object.keys(PRESETS) as (keyof typeof PRESETS)[]).map((k) => (
                  <button type="button" key={k} role="radio" className="flex-1" aria-checked={!old && k === preset} onClick={() => update({ review: PRESETS[k].review, exam: PRESETS[k].exam, weeks: draft.weeks ?? (old ? guess() : null) })}>
                    {PRESETS[k].label}
                  </button>
                ))}
              </div>
            </div>
            <label className="row">
              <span>开学日期</span>
              <input type="date" max="2100-01-01" value={draft.start_date} onChange={(e) => update({ start_date: e.target.value })} />
            </label>
            <div className="row">
              <span>上课</span>
              <Stepper label="上课周数" value={draft.weeks} min={1} max={40} from={guess()} unit="周" onChange={(weeks) => update({ weeks })} />
            </div>
            <div className="row">
              <span>复习</span>
              <Stepper label="复习周数" value={old ? null : draft.review} min={0} max={8} from={draft.review} unit="周" onChange={(review) => update({ review, weeks: draft.weeks ?? (old ? guess() : null) })} />
            </div>
            <div className="row">
              <span>考试</span>
              <Stepper label="考试周数" value={old ? null : draft.exam} min={0} max={8} from={draft.exam} unit="周" onChange={(exam) => update({ exam, weeks: draft.weeks ?? (old ? guess() : null) })} />
            </div>
          </>
        )}
        {draft.breaks.map((b, i) => (
          <div className="row flex-col !items-stretch" key={i}>
            <div className="flex items-center gap-2">
              <input className="min-w-0 flex-1 !text-left" aria-label="假期周名称" placeholder="名称，如 Recess Week" value={b.label} onChange={(e) => setBreak(i, { label: e.target.value })} />
              <button type="button" className="round small danger" title="删除这个假期周" onClick={() => update({ breaks: draft.breaks.filter((_, j) => j !== i) })}>
                <Trash width={16} height={16} />
              </button>
            </div>
            <div className="flex items-center gap-2">
              <input className="min-w-0 flex-1" type="date" aria-label="假期周开始" min={draft.start_date} value={b.start_date} onChange={(e) => setBreak(i, { start_date: e.target.value })} />
              <span className="dim">至</span>
              <input className="min-w-0 flex-1" type="date" aria-label="假期周结束" min={b.start_date || draft.start_date} value={b.end_date} onChange={(e) => setBreak(i, { end_date: e.target.value })} />
            </div>
            <label className="flex items-center justify-between">
              <span className="dim">这一周也算进 Week 数</span>
              <input type="checkbox" className="switch" checked={b.counts_as_week} onChange={(e) => setBreak(i, { counts_as_week: e.target.checked })} />
            </label>
          </div>
        ))}
        {draft.start_date && (
          <div className="row">
            <span className="dim text-[12.5px]">学期中间放假的周</span>
            <button type="button" className="chip small" onClick={() => setDraft({ ...draft, breaks: [...draft.breaks, { label: '', start_date: '', end_date: '', counts_as_week: false }] })}>
              <Plus width={14} height={14} />
              添加
            </button>
          </div>
        )}
      </div>
      <div className="group">
        <div className="row">
          <span>假期</span>
          <HowToFill
            label="假期怎么填"
            dated={byDate}
            onChange={(on) => {
              setByDate(on)
              const h = dates?.holiday
              update(on ? { holiday_weeks: null, holiday_from: h?.[0] ?? null, holiday_to: h?.[1] ?? null } : { holiday_weeks: null, holiday_from: null, holiday_to: null })
            }}
          />
        </div>
        {byDate ? (
          <Span name="放假" from={draft.holiday_from} to={draft.holiday_to} onChange={(a, b) => update({ holiday_from: a, holiday_to: b })} />
        ) : (
          <div className="row">
            <span>放</span>
            <Stepper label="假期周数" value={draft.holiday_weeks} min={0} max={30} from={4} unit="周" onChange={(n) => update({ holiday_weeks: n || null })} />
          </div>
        )}
      </div>
      {error ? (
        <p className="warn px-1" role="alert">{error}</p>
      ) : old ? (
        <p className="note !pt-0">这个学期现在是到 {shortDay(draft.end_date!)} 结束。选长学期或短学期，再看看上课周数对不对。</p>
      ) : dates ? (
        <Summary dates={dates} />
      ) : (
        <p className="note !pt-0">{dated ? '没有复习周或考试周，就空着不填。' : '上课周数不包括复习周和考试周。'}</p>
      )}
    </div>
  )
}

function HowToFill({ label, dated, onChange }: { label: string; dated: boolean; onChange: (dated: boolean) => void }) {
  return (
    <div className="segmented" role="radiogroup" aria-label={label}>
      {[false, true].map((on) => (
        <button type="button" key={String(on)} role="radio" aria-checked={dated === on} onClick={() => dated !== on && onChange(on)}>
          {on ? '按日期' : '按周数'}
        </button>
      ))}
    </div>
  )
}

function Span({ name, from, to, onChange }: { name: string; from: string | null; to: string | null; onChange: (from: string | null, to: string | null) => void }) {
  return (
    <div className="row span">
      <span>{name}</span>
      <input type="date" max="2100-01-01" aria-label={`${name}从哪天开始`} value={from ?? ''} onChange={(e) => onChange(e.target.value || null, to)} />
      <span className="dim">至</span>
      <input type="date" max="2100-01-01" aria-label={`${name}到哪天结束`} min={from || undefined} value={to ?? ''} onChange={(e) => onChange(from, e.target.value || null)} />
    </div>
  )
}

function Summary({ dates }: { dates: Dates }) {
  const rows: [string, string][] = [['上课', range([dates.start, dates.teach_end])]]
  if (dates.review) rows.push(['复习周', range(dates.review)])
  if (dates.exam) rows.push(['考试周', range(dates.exam)])
  const [from, to] = dates.holiday
  rows.push(['假期', to ? range([from, to]) : `${shortDay(from)} 起`])
  return (
    <dl className="plan" aria-label="算好的日期">
      {rows.map(([name, text]) => (
        <div key={name}>
          <dt>{name}</dt>
          <dd>{text}</dd>
        </div>
      ))}
    </dl>
  )
}

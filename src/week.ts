import type { Dates, Sem } from './backend'

/** 顶上那排小格。`part` 是复习周或考试周 */
export interface Cell {
  state: 'past' | 'now' | 'next' | 'break' | 'break-now'
  part?: 'review' | 'exam'
}

export type Phase =
  | { kind: 'unset' }
  | { kind: 'before'; days: number }
  | { kind: 'week'; week: number; cells: Cell[] }
  | { kind: 'review' | 'exam'; cells: Cell[] }
  | { kind: 'break'; label: string; cells: Cell[] }
  /** back 是新学期开学那天，还没添加新学期时是假期的最后一天；都不知道时为空 */
  | { kind: 'holiday'; until: string | null; back: string | null }
  /** 假期过完了，还没添加新学期 */
  | { kind: 'over' }

const DAY = 86_400_000

/** 只看日历上的日期，换算成天数，避开夏令时和时区。 */
export const dayOf = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / DAY
export const parseDay = (s: string) => Date.parse(`${s}T00:00:00Z`) / DAY
/** 1970-01-01 是周四，所以加 3 再取余得到「离周一几天」。 */
const mondayOf = (day: number) => day - ((((day + 3) % 7) + 7) % 7)

const started = (s: Sem | null, today: number) => !!s?.dates && parseDay(s.dates.start) <= today
const ended = (s: Sem, now: Date) => !!s.ends_at && now >= new Date(s.ends_at)

/** 现在归哪个学期、处在哪一段。`next` 是已经添加、还没开学的。 */
export function phaseOf(now: Date, sem: Sem | null, next: Sem | null): { phase: Phase; active: number | null } {
  const today = dayOf(now)
  if (next && started(next, today)) [sem, next] = [next, null]
  if (!sem?.dates) return { phase: { kind: 'unset' }, active: sem?.id ?? null }
  if (!started(sem, today)) return { phase: { kind: 'before', days: parseDay(sem.dates.start) - today }, active: sem.id }
  if (!ended(sem, now)) return { phase: inTerm(today, sem.dates), active: sem.id }
  const until = sem.dates.holiday?.[1] ?? null
  if (!next && until && today > parseDay(until)) return { phase: { kind: 'over' }, active: null }
  return { phase: { kind: 'holiday', until, back: next?.dates?.start ?? null }, active: next?.id ?? null }
}

function inTerm(today: number, dates: Dates): Phase {
  const monday = mondayOf(today)
  const cells = dates.weeks.map((w): Cell => {
    const [day, part] = [parseDay(w.monday), w.kind === 'review' || w.kind === 'exam' ? w.kind : undefined]
    if (w.kind === 'break') return { state: day === monday ? 'break-now' : 'break' }
    return { state: day === monday ? 'now' : day < monday ? 'past' : 'next', part }
  })
  const week = dates.weeks.find((w) => parseDay(w.monday) === monday)
  // 考试周过了还有没考完的
  if (!week) return { kind: 'exam', cells }
  if (week.kind === 'break') return { kind: 'break', label: week.label, cells }
  if (week.kind === 'teach') return { kind: 'week', week: week.n, cells }
  return { kind: week.kind, cells }
}

/** 面板顶部的大字。 */
export function headline(p: Phase): string {
  switch (p.kind) {
    case 'week':
      return `Week ${p.week}`
    case 'review':
      return '复习周'
    case 'exam':
      return '考试周'
    case 'break':
      return p.label
    case 'before':
      return `开学还有 ${p.days} 天`
    case 'holiday':
      return '假期快乐'
    case 'over':
      return '假期结束了'
    case 'unset':
      return '今天'
  }
}

const two = (n: number) => String(n).padStart(2, '0')
export const clock = (d: Date) => `${two(d.getHours())}:${two(d.getMinutes())}`
export const shortDate = (d: Date) => `${d.getMonth() + 1}/${d.getDate()}`
/** `2027-01-05` 写成 1/5 */
export const shortDay = (s: string) => s.slice(5).split('-').map(Number).join('/')

/** 挂件很窄，只放一行小字和一个主要数字。 */
export function pillText(p: Phase, now: Date): { label: string; value: string } {
  switch (p.kind) {
    case 'week':
      return { label: 'Week', value: String(p.week) }
    case 'review':
      return { label: '复习周', value: shortDate(now) }
    case 'exam':
      return { label: '考试周', value: shortDate(now) }
    case 'break':
      return { label: '假期', value: shortDate(now) }
    case 'before':
      return { label: '开学', value: `${p.days}天` }
    case 'holiday':
      return { label: 'Holiday', value: shortDate(now) }
    default:
      return { label: shortDate(now), value: clock(now) }
  }
}

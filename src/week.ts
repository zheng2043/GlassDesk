import type { Term } from './backend'

export type WeekCell = 'past' | 'now' | 'next' | 'break' | 'break-now'

export type TermStatus =
  | { kind: 'unset' }
  | { kind: 'before'; days: number }
  | { kind: 'week'; week: number; cells: WeekCell[] }
  | { kind: 'break'; label: string; cells: WeekCell[] }
  | { kind: 'after' }

const DAY = 86_400_000

/** 只看日历上的日期，换算成天数，避开夏令时和时区。 */
export const dayOf = (d: Date) => Date.UTC(d.getFullYear(), d.getMonth(), d.getDate()) / DAY
const parseDay = (s: string) => Date.parse(`${s}T00:00:00Z`) / DAY
/** 1970-01-01 是周四，所以加 3 再取余得到「离周一几天」。 */
const mondayOf = (day: number) => day - ((((day + 3) % 7) + 7) % 7)

export function termStatus(now: Date, term: Term | null): TermStatus {
  if (!term) return { kind: 'unset' }
  const [today, start, end] = [dayOf(now), parseDay(term.start_date), parseDay(term.end_date)]
  if (today < start) return { kind: 'before', days: start - today }
  if (today > end) return { kind: 'after' }

  const thisMonday = mondayOf(today)
  const cells: WeekCell[] = []
  let week = 0
  let status: TermStatus = { kind: 'unset' }
  for (let monday = mondayOf(start); monday <= end; monday += 7) {
    // 周一到周五全部放假才算假期周，只放两三天的那一周照常计数
    const off = term.breaks.find(
      (b) => !b.counts_as_week && parseDay(b.start_date) <= monday && parseDay(b.end_date) >= monday + 4,
    )
    if (!off) week += 1
    const current = monday === thisMonday
    if (off) cells.push(current ? 'break-now' : 'break')
    else cells.push(current ? 'now' : monday < thisMonday ? 'past' : 'next')
    if (current) status = off ? { kind: 'break', label: off.label, cells } : { kind: 'week', week, cells }
  }
  return status
}

/** 面板顶部的大字。 */
export function headline(s: TermStatus): string {
  switch (s.kind) {
    case 'week':
      return `Week ${s.week}`
    case 'break':
      return s.label
    case 'before':
      return `开学还有 ${s.days} 天`
    case 'after':
      return '学期已结束'
    case 'unset':
      return '今天'
  }
}

const two = (n: number) => String(n).padStart(2, '0')
export const clock = (d: Date) => `${two(d.getHours())}:${two(d.getMinutes())}`
export const shortDate = (d: Date) => `${d.getMonth() + 1}/${d.getDate()}`

/** 挂件很窄，只放一行小字和一个主要数字。 */
export function pillText(s: TermStatus, now: Date): { label: string; value: string } {
  switch (s.kind) {
    case 'week':
      return { label: 'Week', value: String(s.week) }
    case 'break':
      return { label: '假期', value: shortDate(now) }
    case 'before':
      return { label: '开学', value: `${s.days}天` }
    default:
      return { label: shortDate(now), value: clock(now) }
  }
}

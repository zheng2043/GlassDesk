import type { Assignment } from './backend'
import { dayOf } from './week'

/** 离截止不到这么多天，挂件上出现提醒图标 */
const URGENT_DAYS = 7
/** 不到这么多小时，图标变红 */
const RED_HOURS = 24

const HOUR = 3_600_000

/** 没写时间就算当天 23:59。 */
export const dueAt = (a: Assignment) => (a.due_date ? new Date(`${a.due_date}T${a.due_time ?? '23:59'}:00`) : null)

/** `soon` 是一周内，`now` 是 24 小时内或已经过期。交了就不再提醒。 */
export function urgency(a: Assignment, now: Date): 'now' | 'soon' | null {
  const due = dueAt(a)
  if (!due || a.submitted) return null
  const left = due.getTime() - now.getTime()
  return left < RED_HOURS * HOUR ? 'now' : left < URGENT_DAYS * 24 * HOUR ? 'soon' : null
}

/** 最急的一份；`list` 已按截止时间排好。 */
export const mostUrgent = (list: Assignment[], now: Date) => list.find((a) => urgency(a, now))

export function timeLeft(a: Assignment, now: Date): string {
  const due = dueAt(a)
  if (!due) return ''
  const hours = (due.getTime() - now.getTime()) / HOUR
  if (hours < 0) return '已过期'
  if (hours < 1) return `还有 ${Math.max(1, Math.floor(hours * 60))} 分钟`
  if (hours < 24) return `还有 ${Math.floor(hours)} 小时`
  return `还有 ${dayOf(due) - dayOf(now)} 天`
}

export function dueText(a: Assignment): string {
  const due = dueAt(a)
  if (!due) return ''
  return [`${due.getMonth() + 1}/${due.getDate()} 周${'日一二三四五六'[due.getDay()]}`, a.due_time].filter(Boolean).join(' · ')
}

/** 新作业默认叫什么：这门课里下一个没用过的 Assignment N。 */
export function nextName(list: Assignment[], course: string): string {
  const used = new Set(list.filter((a) => a.course === course.trim()).map((a) => a.name.toLowerCase()))
  let n = 1
  while (used.has(`assignment ${n}`)) n += 1
  return `Assignment ${n}`
}

/** 早先录入的作业没有名字，用课程名代替；同一门课同一天有两份时加 1、2 区分。 */
export function names(list: Assignment[]): Map<number, string> {
  const same = Map.groupBy(list.filter((a) => a.due_date && !a.name), (a) => `${a.course}\n${a.due_date}`)
  const out = new Map<number, string>()
  for (const a of list) {
    if (a.name) {
      out.set(a.id!, a.name)
      continue
    }
    const twins = same.get(`${a.course}\n${a.due_date}`) ?? []
    out.set(a.id!, twins.length > 1 ? `${a.course} ${twins.indexOf(a) + 1}` : a.course)
  }
  return out
}

import type { Exam, ExamKind } from './backend'
import { dayOf } from './week'

export const KINDS: Record<ExamKind, string> = { quiz: 'Quiz', test: 'Test', midterm: 'Midterm', final: 'Final' }

/** 提醒条循环显示这么多天内的全部考试 */
const LOOP_DAYS = 14
/** 不够这么多场时，用后面最近的几场补足 */
const LOOP_AT_LEAST = 5

/** `exams` 已按时间排好。 */
export function loopOf(exams: Exam[], now: Date): Exam[] {
  const ahead = exams.filter((e) => !isOver(e, now))
  const near = ahead.filter((e) => daysLeft(e, now) <= LOOP_DAYS).length
  return ahead.slice(0, Math.max(near, LOOP_AT_LEAST))
}

const startOf = (e: Exam) => new Date(`${e.date}T${e.time ?? '00:00'}:00`)
export const daysLeft = (e: Exam, now: Date) => dayOf(startOf(e)) - dayOf(now)

/** 开考 3 小时后算结束；没填时间的算到当天结束。 */
export function isOver(e: Exam, now: Date): boolean {
  if (!e.time) return daysLeft(e, now) < 0
  return now.getTime() > startOf(e).getTime() + 3 * 3_600_000
}

export function countdown(e: Exam, now: Date): string {
  const days = daysLeft(e, now)
  const day = days <= 0 ? '今天' : days === 1 ? '明天' : `还有 ${days} 天`
  return days <= 1 && e.time ? `${day} ${e.time}` : day
}

export function when(e: Exam): string {
  const d = startOf(e)
  const week = '日一二三四五六'[d.getDay()]
  return [`${d.getMonth() + 1}/${d.getDate()} 周${week}`, e.time, e.location].filter(Boolean).join(' · ')
}

/** 气泡里说的话。 */
export function bubbleText(e: Exam, now: Date): { title: string; text: string } {
  const days = daysLeft(e, now)
  const name = `${e.course} ${KINDS[e.kind]}`
  const place = e.location ? `，在 ${e.location}` : ''
  if (days <= 0) return { title: `今天考 ${name}`, text: `${e.time ? `${e.time} 开始` : '别忘了时间'}${place}。加油！` }
  if (days === 1) return { title: `明天考 ${name}`, text: `${e.time ? `${e.time} 开始` : '记得确认时间'}${place}。今晚再过一遍？` }
  return { title: `${name} 还有 ${days} 天`, text: `${when(e)}。复习得怎么样了？` }
}

import type { Exam, Memo } from './backend'
import { countdown, daysLeft, when } from './exams'

/** 和考试用同一套日期算法 */
const at = (m: Memo): Exam => ({ ...m, course: m.title, kind: 'quiz', location: '', note: '' })

/** 过了钟点就算过了；没填时间的留到当天结束。 */
export function isPast(m: Memo, now: Date): boolean {
  if (!m.time) return daysLeft(at(m), now) < 0
  return now > new Date(`${m.date}T${m.time}:00`)
}
export const memoLeft = (m: Memo, now: Date) => countdown(at(m), now)
export const memoWhen = (m: Memo) => when(at(m))
/** `memos` 已按时间排好。 */
export const upcoming = (memos: Memo[], now: Date) => memos.filter((m) => !isPast(m, now))

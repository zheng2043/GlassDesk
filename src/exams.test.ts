import { expect, it } from 'vitest'
import type { Exam } from './backend'
import { bubbleText, countdown, isOver, loopOf, when } from './exams'

const exam = (date: string, time: string | null = null, kind: Exam['kind'] = 'final'): Exam => ({
  id: 1, course: '线性代数', kind, date, time, location: 'LT 3', note: '',
})
const now = new Date('2026-12-26T01:20:00')

it('counts calendar days, not 24-hour blocks', () => {
  expect(countdown(exam('2026-12-26', '09:00'), now)).toBe('今天 09:00')
  expect(countdown(exam('2026-12-27', '00:30'), now)).toBe('明天 00:30')
  expect(countdown(exam('2026-12-27'), now)).toBe('明天')
  expect(countdown(exam('2027-01-08', '09:00'), now)).toBe('还有 13 天')
})

it('drops an exam only after it has finished', () => {
  expect(isOver(exam('2026-12-25'), now)).toBe(true)
  expect(isOver(exam('2026-12-26'), new Date('2026-12-26T23:59:00'))).toBe(false)
  expect(isOver(exam('2026-12-26', '09:00'), new Date('2026-12-26T11:00:00'))).toBe(false)
  expect(isOver(exam('2026-12-26', '09:00'), new Date('2026-12-26T12:01:00'))).toBe(true)
})

it('leaves out what is unknown', () => {
  expect(when(exam('2027-01-08', '09:00'))).toBe('1/8 周五 · 09:00 · LT 3')
  expect(when({ ...exam('2027-01-08'), location: '' })).toBe('1/8 周五')
})

it('loops everything within 14 days, topped up to five', () => {
  const days = (...ds: string[]) => ds.map((d) => exam(d))
  const dates = (list: Exam[]) => list.map((e) => e.date.slice(5))
  // 14 天内有 6 场：全部，第 15 天那场不算
  const busy = days('2026-12-20', '2026-12-26', '2026-12-28', '2026-12-30', '2027-01-02', '2027-01-05', '2027-01-09', '2027-01-10')
  expect(dates(loopOf(busy, now))).toEqual(['12-26', '12-28', '12-30', '01-02', '01-05', '01-09'])
  // 14 天内只有 1 场：用后面最近的补到 5 场
  const quiet = days('2026-12-28', '2027-02-01', '2027-02-02', '2027-02-03', '2027-02-04', '2027-02-05')
  expect(dates(loopOf(quiet, now))).toEqual(['12-28', '02-01', '02-02', '02-03', '02-04'])
  expect(loopOf([], now)).toEqual([])
})

it('talks about what is known', () => {
  expect(bubbleText(exam('2026-12-26', '14:00'), now)).toEqual({ title: '今天考 线性代数 Final', text: '14:00 开始，在 LT 3。加油！' })
  expect(bubbleText({ ...exam('2026-12-27'), location: '' }, now).text).toBe('记得确认时间。今晚再过一遍？')
  expect(bubbleText(exam('2026-12-31', null, 'quiz'), now).title).toBe('线性代数 Quiz 还有 5 天')
})

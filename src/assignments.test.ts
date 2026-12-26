import { expect, it } from 'vitest'
import { mostUrgent, names, nextName, timeLeft, urgency } from './assignments'
import type { Assignment } from './backend'

let id = 0
const a = (due_date: string | null, due_time: string | null = null, more: Partial<Assignment> = {}): Assignment => ({
  id: ++id, course: '数据结构', name: '', due_date, due_time, kind: 'individual', note: '', submitted: false, ...more,
})
const now = new Date('2026-12-26T12:00:00')

it('shows the icon under 7 days and turns red under 24 hours', () => {
  expect(urgency(a('2027-01-02', '12:00'), now)).toBe(null)
  expect(urgency(a('2027-01-02', '11:59'), now)).toBe('soon')
  expect(urgency(a('2026-12-27', '12:00'), now)).toBe('soon')
  expect(urgency(a('2026-12-27', '11:59'), now)).toBe('now')
  expect(urgency(a('2026-12-26'), now)).toBe('now')
  expect(urgency(a('2026-12-01'), now)).toBe('now')
})

it('stays quiet once submitted or without a deadline', () => {
  expect(urgency(a('2026-12-26', null, { submitted: true }), now)).toBe(null)
  expect(urgency(a(null), now)).toBe(null)
  const list = [a('2026-12-26', null, { submitted: true }), a('2026-12-28'), a('2026-12-29'), a(null)]
  expect(mostUrgent(list, now)).toBe(list[1])
})

it('counts minutes, hours, then calendar days', () => {
  expect(timeLeft(a('2026-12-26', '11:00'), now)).toBe('已过期')
  expect(timeLeft(a('2026-12-26', '12:30'), now)).toBe('还有 30 分钟')
  expect(timeLeft(a('2026-12-26'), now)).toBe('还有 11 小时')
  expect(timeLeft(a('2026-12-27'), now)).toBe('还有 1 天')
  expect(timeLeft(a('2027-01-02', '09:00'), now)).toBe('还有 7 天')
})

it('numbers only the ones that look the same', () => {
  const list = [a('2026-12-28'), a('2026-12-28', '10:00'), a('2026-12-29'), a(null), a(null)]
  expect([...names(list).values()]).toEqual(['数据结构 1', '数据结构 2', '数据结构', '数据结构', '数据结构'])
  expect([...names([a('2026-12-28', null, { name: 'Trees' }), a('2026-12-28')]).values()]).toEqual(['Trees', '数据结构'])
})

it('offers the next free name within the course', () => {
  const list = [a(null, null, { name: 'Assignment 1' }), a(null, null, { name: 'assignment 3' }), a(null, null, { name: 'Assignment 2', course: '概率论' })]
  expect(nextName(list, '数据结构')).toBe('Assignment 2')
  expect(nextName(list, ' 新课 ')).toBe('Assignment 1')
})

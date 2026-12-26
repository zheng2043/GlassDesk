import { describe, expect, it } from 'vitest'
import type { Break, Plan, Sem } from './backend'
import { datesOf } from './dev/dates'
import { headline, phaseOf, pillText } from './week'

const recess: Break = { label: 'Recess Week', start_date: '2027-02-22', end_date: '2027-02-28', counts_as_week: false }
const plan = (more: Partial<Plan> = {}): Plan => ({
  start_date: '2027-01-11', weeks: 14, review: 1, exam: 2, end_date: null, teach_to: null, review_from: null, review_to: null, exam_from: null, exam_to: null,
  breaks: [recess], holiday_weeks: 4, holiday_from: null, holiday_to: null, ...more,
})
/** 没填考试的学期：考试周过完就结束 */
const sem = (p: Plan | null, id = 1, ends_at?: string): Sem => {
  const dates = p && datesOf(p)
  const last = dates && (dates.exam ?? dates.review ?? [dates.start, dates.teach_end])[1]
  const after = last && new Date(Date.parse(last) + 86_400_000).toISOString().slice(0, 10)
  return { id, year: 2, num: id, label: '', folder: null, plan: p, dates, ends_at: ends_at ?? (after && `${after}T00:00:00`) }
}
const look = (s: string, cur: Sem | null, next: Sem | null = null) => phaseOf(new Date(`${s}T21:55:00`), cur, next)
const at = (s: string, p: Partial<Plan> | null = {}) => headline(look(s, sem(p && plan(p))).phase)

describe('phaseOf', () => {
  it('counts weeks from the Monday of the first week', () => {
    expect([at('2027-01-11'), at('2027-01-17'), at('2027-01-18'), at('2027-02-21')]).toEqual(['Week 1', 'Week 1', 'Week 2', 'Week 6'])
    expect(at('2027-01-08')).toBe('开学还有 3 天')
    expect(at('2027-01-08', null)).toBe('今天')
  })

  it('names the break and carries on counting after it', () => {
    expect([at('2027-02-22'), at('2027-02-28'), at('2027-03-01')]).toEqual(['Recess Week', 'Recess Week', 'Week 7'])
    expect(at('2027-02-24', { breaks: [{ ...recess, counts_as_week: true }] })).toBe('Week 7')
    expect(at('2027-02-24', { breaks: [{ ...recess, start_date: '2027-02-24' }] })).toBe('Week 7')
  })

  it('goes through review, exams and the holiday, each on its first day', () => {
    const days = ['2027-04-25', '2027-04-26', '2027-05-02', '2027-05-03', '2027-05-16', '2027-05-17', '2027-06-13', '2027-06-14']
    expect(days.map((d) => at(d))).toEqual(['Week 14', '复习周', '复习周', '考试周', '考试周', '假期快乐', '假期快乐', '假期结束了'])
  })

  it('goes by dates when those were filled in', () => {
    const p = { weeks: null, breaks: [], teach_to: '2027-04-16', review_from: null, review_to: null, exam_from: '2027-04-19', exam_to: '2027-04-23' }
    expect(['2027-04-16', '2027-04-18', '2027-04-19', '2027-04-23', '2027-04-24'].map((d) => at(d, p))).toEqual(['Week 14', 'Week 14', '考试周', '考试周', '假期快乐'])
  })

  it('ends as soon as the last exam is over, or stays open for a late one', () => {
    const early = sem(plan(), 1, '2027-05-07T17:00:00')
    expect(headline(phaseOf(new Date('2027-05-07T16:59:00'), early, null).phase)).toBe('考试周')
    expect(look('2027-05-07', early)).toMatchObject({ phase: { kind: 'holiday' }, active: null })
    expect(headline(look('2027-05-18', sem(plan(), 1, '2027-05-19T12:00:00')).phase)).toBe('考试周')
  })

  it('moves on to the next term by itself', () => {
    const [cur, next] = [sem(plan()), sem(plan({ start_date: '2027-06-21', breaks: [] }), 2)]
    expect(look('2027-03-01', cur, next)).toMatchObject({ phase: { kind: 'week', week: 7 }, active: 1 })
    expect(look('2027-06-20', cur, next)).toMatchObject({ phase: { kind: 'holiday', back: '2027-06-21' }, active: 2 })
    expect(look('2027-06-21', cur, next)).toMatchObject({ phase: { kind: 'week', week: 1 }, active: 2 })
  })

  it('marks exactly one current week', () => {
    const { phase } = look('2027-03-03', sem(plan()))
    if (phase.kind !== 'week') throw new Error('expected a week')
    const states = phase.cells.map((c) => c.state)
    expect([states.length, states.filter((s) => s === 'now').length, states.filter((s) => s === 'break').length]).toEqual([18, 1, 1])
    expect(phase.cells.filter((c) => c.part).length).toBe(3)
  })
})

it('keeps the pill short and shows no week number in the holiday', () => {
  for (const d of ['2027-01-08', '2027-01-13', '2027-02-24', '2027-04-27', '2027-05-04', '2027-05-20', '2027-07-01', '2026-06-01']) {
    const now = new Date(`${d}T21:55:00`)
    expect(pillText(phaseOf(now, sem(plan()), null).phase, now).value.length).toBeLessThanOrEqual(5)
  }
  const now = new Date('2027-05-20T10:00:00')
  expect(pillText(phaseOf(now, sem(plan()), null).phase, now)).toEqual({ label: 'Holiday', value: '5/20' })
})

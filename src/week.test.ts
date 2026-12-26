import { describe, expect, it } from 'vitest'
import type { Term } from './backend'
import { headline, pillText, termStatus } from './week'

const term: Term = {
  start_date: '2027-01-11',
  end_date: '2027-05-08',
  breaks: [{ label: 'Recess Week', start_date: '2027-02-22', end_date: '2027-02-28', counts_as_week: false }],
}
const at = (s: string, t: Term | null = term) => headline(termStatus(new Date(`${s}T21:55:00`), t))

describe('termStatus', () => {
  it('counts weeks from the Monday of the first week', () => {
    expect(at('2027-01-11')).toBe('Week 1')
    expect(at('2027-01-17')).toBe('Week 1')
    expect(at('2027-01-18')).toBe('Week 2')
    expect(at('2027-02-21')).toBe('Week 6')
  })

  it('names the break and carries on counting after it', () => {
    expect(at('2027-02-22')).toBe('Recess Week')
    expect(at('2027-02-28')).toBe('Recess Week')
    expect(at('2027-03-01')).toBe('Week 7')
  })

  it('can count the break as a normal week', () => {
    const t = { ...term, breaks: [{ ...term.breaks[0], counts_as_week: true }] }
    expect(at('2027-02-24', t)).toBe('Week 7')
    expect(at('2027-03-01', t)).toBe('Week 8')
  })

  it('treats a partly free week as a normal week', () => {
    const t = { ...term, breaks: [{ ...term.breaks[0], start_date: '2027-02-24' }] }
    expect(at('2027-02-24', t)).toBe('Week 7')
  })

  it('handles dates outside the term', () => {
    expect(at('2027-01-08')).toBe('开学还有 3 天')
    expect(at('2027-05-08')).not.toBe('学期已结束')
    expect(at('2027-05-09')).toBe('学期已结束')
    expect(at('2027-01-08', null)).toBe('今天')
  })

  it('works when the term starts midweek or crosses new year', () => {
    const t = { start_date: '2026-11-18', end_date: '2027-03-12', breaks: [] }
    expect(at('2026-11-18', t)).toBe('Week 1')
    expect(at('2026-11-23', t)).toBe('Week 2')
    expect(at('2026-12-25', t)).toBe('Week 6')
    expect(at('2027-01-01', t)).toBe('Week 7')
  })

  it('marks exactly one current week', () => {
    const s = termStatus(new Date('2027-03-03T10:00:00'), term)
    if (s.kind !== 'week') throw new Error('expected a week')
    expect(s.cells.filter((c) => c === 'now')).toHaveLength(1)
    expect(s.cells.filter((c) => c === 'break')).toHaveLength(1)
    expect(s.cells).toHaveLength(17)
  })
})

describe('pillText', () => {
  it('stays short enough for the pill', () => {
    for (const d of ['2027-01-08', '2027-01-13', '2027-02-24', '2027-06-01', '2026-06-01']) {
      const now = new Date(`${d}T21:55:00`)
      expect(pillText(termStatus(now, term), now).value.length).toBeLessThanOrEqual(5)
    }
  })
})

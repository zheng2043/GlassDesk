import type { Dates, Plan } from '../backend'

const DAY = 86_400_000
const day = (s: string) => Date.parse(`${s}T00:00:00Z`)
const iso = (t: number) => new Date(t).toISOString().slice(0, 10)

/** 只给浏览器预览用，正式的算法在 Rust 的 term.rs */
export function datesOf(p: Plan): Dates {
  if (p.teach_to) return byDates(p, p.teach_to)
  const start = day(p.start_date)
  const weeks: Dates['weeks'] = []
  const spans: Partial<Record<string, [string, string]>> = {}
  const want = { teach: p.weeks ?? 1e3, review: p.review, exam: p.exam }
  let monday = start - ((new Date(start).getUTCDay() + 6) % 7) * DAY
  for (const kind of ['teach', 'review', 'exam'] as const) {
    for (let n = 1; n <= want[kind]; monday += 7 * DAY) {
      if (p.weeks === null && (kind !== 'teach' || monday > day(p.end_date!))) break
      const off = p.breaks.find((b) => !b.counts_as_week && day(b.start_date) <= monday && day(b.end_date) >= monday + 4 * DAY)
      weeks.push({ monday: iso(monday), kind: off ? 'break' : kind, n: off ? 0 : n, label: off?.label ?? '' })
      if (off) continue
      spans[kind] = [spans[kind]?.[0] ?? iso(Math.max(monday, start)), iso(monday + 6 * DAY)]
      n++
    }
  }
  const end = p.weeks === null ? day(p.end_date!) : monday - DAY
  if (p.weeks === null && end <= start) throw '学期结束日期要晚于开始日期'
  const from = p.holiday_from ?? iso(end + DAY)
  const to = p.holiday_to ?? (p.holiday_weeks ? iso(day(from) + (p.holiday_weeks * 7 - 1) * DAY) : null)
  if (to && to < from) throw '假期的结束日期早于开始日期'
  return { start: p.start_date, teach_end: spans.teach![1], review: spans.review ?? null, exam: spans.exam ?? null, holiday: [from, to], weeks }
}

function byDates(p: Plan, teach_to: string): Dates {
  const span = (a: string | null, b: string | null): [string, string] | null => (a && b ? [a, b] : null)
  const [review, exam] = [span(p.review_from, p.review_to), span(p.exam_from, p.exam_to)]
  const end = (exam ?? review)?.[1] ?? teach_to
  if (teach_to <= p.start_date) throw '上课的结束日期要晚于开学日期'
  if (exam && exam[0] <= (review?.[1] ?? teach_to)) throw '考试周要在前一段结束之后开始'
  const weeks: Dates['weeks'] = []
  const count = { teach: 0, review: 0, exam: 0 }
  const start = day(p.start_date)
  for (let monday = start - ((new Date(start).getUTCDay() + 6) % 7) * DAY; monday <= day(end); monday += 7 * DAY) {
    const begun = (s: [string, string] | null) => {
      if (!s) return false
      const before = Math.max(...[teach_to, review?.[1]].filter((e): e is string => !!e && e < s[0]).map(day))
      return day(s[0]) <= monday + (before < monday ? 6 : 2) * DAY
    }
    const kind = begun(exam) ? 'exam' : begun(review) ? 'review' : 'teach'
    const rest = p.breaks.find((b) => !b.counts_as_week && day(b.start_date) <= monday && day(b.end_date) >= monday + 4 * DAY)
    const to = { teach: teach_to, review: review?.[1], exam: exam?.[1] }[kind]!
    const off = rest?.label ?? (monday > day(to) ? '没有课' : null)
    weeks.push({ monday: iso(monday), kind: off === null ? kind : 'break', n: off === null ? ++count[kind] : 0, label: off ?? '' })
  }
  const from = p.holiday_from ?? iso(day(end) + DAY)
  const to = p.holiday_to ?? (p.holiday_weeks ? iso(day(from) + (p.holiday_weeks * 7 - 1) * DAY) : null)
  return { start: p.start_date, teach_end: teach_to, review, exam, holiday: [from, to], weeks }
}

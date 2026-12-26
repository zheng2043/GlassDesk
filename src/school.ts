import type { AppState, School, SchoolYear, Sem } from './backend'

export const MAX_YEARS = 8
export const MAX_SEMS = 6

/** 学习、待办和作业现在用的学期，假期里为空 */
export const activeSem = (s: AppState): Sem | null => (s.active === null ? null : s.active === s.next?.id ? s.next : s.sem)

/** 从现有的文件夹猜每年几个学期，猜不出的按 2 个算；已经有的不会少算 */
export function guessSems(found: SchoolYear[], at: { year: number; num: number } | null): number[] {
  const most = Math.max(2, at?.num ?? 0, ...found.flatMap((y) => y.sems.map((s) => s.n)))
  const years = Math.max(4, at?.year ?? 0, ...found.map((y) => y.n))
  return Array.from({ length: Math.min(years, MAX_YEARS) }, () => Math.min(most, MAX_SEMS))
}

export function resize(sems: number[], years: number): number[] {
  return Array.from({ length: years }, (_, i) => sems[i] ?? sems[sems.length - 1] ?? 2)
}

/** 接下来的学期；读完了最后一个就没有 */
export function nextSem(school: School, at: { year: number | null; num: number | null } | null): { year: number; num: number } | null {
  if (!at?.year || !at.num) return { year: 1, num: 1 }
  if (at.num < (school.sems[at.year - 1] ?? 0)) return { year: at.year, num: at.num + 1 }
  return at.year < school.sems.length ? { year: at.year + 1, num: 1 } : null
}

/** 要新建的文件夹按学年收成几行，如 Year 1（sem1、sem2） */
export function grouped(missing: string[]): string[] {
  const years = new Map<string, string[]>()
  for (const path of missing) {
    const [year, sem] = path.split('/')
    const list = years.get(year) ?? []
    years.set(year, sem ? [...list, sem] : list)
  }
  return [...years].map(([year, sems]) => (sems.length ? `${year}（${sems.join('、')}）` : year))
}

import type { Course, Item, Practice } from './backend'

export interface Task {
  item: Item
  course: Course
  /** 对应的课件；`left` 是其中还没读的 */
  chapters: Item[]
  left: Item[]
}
export interface Todo {
  /** 课件都读完了，或不用等课件 */
  ready: Task[]
  /** 猜的课件读完了，等用户确认是不是它 */
  confirm: Task[]
  /** 配不上课件 */
  loose: Task[]
  /** 课件还没读完 */
  later: Task[]
}

/** `keep` 里的是刚勾完的，先留在原处，免得点错了找不回来。 */
export function todo(courses: Course[], keep: ReadonlySet<number> = new Set()): Todo {
  const out: Todo = { ready: [], confirm: [], loose: [], later: [] }
  for (const course of courses) {
    for (const item of course.items) {
      if (!item.link || (item.read && !keep.has(item.id!))) continue
      const chapters = course.items.filter((i) => i.role === 'chapter' && item.link!.chapters.includes(i.id!))
      const left = chapters.filter((c) => !c.read)
      const { how } = item.link
      out[how === 'none' ? 'loose' : left.length ? 'later' : how === 'guess' ? 'confirm' : 'ready'].push({ item, course, chapters, left })
    }
  }
  return out
}

/** 读完这份课件后，新出现在待办里的 */
export function readyAfter(course: Course, chapter: Item): Item[] {
  const ready = (c: Course) => new Set(todo([c]).ready.map((t) => t.item.id))
  const before = ready(course)
  const after = ready({ ...course, items: course.items.map((i) => (i.id === chapter.id ? { ...i, read: true } : i)) })
  return course.items.filter((i) => after.has(i.id) && !before.has(i.id))
}

const TITLE: Record<Practice, string> = { tutorial: 'Tutorial', lab: 'Lab' }
export const offsetLabel = (role: Practice, by: number) =>
  by < 0 ? `${TITLE[role]} ${1 - by} 对应课件 1` : `${TITLE[role]} 1 对应课件 ${1 + by}`

/** 只叫 6.pdf 的，写成 Tutorial 6 */
export const taskName = (i: Item) => (/^\d+$/.test(bare(i.name)) ? `${TITLE[i.role as Practice]} ${bare(i.name)}` : bare(i.name))
/** 去掉扩展名，lecture3.pdf 显示成 lecture3 */
export const bare = (name: string) => name.replace(/\.[a-z0-9]{2,5}$/i, '')

import { expect, it } from 'vitest'
import type { Course, Item, Link, Role } from './backend'
import { bare, offsetLabel, readyAfter, todo } from './todo'

const item = (id: number, role: Role, read = false, link: Link | null = null): Item => ({ id, name: `${role}${id}`, path: '', role, folder: '', dir: false, read, link, note_of: [], typed: false, preview: null, work: [] })
const course = (...items: Item[]): Course => ({ id: 1, name: 'A', path: '', folders: [], items, offsets: { tutorial: 0, lab: 0 }, offer: null })
const names = (t: ReturnType<typeof todo>) => Object.fromEntries(Object.entries(t).map(([k, v]) => [k, v.map((x: { item: Item }) => x.item.id)]))

it('sorts practices by what they wait for', () => {
  const c = course(
    item(1, 'chapter', true),
    item(2, 'chapter'),
    item(10, 'tutorial', false, { how: 'auto', chapters: [1] }),
    item(11, 'tutorial', false, { how: 'auto', chapters: [1, 2] }),
    item(12, 'lab', false, { how: 'guess', chapters: [1] }),
    item(13, 'lab', false, { how: 'guess', chapters: [2] }),
    item(14, 'lab', false, { how: 'manual', chapters: [] }),
    item(15, 'lab', false, { how: 'none', chapters: [] }),
    item(16, 'tutorial', true, { how: 'auto', chapters: [1] }),
  )
  expect(names(todo([c]))).toEqual({ ready: [10, 14], confirm: [12], loose: [15], later: [11, 13] })
  expect(todo([c]).later[0].left.map((i) => i.id)).toEqual([2])
  // 刚勾完的还留着
  expect(names(todo([c], new Set([16]))).ready).toEqual([10, 14, 16])
  expect(readyAfter(c, c.items[1]).map((i) => i.id)).toEqual([11])
})

it('words offsets both ways', () => {
  expect(offsetLabel('tutorial', 0)).toBe('Tutorial 1 对应课件 1')
  expect(offsetLabel('lab', 2)).toBe('Lab 1 对应课件 3')
  expect(offsetLabel('tutorial', -1)).toBe('Tutorial 2 对应课件 1')
})

it('hides extensions only', () => {
  expect(bare('lecture3.pdf')).toBe('lecture3')
  expect(bare('Ch 1.2 trees')).toBe('Ch 1.2 trees')
})

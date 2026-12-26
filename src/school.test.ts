import { expect, it } from 'vitest'
import { grouped, guessSems, nextSem, resize } from './school'

it('knows which term comes next', () => {
  const s = { root: '', sems: [2, 3] }
  expect(nextSem(s, { year: 1, num: 1 })).toEqual({ year: 1, num: 2 })
  expect(nextSem(s, { year: 1, num: 2 })).toEqual({ year: 2, num: 1 })
  expect(nextSem(s, { year: 2, num: 3 })).toBeNull()
  expect(nextSem(s, null)).toEqual({ year: 1, num: 1 })
})

it('guesses from the folders that are there', () => {
  const y = (n: number, ...sems: number[]) => ({ n, name: '', sems: sems.map((n) => ({ n, name: '' })) })
  expect(guessSems([], null)).toEqual([2, 2, 2, 2])
  expect(guessSems([y(2, 1, 2, 3)], null)).toEqual([3, 3, 3, 3])
  expect(guessSems([y(5, 1)], null)).toHaveLength(5)
  expect(resize([2, 3], 3)).toEqual([2, 3, 3])
  expect(resize([2, 3], 1)).toEqual([2])
})

it('lists the folders to make by year', () => {
  expect(grouped(['Year 1/sem1', 'Year 1/sem2', 'Year 2/sem2'])).toEqual(['Year 1（sem1、sem2）', 'Year 2（sem2）'])
})

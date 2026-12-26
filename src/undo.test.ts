import { expect, test } from 'vitest'
import { undone } from './undo'

test('全撤成了才说已放回', () => {
  expect(undone({ back: 2, binned: 0, failed: [], again: false })).toEqual({ tone: 'done', text: '已放回' })
  expect(undone({ back: 0, binned: 1, failed: [], again: false }).text).toBe('已撤销，副本在回收站')
  expect(undone({ back: 0, binned: 0, failed: ['a.pdf：正被别的程序使用，关掉后再撤'], again: true })).toEqual({ tone: 'failed', text: '没放回 a.pdf：正被别的程序使用，关掉后再撤' })
  expect(undone({ back: 1, binned: 1, failed: ['b.txt：文件已经不在那里了'], again: false }).text).toBe('放回了 2 项，没放回 b.txt：文件已经不在那里了')
  expect(undone({ back: 0, binned: 0, failed: [], again: false }).tone).toBe('failed')
})

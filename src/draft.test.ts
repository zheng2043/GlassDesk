import { beforeEach, expect, it, vi } from 'vitest'
import { Draft, draftOf, leave } from './draft'

let disk: { text: string; stamp: string } | null
let fail = false
const api = {
  noteRead: vi.fn(async () => disk && { ...disk }),
  noteSave: vi.fn(async (_: number, text: string, stamp: string | null) => {
    if (fail) throw '磁盘满了'
    const message = disk && disk.stamp !== stamp ? '另存了' : null
    disk = { text, stamp: `${Number(disk?.stamp ?? 0) + 1}` }
    return { stamp: disk.stamp, message }
  }),
  noteClear: vi.fn(async () => void (disk = null)),
}
beforeEach(() => {
  disk = null
  fail = false
  vi.clearAllMocks()
  vi.useFakeTimers()
})

it('saves while typing and once more when the panel closes', async () => {
  const d = new Draft(1, api)
  await d.load()
  expect(api.noteSave).not.toHaveBeenCalled()
  d.type('a')
  d.type('ab')
  await vi.advanceTimersByTimeAsync(800)
  expect(disk?.text).toBe('ab')
  d.type('abc')
  await d.flush()
  expect(disk?.text).toBe('abc')
  await d.flush()
  expect(api.noteSave).toHaveBeenCalledTimes(2)
  expect(d.message).toBe('')
})

it('keeps words typed while a save is running', async () => {
  const d = new Draft(1, api)
  await d.load()
  d.type('a')
  const saving = d.flush()
  d.type('ab')
  await saving
  expect(disk?.text).toBe('ab')
})

it('keeps unsaved words when saving fails, even after leaving', async () => {
  const d = draftOf(7, api)
  await d.load()
  fail = true
  d.type('重要')
  await leave(d)
  expect(d.error).toContain('磁盘满了')
  expect(draftOf(7, api)).toBe(d)
  await d.load()
  expect(d.text).toBe('重要')
  fail = false
  await leave(d)
  expect(disk?.text).toBe('重要')
  expect(draftOf(7, api)).not.toBe(d)
})

it('does not overwrite with nothing; an emptied note goes to the bin on leaving', async () => {
  disk = { text: '写了很多', stamp: '5' }
  const d = new Draft(1, api)
  await d.load()
  d.type('')
  await vi.advanceTimersByTimeAsync(5000)
  expect(disk?.text).toBe('写了很多')
  await d.close()
  expect(api.noteClear).toHaveBeenCalledOnce()
  // 从没写过的，关掉时什么也不做
  const e = new Draft(2, api)
  await e.load()
  await e.close()
  expect(api.noteClear).toHaveBeenCalledOnce()
})

it('says so when the file changed elsewhere', async () => {
  disk = { text: 'a', stamp: '1' }
  const d = new Draft(1, api)
  await d.load()
  disk = { text: '记事本', stamp: '9' }
  d.type('b')
  await d.flush()
  expect(d.message).toBe('另存了')
})

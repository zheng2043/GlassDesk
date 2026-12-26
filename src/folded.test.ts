import { expect, test } from 'vitest'
import { isFolded, toggled } from './folded'

test('各个分区各记各的', () => {
  expect(isFolded({}, 'files')).toBe(false)
  const one = { folded: toggled({}, 'g1') }
  const two = { folded: toggled(one, 'g12') }
  expect(two.folded).toBe('g1,g12')
  expect(isFolded(two, 'g1')).toBe(true)
  expect(toggled(two, 'g1')).toBe('g12')
  expect(toggled(one, 'g1')).toBe('')
})

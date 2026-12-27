import { expect, it } from 'vitest'
import { chosen, inEdge } from './ai'

it('puts only what the user moved in an Edge window', () => {
  expect(inEdge({}, 'claude')).toBe(false)
  expect(inEdge({ ai_edge: 'chatgpt' }, 'chatgpt')).toBe(true)
  expect(inEdge({ ai_edge: 'chatgpt' }, 'claude')).toBe(false)
})

it('asks again when the saved choice no longer exists', () => {
  expect(chosen({ ai: 'chatgpt' })).toBe('chatgpt')
  expect(chosen({ ai: 'doubao' })).toBe('doubao')
  expect(chosen({ ai: 'deepseek' })).toBe('deepseek')
  expect(chosen({ ai: 'removed' })).toBeUndefined()
  expect(chosen({})).toBeUndefined()
})

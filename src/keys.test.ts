import { expect, it } from 'vitest'
import { accelerator, pretty } from './keys'

const press = (code: string, mods = '') => ({
  code,
  ctrlKey: mods.includes('c'),
  altKey: mods.includes('a'),
  shiftKey: mods.includes('s'),
  metaKey: mods.includes('m'),
})

it('builds accelerators the backend can parse', () => {
  expect(accelerator(press('KeyS', 'ca')).keys).toBe('Ctrl+Alt+KeyS')
  expect(accelerator(press('Digit1', 'cs')).keys).toBe('Ctrl+Shift+Digit1')
  expect(accelerator(press('F8')).keys).toBe('F8')
})

it('waits while only modifiers are down', () => {
  expect(accelerator(press('ControlLeft', 'c'))).toEqual({})
  expect(accelerator(press('AltRight', 'ca'))).toEqual({})
})

it('explains what cannot be used', () => {
  for (const p of [press('KeyA'), press('KeyA', 's'), press('KeyA', 'cm'), press('F12', 'c'), press('CapsLock', 'c')]) {
    expect(accelerator(p).keys).toBeUndefined()
    expect(accelerator(p).problem).toBeTruthy()
  }
})

it('shows keys the way people read them', () => {
  expect(pretty('Ctrl+Alt+Space')).toBe('Ctrl + Alt + 空格')
  expect(pretty('Ctrl+Alt+KeyS')).toBe('Ctrl + Alt + S')
  expect(pretty('')).toBe('未设置')
})

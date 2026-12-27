import { expect, it } from 'vitest'
import { glassStyle, prefersDark } from './glass'

const over = (darkest: number, brightest: number, dark: boolean, clarity = 0.8) =>
  glassStyle({ image: 'x', darkest, brightest, wide: null, beside: null }, dark, clarity)
/** WCAG 对比度，都是灰度 */
const lum = (v: number) => ((v / 255 + 0.055) / 1.055) ** 2.4
const contrast = (a: number, b: number) => (Math.max(lum(a), lum(b)) + 0.05) / (Math.min(lum(a), lum(b)) + 0.05)

it('stays clear when the desktop is already easy to read on', () => {
  expect(Number(over(5, 90, true)['--dim-view'])).toBe(1)
  expect(Number(over(5, 90, true)['--veil-a'])).toBeLessThan(0.15)
  expect(Number(over(200, 255, false)['--veil-a'])).toBeLessThan(0.15)
})

it('keeps main text at 4.5:1 or better on any desktop, however clear it is set', () => {
  for (const [lo, hi] of [[0, 255], [255, 255], [0, 0], [90, 180]]) {
    const d = over(lo, hi, true, 1)
    expect(contrast(244, hi * Number(d['--dim-view']))).toBeGreaterThan(4.5)
    const l = over(lo, hi, false, 1)
    const a = Number(l['--veil-a'])
    expect(contrast(22, lo * (1 - a) + 250 * a)).toBeGreaterThan(4.5)
  }
})

it('falls back to a solid colour without a backdrop', () => {
  expect(glassStyle(null, true, 0.8)).toEqual({})
})

it('picks the glass that changes the desktop least', () => {
  const pick = (darkest: number, brightest: number) => prefersDark({ darkest, brightest })
  expect(pick(0, 60)).toBe(true)
  expect(pick(5, 190)).toBe(true)
  expect(pick(190, 255)).toBe(false)
})

import { expect, test } from 'vitest'
import { clampMove } from './clamp'

test('拖到屏幕边上就停住', () => {
  const window = { x: 0, y: 0, w: 1600, h: 900 }
  const panel = { x: 1172, y: 90, w: 408, h: 720 }
  expect(clampMove(panel, window, 300, 0)).toEqual([0, 0])
  expect(clampMove(panel, window, -500, 30)).toEqual([-500, 30])
  expect(clampMove(panel, window, -5000, -5000)).toEqual([-1152, -70])
  expect(clampMove(panel, window, 0, 5000)).toEqual([0, 70])
  // 比屏幕还高的，上下动不了
  expect(clampMove({ ...panel, y: 20, h: 900 }, window, 0, 50)).toEqual([0, 0])
})

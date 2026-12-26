import { expect, it } from 'vitest'
import { longPlaytime, parseHours, playtime } from './playtime'

it('shows time the way people say it', () => {
  expect([0, 59, 60, 3599, 3600, 45_300, 359_999, 360_000].map(playtime)).toEqual(['0 分钟', '0 分钟', '1 分钟', '59 分钟', '1 小时', '12.5 小时', '99.9 小时', '100 小时'])
})

it('shows the day to the minute', () => {
  expect([0, 119, 3600, 5040, 36_059].map(longPlaytime)).toEqual(['0 分钟', '1 分钟', '1 小时', '1 小时 24 分钟', '10 小时'])
})

it('reads hours to add or take away', () => {
  expect(['2', '1.5', ' -0.5 ', '', 'abc', '0', '99999'].map(parseHours)).toEqual([120, 90, -30, null, null, null, null])
})

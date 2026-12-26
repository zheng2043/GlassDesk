import type { Backdrop } from './backend'

/** 深色主题下，背景最亮处压到这个亮度以内，白字才看得清。 */
const DARK_LIMIT = 110
/** 浅色主题下，背景最暗处要提到这个亮度以上，黑字才看得清。 */
const LIGHT_LIMIT = 158

const dimFor = (b: Backdrop) => Math.min(1, DARK_LIMIT / Math.max(1, b.brightest))
const liftFor = (b: Backdrop) => Math.max(0, (LIGHT_LIMIT - b.darkest) / (250 - b.darkest))

/** 深浅自动选择时，用对背景改动更小的那一种：亮的桌面配浅色玻璃，暗的配深色玻璃，两边都不用盖灰。 */
export const prefersDark = (b: Backdrop) => 1 - dimFor(b) <= liftFor(b)

/**
 * 尽量通透，只在背景太亮或太暗时处理：深色主题把背景整体调暗，保留画面层次，不盖灰；
 * 浅色主题只能叠一层白。`clarity` 从 0 到 1，越大越透。
 */
export function glassStyle(b: Backdrop | null, dark: boolean, clarity: number): Record<string, string> {
  if (!b) return {}
  const base = (1 - Math.min(1, Math.max(0, clarity))) * 0.6
  return {
    '--view': `url("${b.image}")`,
    '--dim-view': dark ? dimFor(b).toFixed(3) : '1',
    '--veil-a': (dark ? base : Math.max(base, liftFor(b))).toFixed(3),
  }
}

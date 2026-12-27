import type { Backdrop, Light } from './backend'

/** 深色主题下，背景最亮处压到这个亮度以内，白字才看得清。 */
const DARK_LIMIT = 110
/** 浅色主题下，背景最暗处要提到这个亮度以上，黑字才看得清。 */
const LIGHT_LIMIT = 158

const dimFor = (b: Light) => Math.min(1, DARK_LIMIT / Math.max(1, b.brightest))
const liftFor = (b: Light) => Math.max(0, (LIGHT_LIMIT - b.darkest) / (250 - b.darkest))

/** 深浅自动选择时，用对背景改动更小的那一种：亮的桌面配浅色玻璃，暗的配深色玻璃，两边都不用盖灰。 */
export const prefersDark = (b: Light) => 1 - dimFor(b) <= liftFor(b)

/**
 * 尽量通透，只在背景太亮或太暗时处理：深色主题把背景整体调暗，保留画面层次，不盖灰；
 * 浅色主题只能叠一层白。`clarity` 从 0 到 1，越大越透。
 */
export function glassStyle(b: Backdrop | null, dark: boolean, clarity: number, at: Light | null = b): Record<string, string> {
  if (!b || !at) return {}
  return { '--view': `url("${b.image}")`, ...tone(at, dark, clarity, '') }
}

function tone(at: Light, dark: boolean, clarity: number, name: string): Record<string, string> {
  const base = (1 - Math.min(1, Math.max(0, clarity))) * 0.6
  return {
    [`--dim-view${name}`]: dark ? dimFor(at).toFixed(3) : '1',
    [`--veil-a${name}`]: (dark ? base : Math.max(base, liftFor(at))).toFixed(3),
  }
}

/** 连成一整块时，每一块按自己背后的亮度处理：面板平时、变大后，和旁边的 AI。 */
export function gooStyle(b: Backdrop | null, dark: boolean, clarity: number): Record<string, string> {
  if (!b) return {}
  return { '--view': `url("${b.image}")`, ...tone(b, dark, clarity, '-n'), ...tone(b.wide ?? b, dark, clarity, '-w'), ...tone(b.beside ?? b, dark, clarity, '-b') }
}

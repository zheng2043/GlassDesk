import { expect, test } from 'vitest'
import db from '../src-tauri/crates/core/src/db.rs?raw'
import mock from './dev/mock.ts?raw'

const files = import.meta.glob<string>(['./**/*.{ts,tsx}', '../src-tauri/src/*.rs', '!./**/*.test.ts'], { query: '?raw', import: 'default', eager: true })
const keys = [...db.match(/SETTING_KEYS: &\[&str\] = &\[([^\]]+)\]/)![1].matchAll(/"([^"]+)"/g)].map((m) => m[1])

test('应用里写的每一项设置，后台都认得', () => {
  const all = Object.values(files).join('\n')
  // set('edge', …)，和 dock.rs 里一次写几项的那一行
  const written = [...all.matchAll(/\bset\(\s*['"]([a-z_.]+)['"]/g), ...(all.match(/for \(key, value\) in \[.+\]/)?.[0] ?? '').matchAll(/\("([a-z_]+)"/g)].map((m) => m[1])
  expect(written).toEqual(expect.arrayContaining(['edge', 'theme', 'pill_pos', 'pill_monitor']))
  expect(written.filter((k) => !keys.includes(k))).toEqual([])
})

test('浏览器里的演示和真的后台认得一样的设置', () => {
  expect(mock.match(/const KEYS =\s*'([^']+)'/)![1].split(' ')).toEqual(keys)
})

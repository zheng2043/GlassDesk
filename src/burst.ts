/** 气泡破裂：外圈碎成几段弧，带着小水珠往外散，散开就没了。返回一段 SVG，全部按时间算出来。 */
const mix = (a: number, b: number, t: number) => a + (b - a) * t
const out = (t: number) => 1 - (1 - t) ** 3

const spot = (cx: number, cy: number, r: number, deg: number) => {
  const a = (deg * Math.PI) / 180
  return `${(cx + r * Math.cos(a)).toFixed(2)} ${(cy + r * Math.sin(a)).toFixed(2)}`
}
/** 从 `from` 度顺时针画到 `to` 度的一段弧，0 度在右边 */
export const arc = (cx: number, cy: number, r: number, from: number, to: number) =>
  `M${spot(cx, cy, r, from)}A${r.toFixed(2)} ${r.toFixed(2)} 0 ${to - from > 180 ? 1 : 0} 1 ${spot(cx, cy, r, to)}`

/** 外圈从这些角度裂开，长短不一才自然 */
const CUTS = [0, 58, 92, 141, 178, 236, 262, 317]
const DROPS = 13

/** `k` 从 0 走到 1；`seed` 不同，碎的样子就不同。 */
export function burst(cx: number, cy: number, r: number, k: number, seed: number): string {
  if (k <= 0 || k >= 1) return ''
  const e = out(k)
  let s = ''
  CUTS.forEach((cut, i) => {
    const wide = (CUTS[(i + 1) % CUTS.length] + 360 - cut) % 360
    const long = (wide - 8) * (1 - e) ** 0.8
    if (long < 1.5) return
    const from = cut + seed * 23 + 4 + (wide - 8 - long) * (i % 2 ? 0.15 : 0.85)
    const d = arc(cx, cy + 5 * k * k, r * (1 + (0.2 + 0.11 * (i % 3)) * e), from, from + long)
    s += `<path d="${d}" stroke="#dce9f8" stroke-opacity="${(0.3 * (1 - k)).toFixed(3)}" stroke-width="${mix(5, 2, k).toFixed(2)}" filter="url(#burst-soft)"/>`
    s += `<path d="${d}" stroke="#f0f6fe" stroke-opacity="${(0.85 * (1 - k)).toFixed(3)}" stroke-width="${mix(1.5, 0.7, k).toFixed(2)}"/>`
  })
  for (let i = 0; i < DROPS; i++) {
    const [x, y] = spot(cx, cy + 7 * k * k, r * (0.98 + (0.42 + 0.05 * ((i * 7) % 5)) * e), (i * 360) / DROPS + seed * 31 + (i % 4) * 6).split(' ')
    const size = Math.max(0.3, (r * 0.05 + ((i * 5) % 4) * 0.45) * (1 - 0.6 * k))
    s += `<circle cx="${x}" cy="${y}" r="${size.toFixed(2)}" fill="#cfe0f4" fill-opacity="${(0.42 * (1 - k)).toFixed(3)}" stroke="#eef5fd" stroke-opacity="${(0.75 * (1 - k)).toFixed(3)}" stroke-width="0.6"/>`
  }
  return `<g fill="none" stroke-linecap="round">${s}</g>`
}

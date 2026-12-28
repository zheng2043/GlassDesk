/** 导航和小按钮之间的变形，只算位置，不碰页面。t 是毫秒。单位都是像素 */
export interface Move {
  /** 考试条左边让出多少 */
  strip: number
  x: number
  y: number
  w: number
  h: number
  /** 导航的图标、小按钮的图标各有多清楚 */
  icons: number
  mini: number
}
export const OPEN = 760
export const SHUT = 520
const at = (t: number, a: number, b: number) => Math.min(1, Math.max(0, (t - a) / (b - a)))
const mix = (a: number, b: number, k: number) => a + (b - a) * k
const io = (k: number) => k * k * (3 - 2 * k)
const out = (k: number) => 1 - (1 - k) ** 3
/** 压缩过的弹簧松开：先冲过头一点，再回到位 */
const spring = (k: number) => (k >= 1 ? 1 : 1 - Math.exp(-6.2 * k) * Math.cos(8.4 * k))

/** 小按钮变回导航：考试条往左挤，按钮像气球一样被挤到下面、压扁，再弹开 */
export function opening(t: number, W: number): Move {
  const squeeze = io(at(t, 0, 170))
  const drop = at(t, 170, 300) ** 1.7
  const flat = out(at(t, 296, 380))
  const strip = t < 300 ? mix(64, 38, squeeze) : mix(38, 0, out(at(t, 300, 480)))
  let w = mix(54, 26, squeeze)
  let h = mix(38, 53, squeeze)
  h = mix(h, 40, drop)
  w = mix(w, 92, flat)
  h = mix(h, 15, flat)
  const s = spring(at(t, 380, OPEN))
  w = mix(w, W, s)
  h = mix(h, 68, s)
  const over = Math.max(0, w - W)
  w = W + Math.min(over * 0.12, 9) - Math.max(0, W - w)
  return { strip, x: over ? -(w - W) / 2 : 0, y: mix(0, 50, drop), w, h, icons: io(at(t, 440, 620)), mini: 1 - at(t, 270, 360) }
}

/** 导航收成小按钮：考试条先让开，导航压成一小团，再升上去鼓起来 */
export function shutting(t: number, W: number): Move {
  const press = io(at(t, 0, 190))
  const rise = io(at(t, 200, 320))
  const puff = spring(at(t, 310, SHUT))
  let w = mix(W, 60, press)
  let h = mix(68, 18, press)
  w = mix(w, 32, rise)
  h = mix(h, 44, rise)
  w = mix(w, 54, puff)
  h = mix(h, 38, puff)
  return { strip: mix(0, 64, io(at(t, 20, 195))), x: 0, y: mix(50, 0, rise), w, h, icons: 1 - at(t, 0, 90), mini: at(t, 290, 400) }
}

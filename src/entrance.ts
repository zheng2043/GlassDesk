import { useLayoutEffect, useRef, useState, type RefObject } from 'react'
import { BIG, examAt, PILL, SMALL } from './Ball'
import { backend, type Block, type Blocks } from './backend'
import { burst } from './burst'
import { outline, type Shape } from './goo'

/** 展开要多久 */
const GROW = 600
/** 缩回气泡要多久。后台等这么久就把挂件放出来，见 dock.rs 的 `SHRINK` */
const SHUT = 330

const still = matchMedia('(prefers-reduced-motion: reduce)')
const mix = (a: number, b: number, t: number) => a + (b - a) * t
const part = (t: number, a: number, z: number) => Math.min(1, Math.max(0, (t - a) / (z - a)))
const ease = (t: number) => t * t * (3 - 2 * t)
const out = (t: number) => 1 - (1 - t) ** 3
const spring = (t: number) => (t >= 1 ? 1 : 1 - Math.exp(-6.2 * t) * Math.cos(6.6 * t))

interface Parts {
  stage: RefObject<HTMLDivElement | null>
  panel: RefObject<HTMLElement | null>
  ai: RefObject<HTMLDivElement | null>
  /** 和挂件一样的气泡，破裂前、缩回来以后各露一下 */
  door: RefObject<HTMLDivElement | null>
  /** 碎片画在这里 */
  bits: RefObject<SVGGElement | null>
}
export interface Opening {
  /** 第几次展开 */
  turn: number
  open: boolean
  /** 从挂件展开时，气泡是不是飘在外面；没有挂件时为空 */
  floating: boolean | null
}

/** 展开时气泡破裂，面板从那里长出来；收起时面板缩回成气泡，交给挂件靠到边上。返回长出来停稳了没有。 */
export function useEntrance(now: Opening, blocks: Blocks | null, left: boolean, at: Shape, parts: Parts, paint: () => void, ready: boolean): boolean {
  const [rested, setRested] = useState(false)
  const { turn, open } = now
  const world = useRef({ now, blocks, left, at, paint })
  world.current = { now, blocks, left, at, paint }
  const shown = useRef(false)

  useLayoutEffect(() => {
    const stage = parts.stage.current
    const { blocks, now, left, at } = world.current
    if (!ready || !stage || !blocks) return
    const door = parts.door.current!
    const bits = parts.bits.current!
    const face = door.firstElementChild as SVGSVGElement
    let frame = 0
    let later = 0
    let live = true
    const play = (step: (t: number) => boolean) => {
      const from = performance.now()
      const tick = (time: number) => {
        if (live && step(Math.max(0, time - from))) frame = requestAnimationFrame(tick)
      }
      frame = requestAnimationFrame(tick)
    }
    /** 动画用过的样式都拿掉 */
    const clear = () => {
      stage.removeAttribute('data-shutting')
      for (const k of ['transform', 'transform-origin', 'opacity', '--z', '--origin', '--say', '--fade']) stage.style.removeProperty(k)
      for (const el of [parts.panel.current, parts.ai.current]) el?.style.removeProperty('clip-path')
      door.removeAttribute('data-on')
      for (const k of ['opacity', '--say', '--squash']) door.style.removeProperty(k)
      face.removeAttribute('data-popped')
      bits.innerHTML = ''
    }
    const place = (floating: boolean) => {
      door.style.left = `${blocks.ball.x - PILL.w / 2}px`
      door.style.top = `${blocks.ball.y - BIG.y}px`
      door.style.setProperty('--f', floating ? '1' : '0')
      door.setAttribute('data-on', '')
    }

    const grow = () => {
      clear()
      world.current.paint()
      const floating = now.floating
      if (still.matches) {
        stage.removeAttribute('data-gone')
        setRested(true)
        return void backend.drawn()
      }
      const [x, y] = [floating === false ? blocks.ball.rest : blocks.ball.x, blocks.ball.y]
      const edge = blocks.ball.x + (left ? -PILL.w / 2 : PILL.w / 2)
      const small = edge + (left ? 1 : -1) * examAt(!!floating)
      const ball = floating !== null
      const exam = ball && !!face.querySelector('[data-section=exams]')
      if (ball) place(floating)
      stage.style.transformOrigin = `${x}px ${y}px`
      stage.style.setProperty('--origin', `${x}px ${y}px`)
      // 面板被拖到远处时从更小开始，看得出是从气泡里出来的
      const far = Math.hypot(blocks.narrow.x + blocks.narrow.w / 2 - x, blocks.narrow.y + blocks.narrow.h / 2 - y)
      const least = mix(0.62, 0.3, part(far, 500, 1300))
      const step = (t: number) => {
        // 没有气泡可以破，就直接长出来
        if (!ball) t += 110
        if (t >= GROW) {
          clear()
          stage.removeAttribute('data-gone')
          setRested(true)
          return false
        }
        if (ball) {
          door.style.setProperty('--squash', t < 90 ? (0.05 * ease(part(t, 0, 70))).toFixed(3) : '0')
          door.style.setProperty('--say', (1 - part(t, 40, 90)).toFixed(3))
          if (t >= 90) face.dataset.popped = t >= 140 ? 'both' : 'big'
          bits.innerHTML = burst(x, y, BIG.r, part(t, 90, 430), 2) + (exam ? burst(small, y + SMALL.y - BIG.y, SMALL.r, part(t, 140, 430), 5) : '')
        }
        if (t >= 130) {
          const z = mix(least, 1, spring(part(t, 130, 560)))
          stage.style.transform = `scale(${z.toFixed(4)})`
          stage.style.setProperty('--z', z.toFixed(4))
          stage.style.opacity = out(part(t, 130, 330)).toFixed(3)
          stage.removeAttribute('data-gone')
        }
        return true
      }
      if (!ball) return play(step)
      // 气泡先画出来，挂件收走了再破
      frame = requestAnimationFrame(() => void backend.drawn().then(() => live && play(step)))
    }

    const shrink = () => {
      clear()
      world.current.paint()
      if (still.matches) return stage.setAttribute('data-gone', '')
      const { ball } = blocks
      const from = [at === 'below' ? blocks.wide : blocks.narrow, ...(at === 'side' && blocks.beside ? [blocks.beside] : [])]
      place(true)
      stage.setAttribute('data-shutting', '')
      stage.setAttribute('data-goo', '')
      const all = stage.querySelectorAll('.goo path:not(.goo-bits *)')
      play((t) => {
        if (t >= SHUT) {
          stage.setAttribute('data-gone', '')
          clear()
          // 挂件从这个气泡接过去，窗口收走以前它还要在
          place(true)
          world.current.paint()
          later = window.setTimeout(clear, 300)
          return false
        }
        const [w, h, round] = [ease(part(t, 0, SHUT)), ease(part(t, 0, 300)), ease(part(t, 60, 300))]
        const boxes = from.map((b) => {
          const now = { x0: mix(b.x, ball.x - BIG.r, w), x1: mix(b.x + b.w, ball.x + BIG.r, w), y0: mix(b.y, ball.y - BIG.r, h), y1: mix(b.y + b.h, ball.y + BIG.r, h) }
          return { ...now, r: mix(30, Math.min(now.x1 - now.x0, now.y1 - now.y0) / 2, round) }
        })
        const d = outline({ boxes, k: mix(1, 24, part(t, 0, 100)) })
        stage.style.setProperty('--outline', `path("${d}")`)
        all.forEach((e) => e.setAttribute('d', d))
        // 里面的内容不露到外面，很快淡掉
        cut(parts.panel.current, boxes[0])
        if (boxes[1]) cut(parts.ai.current, boxes[1])
        stage.style.setProperty('--say', (1 - part(t, 0, 110)).toFixed(3))
        const swap = ease(part(t, 210, 320))
        stage.style.setProperty('--fade', (1 - swap).toFixed(3))
        door.style.opacity = swap.toFixed(3)
        return true
      })
    }

    setRested(false)
    if (open) grow()
    else if (shown.current) shrink()
    shown.current = open
    return () => {
      live = false
      cancelAnimationFrame(frame)
      clearTimeout(later)
    }
  }, [turn, open, ready, parts])
  return rested
}

/** 只留下元素在这个框里面的部分 */
function cut(el: HTMLElement | null, b: { x0: number; x1: number; y0: number; y1: number; r: number }) {
  if (!el) return
  const me: Block = { x: el.offsetLeft, y: el.offsetTop, w: el.offsetWidth, h: el.offsetHeight }
  const side = [b.y0 - me.y, me.x + me.w - b.x1, me.y + me.h - b.y1, b.x0 - me.x].map((v) => `${Math.max(0, v).toFixed(1)}px`)
  el.style.clipPath = `inset(${side.join(' ')} round ${b.r.toFixed(1)}px)`
}

import { useEffect, useRef, type ComponentType, type KeyboardEvent, type PointerEvent, type SVGProps } from 'react'

export interface NavItem<T extends string> {
  id: T
  label: string
  Icon: ComponentType<SVGProps<SVGSVGElement>>
}

/** 没有鼠标时，停在选中项上的光稍暗一些 */
const REST = 0.72
const still = matchMedia('(prefers-reduced-motion: reduce)')

/**
 * 聚光追踪导航：柔和的光束跟着鼠标走，离开后回到选中的一项；照到的图标升起并亮出名字。
 * 位置和亮度直接写进 CSS 变量，不经过 React 渲染，所以移动鼠标时不会重绘整个面板。
 */
export function SpotlightNav<T extends string>(props: { items: NavItem<T>[]; active: T | null; onSelect: (id: T) => void }) {
  const { items, active, onSelect } = props
  const bar = useRef<HTMLDivElement>(null)
  const light = useRef({ x: 0, power: 0, toX: 0, toPower: 0, frame: 0, last: 0, placed: false })

  const paint = () => {
    const el = bar.current
    if (!el) return
    const { x, power } = light.current
    el.style.setProperty('--x', `${x.toFixed(1)}px`)
    el.style.setProperty('--power', power.toFixed(3))
    for (const b of el.querySelectorAll<HTMLElement>('[role=tab]')) {
      const far = Math.abs(b.offsetLeft + b.offsetWidth / 2 - x) / b.offsetWidth
      const near = Math.max(0, 1 - far * 1.15)
      // 平滑一下，灯经过时图标不是直上直下
      b.style.setProperty('--near', (near * near * (3 - 2 * near) * Math.min(1, power / REST)).toFixed(3))
    }
  }

  const aim = (x: number, power: number) => {
    const l = light.current
    l.toX = x
    l.toPower = power
    if (still.matches || !l.placed) {
      Object.assign(l, { x, power, placed: true })
      paint()
      return
    }
    if (l.frame) return
    l.last = performance.now()
    const step = (now: number) => {
      const dt = Math.min(Math.max(0, now - l.last), 40)
      l.last = now
      // 按时间衰减，60Hz 和 144Hz 屏幕上手感一致
      l.x += (l.toX - l.x) * (1 - Math.exp(-dt / 55))
      l.power += (l.toPower - l.power) * (1 - Math.exp(-dt / 90))
      const done = Math.abs(l.toX - l.x) < 0.3 && Math.abs(l.toPower - l.power) < 0.005
      if (done) Object.assign(l, { x: l.toX, power: l.toPower })
      paint()
      l.frame = done ? 0 : requestAnimationFrame(step)
    }
    l.frame = requestAnimationFrame(step)
  }

  const rest = () => {
    const el = bar.current?.querySelector<HTMLElement>('[aria-selected=true]')
    if (el) aim(el.offsetLeft + el.offsetWidth / 2, REST)
    else aim(light.current.toX, 0)
  }

  useEffect(rest, [active])
  // 导航缩小、展开时，光直接跟住选中的一项
  useEffect(() => {
    const see = new ResizeObserver(() => {
      const el = bar.current?.querySelector<HTMLElement>('[aria-selected=true]')
      if (!el) return
      const x = el.offsetLeft + el.offsetWidth / 2
      Object.assign(light.current, { x, toX: x, power: REST, toPower: REST })
      paint()
    })
    see.observe(bar.current!)
    return () => see.disconnect()
  }, [])
  useEffect(() => {
    const l = light.current
    return () => {
      cancelAnimationFrame(l.frame)
      l.frame = 0
    }
  }, [])

  const follow = (e: PointerEvent) => aim(e.clientX - bar.current!.getBoundingClientRect().left, 1)

  const onKeyDown = (e: KeyboardEvent) => {
    const step = { ArrowRight: 1, ArrowLeft: -1 }[e.key]
    if (!step) return
    e.preventDefault()
    const from = Math.max(0, items.findIndex((i) => i.id === active))
    const next = (from + step + items.length) % items.length
    onSelect(items[next].id)
    bar.current!.querySelectorAll<HTMLElement>('[role=tab]')[next].focus()
  }

  return (
    <div ref={bar} role="tablist" aria-label="功能" className="spot" onPointerMove={follow} onPointerLeave={rest} onKeyDown={onKeyDown}>
      <div className="spot-beam" aria-hidden />
      <div className="spot-rim" aria-hidden />
      {items.map(({ id, label, Icon }, i) => (
        <button
          key={id}
          role="tab"
          data-tab={id}
          aria-selected={id === active}
          aria-label={label}
          tabIndex={id === active || (active === null && i === 0) ? 0 : -1}
          onClick={() => onSelect(id)}
        >
          <Icon />
          <span aria-hidden>{label}</span>
        </button>
      ))}
    </div>
  )
}

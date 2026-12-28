import type { ReactNode, Ref } from 'react'
import { mostUrgent, timeLeft } from './assignments'
import type { AppState, Assignment, Exam } from './backend'
import { arc } from './burst'
import { daysLeft, isOver, KINDS } from './exams'
import { headline, phaseOf, pillText } from './week'

/** 挂件窗口的大小，和后台 geometry.rs 里的一致 */
export const PILL = { w: 76, h: 108 }
/** 圆气泡的中心和大小；考试的小气泡 */
export const BIG = { y: 37, r: 29 }
export const SMALL = { y: 82.5, r: 17 }
/** 各样东西离屏幕边多远：靠在边上时、飘出来以后 */
const FROM_EDGE = { ball: [9.7, 38], text: [17.4, 38], exam: [15, 30], due: [35, 60] } as const

export interface Look {
  label: string
  value: string
  exam: Exam | null
  days: number
  due: Assignment | null
  /** 读屏软件念的 */
  says: string
}

/** 气泡上现在该写什么 */
export function lookOf(state: AppState | null, now: Date): Look {
  const { phase } = phaseOf(now, state?.sem ?? null, state?.next ?? null)
  // 一周内最近的一场考试
  const exam = state?.exams.find((e) => !isOver(e, now) && daysLeft(e, now) <= 7) ?? null
  const due = (state && mostUrgent(state.assignments, now)) ?? null
  const days = exam ? daysLeft(exam, now) : 0
  const says = [headline(phase), exam && `${exam.course} ${KINDS[exam.kind]} ${days ? `还有 ${days} 天` : '今天考'}`, due && `${due.course} ${due.name || '作业'}，${timeLeft(due, now)}`]
  return { ...pillText(phase, now), exam, days, due, says: says.filter(Boolean).join('，') }
}

/** 小气泡离屏幕边多远，展开时在同一个地方破裂 */
export const examAt = (out: boolean) => FROM_EDGE.exam[out ? 1 : 0]

/**
 * 圆气泡，外加考试的小气泡和作业的感叹号。
 *
 * 飘出来多少由 `--f` 决定，0 是靠在屏幕边上藏着三分之一，1 是整个飘出来。没人碰它时这里什么都不动。
 */
export function Ball({ look, left, ref }: { look: Look; left: boolean; ref?: Ref<SVGSVGElement> }) {
  const at = (d: number) => (left ? d : PILL.w - d)
  /** 跟着飘的一组，里面的东西都以 0 为中心 */
  const slide = (k: keyof typeof FROM_EDGE, children: ReactNode, more = {}) => {
    const [a, b] = FROM_EDGE[k].map(at)
    return <g data-part={k} style={{ transform: `translateX(calc(${a}px + ${(b - a).toFixed(2)}px * var(--f)))` }} {...more}>{children}</g>
  }
  const { label, value, exam, days, due } = look
  const long = value.length > 2
  return (
    <svg className="ball" ref={ref} viewBox={`0 0 ${PILL.w} ${PILL.h}`} width={PILL.w} height={PILL.h} aria-hidden>
      <defs>
        <radialGradient id="ball-fill">
          <stop offset="0" stopColor="#141c28" stopOpacity="0.52" />
          <stop offset="0.62" stopColor="#1a2431" stopOpacity="0.4" />
          <stop offset="0.87" stopColor="#8ea4c0" stopOpacity="0.17" />
          <stop offset="1" stopColor="#dfeaf8" stopOpacity="0.34" />
        </radialGradient>
        <linearGradient id="ball-rim" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0" stopColor="#eaf2fc" stopOpacity="0.66" />
          <stop offset="0.42" stopColor="#dfeaf8" stopOpacity="0.3" />
          <stop offset="0.7" stopColor="#dfeaf8" stopOpacity="0.26" />
          <stop offset="1" stopColor="#eaf2fc" stopOpacity="0.54" />
        </linearGradient>
        <linearGradient id="ball-tint" x1="0" y1="1" x2="1" y2="0">
          <stop offset="0" stopColor="#a9d4ff" stopOpacity="0.34" />
          <stop offset="0.5" stopColor="#d9c9ff" stopOpacity="0.08" />
          <stop offset="1" stopColor="#bff0ea" stopOpacity="0.28" />
        </linearGradient>
        <filter id="ball-soft" x="-60%" y="-60%" width="220%" height="220%">
          <feGaussianBlur stdDeviation="1.1" />
        </filter>
        <filter id="ball-shade" x="-40%" y="-40%" width="180%" height="180%">
          <feGaussianBlur stdDeviation="2.6" />
        </filter>
      </defs>
      {slide('ball', <Glass y={BIG.y} r={BIG.r} />)}
      {slide(
        'text',
        <>
          <text className="ball-label" y={BIG.y - 8} data-long={label.length > 4 || undefined}>{label}</text>
          <text className="ball-value" y={BIG.y + (long ? 8.6 : 10.8)} data-long={long || undefined}>{value}</text>
        </>,
      )}
      {exam &&
        slide(
          'exam',
          <>
            <Glass y={SMALL.y} r={SMALL.r} />
            {Array.from({ length: 7 }, (_, i) => {
              const from = -82 + (i * 360) / 7
              return <path key={i} d={arc(0, SMALL.y, SMALL.r - 3.1, from, from + 360 / 7 - 16)} fill="none" stroke="#eef4fc" strokeOpacity={i < days ? 0.62 : 0.13} strokeWidth="1.25" strokeLinecap="round" />
            })}
            <text y={SMALL.y - 3.6} fontSize="6.4" fillOpacity="0.86">考</text>
            {days > 0 ? (
              <>
                <text x="-2.6" y={SMALL.y + 7.6} fontSize="12">{days}</text>
                <text x="4.9" y={SMALL.y + 7.1} fontSize="6.6" fillOpacity="0.92">天</text>
              </>
            ) : (
              <text y={SMALL.y + 5.6} fontSize="8.4">今天</text>
            )}
          </>,
          { 'data-section': 'exams' },
        )}
      {due &&
        slide(
          'due',
          <g className="ball-due">
            <circle r="7.6" fill="#e5483f" />
            <text y="3.8" fontSize="10.5">!</text>
          </g>,
          { 'data-section': 'assignments' },
        )}
    </svg>
  )
}

/** 一个透明的气泡：中间暗一点托住字，边上一圈薄薄的光 */
function Glass({ y, r }: { y: number; r: number }) {
  return (
    <g className="ball-glass" style={{ transformOrigin: `0 ${y}px` }}>
      <circle cy={y + 1.6} r={r - 1} fill="none" stroke="#0a101a" strokeOpacity="0.34" strokeWidth="2.8" filter="url(#ball-shade)" />
      <circle cy={y} r={r} fill="url(#ball-fill)" />
      <circle cy={y} r={r - 2} fill="none" stroke="url(#ball-tint)" strokeWidth="3" filter="url(#ball-soft)" />
      <circle cy={y} r={r - 0.5} fill="none" stroke="url(#ball-rim)" strokeWidth="1" />
      <path d={arc(0, y, r * 0.83, 202, 250)} fill="none" stroke="#e6f0fc" strokeOpacity="0.36" strokeWidth={r * 0.085} strokeLinecap="round" filter="url(#ball-soft)" />
      <path d={arc(0, y, r * 0.87, 30, 62)} fill="none" stroke="#e6f0fc" strokeOpacity="0.2" strokeWidth={r * 0.05} strokeLinecap="round" filter="url(#ball-soft)" />
    </g>
  )
}

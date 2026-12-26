import { useEffect, type PointerEvent } from 'react'
import { mostUrgent, timeLeft, urgency } from './assignments'
import { backend, useAppState, useNow, type Assignment } from './backend'
import { daysLeft, isOver } from './exams'
import { headline, phaseOf, pillText } from './week'

const dueLabel = (a: Assignment, now: Date) => `${a.course} ${a.name || '作业'}，${timeLeft(a, now)}`

export function Pill() {
  const now = useNow()
  const state = useAppState(now)
  const status = phaseOf(now, state?.sem ?? null, state?.next ?? null).phase
  const { label, value } = pillText(status, now)
  const edge = state?.settings.edge === 'left' ? 'left' : 'right'
  // 一周内最近的一场考试
  const exam = state?.exams.find((e) => !isOver(e, now) && daysLeft(e, now) <= 7)
  const due = state && mostUrgent(state.assignments, now)

  // 拖着文件碰到挂件就展开，这样可以直接放进面板
  useEffect(() => backend.onFileDrag((e) => e.type === 'over' && backend.openPanel(false)), [])

  const press = (e: PointerEvent) => {
    if (e.button !== 0) return
    // 点到图标或考试上，直接打开对应的那一页
    backend.press((e.target as HTMLElement).closest<HTMLElement>('[data-section]')?.dataset.section ?? null)
  }
  return (
    <button
      className="pill"
      data-edge={edge}
      title="点击展开，按住可以拖动"
      aria-label={[`展开 GlassDesk，${headline(status)}`, due && dueLabel(due, now)].filter(Boolean).join('，')}
      onPointerDown={press}
      // 没有经过鼠标的点击，例如读屏软件触发的
      onClick={(e) => e.detail === 0 && backend.openPanel(true)}
    >
      <span className="pill-body">
        <span className="pill-label">{label}</span>
        <span className="pill-value" data-long={value.length > 2 || undefined}>{value}</span>
        {exam && (
          <span className="pill-exam" data-section="exams" data-exam={exam.kind}>
            {daysLeft(exam, now) === 0 ? '今天考' : `考 ${daysLeft(exam, now)}天`}
          </span>
        )}
      </span>
      {due && (
        <span className="pill-due" data-section="assignments" data-level={urgency(due, now)} title={dueLabel(due, now)}>
          !
        </span>
      )}
    </button>
  )
}

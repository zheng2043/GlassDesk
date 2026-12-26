import type { Exam } from './backend'
import { countdown, KINDS, loopOf } from './exams'
import { Plus } from './icons'
import { Strip } from './Strip'

/** `holiday`：假期里没有考试，这里留一个添加提醒的入口 */
export function ExamStrip({ exams, now, open, holiday, onOpen }: { exams: Exam[]; now: Date; open: boolean; holiday: boolean; onOpen: () => void }) {
  const list = loopOf(exams, now)
  if (!list.length) {
    return (
      <button className="strip strip-empty" onClick={onOpen}>
        <Plus width={16} height={16} />
        {holiday ? '添加提醒' : '添加考试提醒'}
      </button>
    )
  }
  const items = list.map((e) => ({
    key: e.id!,
    exam: e.kind,
    row: (
      <>
        <b>{KINDS[e.kind]}</b>
        <span className="strip-course">{e.course}</span>
        <span className="strip-left">{countdown(e, now)}</span>
      </>
    ),
  }))
  return <Strip items={items} height={38} open={open} title="点击查看和修改考试" onOpen={onOpen} />
}

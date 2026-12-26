import type { Memo } from './backend'
import { Bell } from './icons'
import { memoLeft, upcoming } from './memos'
import { Strip } from './Strip'

/** 考试提醒上面的一条，放别的事情。没有时整条不出现。 */
export function MemoStrip({ memos, now, open, onOpen }: { memos: Memo[]; now: Date; open: boolean; onOpen: () => void }) {
  const list = upcoming(memos, now)
  if (!list.length) return null
  const items = list.map((m) => ({
    key: m.id!,
    row: (
      <>
        <Bell width={16} height={16} />
        <span className="strip-course">{m.title}</span>
        <span className="strip-left">{memoLeft(m, now)}</span>
      </>
    ),
  }))
  return <Strip items={items} height={32} open={open} title="点击查看和修改提醒" onOpen={onOpen} />
}

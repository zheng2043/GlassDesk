import { useEffect, useState } from 'react'
import type { Gone, GoneReport } from './backend'
import { Trash } from './icons'

export const GONE = { deleted: '已删除', unplugged: '硬盘没接上' }

/** 打开这一页或名单变了才去看一次，不会一直看。慢的硬盘还没回音时，隔一会儿再问，最多三次。 */
export function useGone(open: boolean, ids: number[] | undefined, ask: () => Promise<GoneReport>): Map<number, Gone> {
  const [gone, setGone] = useState<Map<number, Gone>>(new Map())
  const key = ids?.join()
  useEffect(() => {
    if (!open || !key) return
    let live = true
    let tries = 0
    let timer = 0
    const look = async () => {
      const [found, more] = await ask().catch((): GoneReport => [[], false])
      if (!live) return
      setGone(new Map(found))
      if (more && ++tries < 3) timer = setTimeout(look, 6000)
    }
    void look()
    return () => {
      live = false
      clearTimeout(timer)
    }
  }, [open, key])
  return gone
}

/** 点了不在的游戏或应用：说清楚，问要不要拿掉。从不自动移除。 */
export function AskGone(props: { name: string; gone: Gone; keeps?: string; onKeep?: () => void; onStart: () => void; onRemove: () => void }) {
  const { name, gone, keeps, onKeep, onStart, onRemove } = props
  return (
    <div className="ask" role="alert">
      <p>
        {gone === 'deleted' ? `「${name}」好像已经从电脑里删除了，要从面板移除吗？${keeps ?? ''}` : `「${name}」所在的硬盘没接上，接上以后就能打开。`}
      </p>
      <div className="flex-wrap">
        <button className="chip" onClick={onStart}>试着打开</button>
        {onKeep && <button className="chip" onClick={onKeep}>{gone === 'deleted' ? '留着' : '知道了'}</button>}
        {gone === 'deleted' && (
          <button className="chip danger" onClick={onRemove}>
            <Trash width={15} height={15} />
            从面板移除
          </button>
        )}
      </div>
    </div>
  )
}

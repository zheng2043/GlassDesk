import { type ReactNode } from 'react'
import { backend } from './backend'
import { isFolded, toggled } from './folded'
import { Chevron } from './icons'

/** 能收起来的一块。收起时标题还在，拖东西到标题上一样能放进去 */
export function Fold(props: { id: string; title: ReactNode; count?: ReactNode; settings: Record<string, string>; actions?: ReactNode; children: ReactNode }) {
  const { id, title, count, settings, actions, children } = props
  const folded = isFolded(settings, id)
  return (
    <div className="fold" data-folded={folded || undefined}>
      <div className="fold-head">
        <button aria-expanded={!folded} onClick={() => void backend.set('folded', toggled(settings, id))}>
          <span className="round tiny" aria-hidden>
            <Chevron />
          </span>
          <b className="line">{title}</b>
          {!!count && <span className="dim">{count}</span>}
        </button>
        {!folded && actions}
      </div>
      <div className="fold-body" inert={folded}>
        <div>{children}</div>
      </div>
    </div>
  )
}

import { Fragment, useState } from 'react'
import { backend, type Entry } from './backend'
import { dragSource } from './drop'
import { Chevron, File, Folder, Trash } from './icons'
import { fail, refresh } from './useStudy'

type Attempt = (work: Promise<void>) => void

/** 作业和提交过的文件：双击打开，按住拖出去，文件夹能就地展开；给了 `remove` 的，最外一层每行多一个删除 */
export function Files({ items, empty, attempt, remove }: { items: Entry[]; empty?: string; attempt: Attempt; remove?: (path: string) => void }) {
  const [inner, setInner] = useState<Record<string, Entry[]>>({})
  const toggle = (path: string) => {
    if (inner[path]) return setInner(({ [path]: _, ...rest }) => rest)
    attempt(backend.studyFolder(path).then((list) => setInner((all) => ({ ...all, [path]: list }))))
  }
  const rows = (list: Entry[], deep: number) =>
    list.map((i) => {
      const open = () => attempt(i.dir ? backend.studyReveal(i.path) : backend.studyOpen(i.path))
      const shown = inner[i.path]
      return (
        <Fragment key={i.path}>
          <div className="row read-row" style={{ paddingLeft: 12 + deep * 18 }} {...dragSource(() => backend.dragOut(i.path), fail(attempt), refresh(attempt))}>
            {i.dir ? <Folder width={18} height={18} /> : <File width={18} height={18} />}
            <button title={`${i.name}\n双击打开，按住可以拖出去`} onDoubleClick={open} onClick={(e) => e.detail === 0 && open()}>
              <span className="line">{i.name}</span>
            </button>
            {i.dir && (
              <button className="round tiny twisty" aria-expanded={!!shown} aria-label={`${shown ? '收起' : '展开'} ${i.name}`} title={shown ? '收起' : '在这里展开'} onClick={() => toggle(i.path)}>
                <Chevron />
              </button>
            )}
            {remove && !deep && (
              <button className="round tiny danger" title="放进回收站" aria-label={`把 ${i.name} 放进回收站`} onClick={() => remove(i.path)}>
                <Trash />
              </button>
            )}
          </div>
          {shown && (shown.length ? rows(shown, deep + 1) : <p className="row dim !min-h-9 text-[13px]" style={{ paddingLeft: 40 + deep * 18 }}>空文件夹</p>)}
        </Fragment>
      )
    })
  if (!items.length) return empty ? <p className="group dim px-3 py-5 text-center text-[13px]">{empty}</p> : null
  return <div className="group">{rows(items, 0)}</div>
}

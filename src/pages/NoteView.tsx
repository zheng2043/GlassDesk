import { useEffect, useReducer, useState } from 'react'
import { backend, type Item } from '../backend'
import { dragSource } from '../drop'
import { draftOf, leave } from '../draft'
import { Back, Book, File, Trash } from '../icons'
import { bare } from '../todo'
import { fail, refresh } from '../useStudy'

/** 一份课件的笔记：上面自己写，下面是附上的文件。 */
export function NoteView(props: { chapter: Item; files: Item[]; hover: boolean; attempt: (work: Promise<void>) => void; reload: () => Promise<unknown>; onBack: () => void }) {
  const { chapter, files, hover, attempt, reload, onBack } = props
  const [draft] = useState(() => draftOf(chapter.id!, backend))
  const [, redraw] = useReducer((n: number) => n + 1, 0)
  const [sure, setSure] = useState(false)

  useEffect(() => {
    const stops = [draft.watch(redraw), backend.onClosed(() => void draft.flush()), backend.onOpened(() => void draft.load())]
    const flush = () => void draft.flush()
    addEventListener('beforeunload', flush)
    void draft.load()
    return () => {
      stops.forEach((stop) => stop())
      removeEventListener('beforeunload', flush)
      void leave(draft).then(reload)
    }
  }, [draft, reload])
  useEffect(() => {
    if (!sure) return
    const t = setTimeout(() => setSure(false), 4000)
    return () => clearTimeout(t)
  }, [sure])

  const open = (i: Item) => attempt(backend.studyOpen(i.path))
  return (
    <div className="kind grid gap-4" data-hover={hover || undefined}>
      <div className="crumb !p-0">
        <button className="round small" title="回到课程" onClick={onBack}>
          <Back />
        </button>
        <span className="line text-[16px]">{bare(chapter.name)} 的笔记</span>
        <button className="chip" onClick={() => open(chapter)}>
          <Book width={16} height={16} />
          打开课件
        </button>
      </div>
      <section>
        <textarea
          className="note-text"
          aria-label="笔记"
          placeholder="写下重点、没懂的地方，或考试要记的…"
          value={draft.text}
          disabled={!draft.ready}
          autoFocus
          onChange={(e) => draft.type(e.target.value)}
          onBlur={() => void draft.flush()}
        />
        <div className="note flex items-center justify-between gap-3" role="status">
          <span className={draft.error ? 'warn' : undefined}>
            {draft.error ? `${draft.error}${draft.dirty ? '。你写的还在这里，会再试' : ''}` : draft.message || (draft.dirty ? '正在保存…' : draft.exists ? '已自动保存' : '写了就会自动保存')}
          </span>
          {draft.exists && (
            <button className="chip small danger shrink-0" onClick={() => (sure ? (setSure(false), void draft.clear().then(reload)) : setSure(true))}>
              {sure ? '确定放进回收站？' : '删除'}
            </button>
          )}
        </div>
      </section>
      <section>
        <h2>附上的文件</h2>
        {files.length ? (
          <div className="group">
            {files.map((i) => (
              <div key={i.path} className="row read-row" {...dragSource(() => backend.dragOut(i.path), fail(attempt), refresh(attempt))}>
                <File width={18} height={18} />
                <button title={`${i.name}\n双击打开，按住可以拖出去`} onDoubleClick={() => open(i)} onClick={(e) => e.detail === 0 && open(i)}>
                  <span className="line">{i.name}</span>
                </button>
                <button className="round small danger" title="放进回收站" aria-label={`删除 ${i.name}`} onClick={() => attempt(backend.noteDelete(i.id!))}>
                  <Trash />
                </button>
              </div>
            ))}
          </div>
        ) : (
          <p className="group dim px-3 py-5 text-center text-[13px]">把 Word、PDF 或照片拖到这里</p>
        )}
      </section>
    </div>
  )
}

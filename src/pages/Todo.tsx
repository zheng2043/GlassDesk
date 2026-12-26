import { useState, type ReactNode } from 'react'
import { backend, type AppState } from '../backend'
import { DropBar, dragSource, useFileDrop, type FileDrop } from '../drop'
import { Upload } from '../icons'
import { activeSem } from '../school'
import { Submit } from '../Submit'
import { bare, offsetLabel, taskName, todo, type Task } from '../todo'
import { fail, refresh, useStudy } from '../useStudy'
import { FolderButton } from './FolderButton'

type Attempt = (work: Promise<void>) => void

export function Todo({ state, open }: { state: AppState; open: boolean }) {
  const root = activeSem(state)?.folder
  const { data, error, load, attempt } = useStudy(root, open)
  const [done, setDone] = useState<ReadonlySet<number>>(new Set())
  const [picking, setPicking] = useState<number | null>(null)
  const keep = (id: number) => setDone((d) => new Set([...d, id]))
  // 把文件拖到一行上，就是提交这一份
  const drop = useFileDrop<number>({
    target: (el) => {
      const id = el?.closest<HTMLElement>('[data-id]')?.dataset.id
      return id ? Number(id) : null
    },
    drop: (paths, id, copy) => {
      keep(id)
      return backend.workDrop(paths, id, copy)
    },
    reload: load,
  })
  /** 点开了「提交」的那一份 */
  const [submitting, setSubmitting] = useState<number | null>(null)

  if (state.active === null) return <p className="empty">假期里没有待办，新学期开始后再来</p>
  if (!root) {
    return (
      <div className="grid h-full place-content-center gap-4 px-6 text-center">
        <p className="text-[15px]">读完课件后，对应的 Tutorial 和 Lab 会出现在这里。先选择放课程的文件夹</p>
        <FolderButton state={state} setting="study_root" />
      </div>
    )
  }
  if (error && !data) return <p className="warn px-1" role="alert">{error}</p>
  if (!data) return null

  const { ready, confirm, loose, later } = todo(data.courses, done)
  const total = ready.length + confirm.length + loose.length + later.length
  const tick = (id: number, on: boolean) => {
    keep(id)
    attempt(backend.studyRead(id, on))
  }
  const row = (t: Task, note: string, tail?: ReactNode) => (
    <Row key={t.item.id} task={t} note={note} attempt={attempt} tick={tick} hover={drop.hover?.target === t.item.id} submitting={submitting === t.item.id} submit={(on) => setSubmitting(on ? t.item.id : null)} drop={drop} keep={keep} picking={picking === t.item.id} pick={(on) => setPicking(on ? t.item.id : null)} tail={tail} />
  )
  const names = (list: Task['chapters']) => list.map((c) => bare(c.name)).join('、')
  return (
    <div className="drop !gap-4">
      {error && <p className="warn px-1" role="alert">{error}</p>}
      {data.courses.map((c) => c.offer && (
        <div key={c.id} className="group ask">
          <p>{c.name}：{offsetLabel(...c.offer)}，整门课都这样排吗？</p>
          <div>
            <button className="chip !px-3" onClick={() => attempt(backend.studyOffset(c.id, ...c.offer!, false))}>不用</button>
            <button className="chip yes !px-3" onClick={() => attempt(backend.studyOffset(c.id, ...c.offer!, true))}>都这样排</button>
          </div>
        </div>
      ))}
      {confirm.length > 0 && (
        <section>
          <h2>对应得对吗</h2>
          <div className="group">
            {confirm.map((t) =>
              row(t, `对应 ${names(t.chapters)}？`, (
                <>
                  <button className="chip !px-3" onClick={() => attempt(backend.studyReject(t.item.id!, t.item.link!.chapters))}>不是</button>
                  <button className="chip yes !px-3" onClick={() => attempt(backend.studyLink(t.item.id!, t.item.link!.chapters))}>对</button>
                </>
              )),
            )}
          </div>
        </section>
      )}
      <section>
        <h2>可以做了</h2>
        {ready.length ? (
          <div className="group">{ready.map((t) => row(t, t.chapters.length ? `已读 ${names(t.chapters)}` : '不用等课件'))}</div>
        ) : (
          <p className="group dim px-3 py-3 text-[13px]">{total ? '在学习页把课件勾成已读，对应的 Tutorial 和 Lab 就会出现' : '课程里还没有未完成的 Tutorial 或 Lab'}</p>
        )}
      </section>
      {loose.length > 0 && (
        <section>
          <h2>不知道对应哪份课件</h2>
          <div className="group">
            {loose.map((t) => row(t, '', <button className="chip !px-3" onClick={() => setPicking(picking === t.item.id ? null : t.item.id)}>选课件</button>))}
          </div>
        </section>
      )}
      {later.length > 0 && (
        <details>
          <summary>还没到（{later.length}）</summary>
          <div className="group">
            {later.map((t) => row(t, `${t.item.link!.how === 'guess' ? '可能对应' : '等读完'} ${names(t.left)}`))}
          </div>
        </details>
      )}
      <DropBar drop={drop} verb={drop.hover?.copy ? '提交一份副本' : '提交，按住 Ctrl 为复制'} />
    </div>
  )
}

interface RowProps {
  task: Task
  note: string
  tail?: ReactNode
  picking: boolean
  hover: boolean
  submitting: boolean
  submit: (on: boolean) => void
  drop: FileDrop<number>
  keep: (id: number) => void
  pick: (on: boolean) => void
  tick: (id: number, on: boolean) => void
  attempt: Attempt
}

function Row({ task, note, tail, hover, submitting, submit, drop, keep, picking, pick, tick, attempt }: RowProps) {
  const { item, course } = task
  const open = () => attempt(item.dir ? backend.studyReveal(item.path) : backend.studyOpen(item.path))
  return (
    <>
      <div className="row read-row" data-read={item.read || undefined} data-id={item.id} data-hover={hover || undefined} {...dragSource(() => backend.dragOut(item.path), fail(attempt), refresh(attempt))}>
        <input type="checkbox" className="tick" checked={item.read} title={item.read ? '改回未完成' : '标为已完成'} aria-label={`${item.name} 已完成`} onChange={(e) => tick(item.id!, e.target.checked)} />
        <div className="min-w-0 flex-1">
          <button className="!block w-full" title={`${item.name}\n双击打开，按住可以拖出去`} onDoubleClick={open} onClick={(e) => e.detail === 0 && open()}>
            <span className="line">{taskName(item)}</span>
          </button>
          <span className="dim flex min-w-0 gap-1 text-[12px]">
            <span className="line shrink-0 max-w-[50%]">{course.name}</span>
            {note && (
              <button className="inline" title="改对应的课件" aria-expanded={picking} onClick={() => pick(!picking)}>
                <span className="line">· {note}</span>
              </button>
            )}
          </span>
        </div>
        {tail}
        {/* 右边已经有别的按钮时只放图标 */}
        <button className={tail ? 'round small' : 'chip !px-3'} title="选自己做好的文件交上来，留在这门课里" aria-label={`提交 ${taskName(item)}`} aria-expanded={submitting} onClick={() => submit(!submitting)}>
          {tail ? <Upload /> : item.work.length ? `已交 ${item.work.length}` : '提交'}
        </button>
      </div>
      {submitting && (
        <div className="work" data-id={item.id}>
          <Submit id={item.id!} drop={drop} before={() => (keep(item.id!), submit(false))} />
        </div>
      )}
      {picking && <Picker task={task} attempt={attempt} close={() => pick(false)} />}
    </>
  )
}

/** 选这个 Tutorial 或 Lab 对应哪几份课件 */
function Picker({ task, attempt, close }: { task: Task; attempt: Attempt; close: () => void }) {
  const { item, course } = task
  const chapters = course.items.filter((i) => i.role === 'chapter')
  const [chosen, setChosen] = useState(item.link!.chapters)
  const save = (ids: number[] | null) => {
    attempt(backend.studyLink(item.id!, ids))
    close()
  }
  return (
    <div className="picker">
      <p className="dim text-[12px]">{chapters.length ? '读完哪份课件后可以做（可多选）' : '这门课还没有课件'}</p>
      <div className="chips">
        {chapters.map((c) => (
          <button key={c.id} className="chip !px-3" aria-pressed={chosen.includes(c.id!)} onClick={() => setChosen(chosen.includes(c.id!) ? chosen.filter((x) => x !== c.id) : [...chosen, c.id!])}>
            <span className="line max-w-40">{bare(c.name)}</span>
          </button>
        ))}
      </div>
      <div className="flex flex-wrap items-center gap-2">
        <button className="chip small" onClick={() => save([])}>不用等课件</button>
        {item.link!.how === 'manual' && <button className="chip small" onClick={() => save(null)}>恢复自动</button>}
        <span className="flex-1" />
        <button className="chip !px-3" onClick={close}>取消</button>
        <button className="chip yes !px-3" disabled={!chosen.length} onClick={() => save(chosen)}>保存</button>
      </div>
    </div>
  )
}

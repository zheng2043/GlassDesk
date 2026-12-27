import { Fragment, useCallback, useEffect, useState } from 'react'
import { backend, type AppState, type Entry, type Workspace as Data } from '../backend'
import { DropBar, dragSource, useFileDrop } from '../drop'
import { Fold } from '../Fold'
import { Bin, Chevron, File, Folder } from '../icons'
import { Shelf } from '../Shelf'
import { FolderButton } from './FolderButton'
import { useApps } from './Life'

/** 换到别的页再回来时，展开着的文件夹还展开着 */
const opened = new Set<string>()
/** 放到应用那一排，或某个文件夹；空字符串代表工作台文件夹里的 Files */
type Target = 'apps' | `in:${string}`

/** 工作台：上面是工作用的应用，下面是文件。 */
export function Workspace({ state, open }: { state: AppState; open: boolean }) {
  const root = state.settings.workspace_root
  const apps = useApps(open)
  const [data, setData] = useState<Data | null>(null)
  const [inner, setInner] = useState<Record<string, Entry[]>>({})
  const [error, setError] = useState('')
  const load = useCallback(async () => {
    if (!root) return
    try {
      const dirs = [...opened].filter((d) => d.startsWith(root))
      const [all, ...lists] = await Promise.all([backend.workspace(), ...dirs.map((d) => backend.workspaceFolder(d).catch(() => null))])
      // 打不开的多半是刚被移走了，不再记着
      dirs.forEach((d, i) => lists[i] ?? opened.delete(d))
      setInner(Object.fromEntries(dirs.map((d, i) => [d, lists[i] ?? []])))
      setData(all)
      setError('')
    } catch (e) {
      setData(null)
      setError(String(e))
    }
  }, [root])

  // 展开时和之后每几秒看一眼，在资源管理器里新建的文件夹也会出现
  useEffect(() => {
    if (!open) return
    void load()
    const t = setInterval(load, 4000)
    return () => clearInterval(t)
  }, [load, open])

  const drop = useFileDrop<Target>({
    target: (el) => {
      if (el?.closest('[data-shelf]')) return 'apps'
      return root ? `in:${el?.closest<HTMLElement>('[data-folder]')?.dataset.folder ?? ''}` : null
    },
    drop: (paths, target, copy) => {
      return target === 'apps' ? backend.appAdd(paths, null) : backend.drop(paths, target.slice(3) || null, copy)
    },
    reload: () => Promise.all([load(), apps.load()]),
  })
  const into = drop.hover && drop.hover.target !== 'apps' ? drop.hover.target.slice(3) : null

  const say = (e: unknown) => setError(String(e))
  const toggle = (path: string) => {
    if (!opened.delete(path)) opened.add(path)
    void load()
  }
  const name = root?.split(/[\\/]/).filter(Boolean).pop()
  return (
    <div className="drop !gap-4">
      {(apps.error || (root && apps.data?.note)) && <p className="warn px-1" role="alert">{apps.error || apps.data?.note}</p>}
      {apps.data && (
        <Shelf
          group={null}
          title="应用"
          apps={apps.data.work}
          gone={apps.gone}
          settings={state.settings}
          hover={drop.hover?.target === 'apps'}
          run={drop.run}
          attempt={apps.attempt}
          say={(e) => apps.setError(String(e))}
        />
      )}
      <section className="kind" aria-label="文件" data-hover={into === '' || undefined}>
        <Fold
          id="files"
          title="文件"
          count={data?.entries.length}
          settings={state.settings}
          actions={
            <>
              <button className="chip small" title="打开 Windows 回收站，找回删掉的文件" onClick={() => void backend.recycleBin().catch(say)}>
                <Bin width={15} height={15} />
                回收站
              </button>
              {root && (
                <button className="chip small" title={`打开 ${root}`} onClick={() => void backend.reveal(null).catch(say)}>
                  <Folder width={15} height={15} />
                  <span className="line max-w-36">{name}</span>
                </button>
              )}
            </>
          }
        >
          {!root && (
            <div className="grid justify-items-center gap-3 py-5 text-center">
              <p>选一个文件夹，里面的文件会列在这里</p>
              <FolderButton state={state} setting="workspace_root" />
            </div>
          )}
          {error && <p className="warn px-1" role="alert">{error}</p>}
          {data?.entries.length === 0 && <p className="group dim px-3 py-5 text-center text-[13px]">还是空的。把文件或文件夹拖到这里</p>}
          {data && data.entries.length > 0 && (
            <>
              <div className="group">
                <Rows entries={data.entries} inner={inner} into={into} toggle={toggle} reload={load} say={say} />
              </div>
              <p className="note hint">按住文件往外拖，可以放到桌面、别的文件夹或聊天窗口</p>
            </>
          )}
          {data && data.loose.length > 0 && (
            <div className="group mt-2">
              <div className="row">
                <span className="dim min-w-0 !shrink text-[12.5px]">还有 {data.loose.length} 项直接放在「{name}」里</span>
                <button className="chip small" title="移进里面的 Files 文件夹，10 秒内可以撤销" onClick={() => void drop.run(backend.workspaceTidy())}>移进 Files</button>
              </div>
              <Rows entries={data.loose} inner={inner} into={into} toggle={toggle} reload={load} say={say} />
            </div>
          )}
        </Fold>
      </section>
      <DropBar
        drop={drop}
        to={into?.split(/[\\/]/).pop() || 'Files'}
        verb={drop.hover?.target === 'apps' ? '添加到应用，桌面上的图标不会动' : undefined}
      />
    </div>
  )
}

interface RowsProps {
  entries: Entry[]
  inner: Record<string, Entry[]>
  into: string | null
  toggle: (path: string) => void
  reload: () => Promise<void>
  say: (e: unknown) => void
  deep?: number
}

function Rows(props: RowsProps) {
  const { entries, inner, into, toggle, reload, say, deep = 0 } = props
  const indent = { paddingLeft: 12 + deep * 18 }
  return entries.map((e) => (
    <Fragment key={e.path}>
      <div
        className="row file entry"
        style={indent}
        data-folder={e.dir ? e.path : undefined}
        data-hover={(e.dir && into === e.path) || undefined}
        {...dragSource(() => backend.dragOut(e.path), say, reload)}
      >
        <button title={e.dir ? '点一下在资源管理器里打开，按住可以拖出去' : '点一下在文件夹里显示，按住可以拖出去'} onClick={() => void backend.reveal(e.path).catch(say)}>
          {e.dir ? <Folder width={18} height={18} /> : <File width={18} height={18} />}
          <span className="line flex-1 text-left">{e.name}</span>
          <span className="dim text-[12px]">{ago(e.modified)}</span>
        </button>
        {e.dir ? (
          <button className="twist" aria-expanded={!!inner[e.path]} aria-label={`${inner[e.path] ? '收起' : '展开'} ${e.name}`} title={inner[e.path] ? '收起' : '在这里展开'} onClick={() => toggle(e.path)}>
            <Chevron />
          </button>
        ) : (
          <span className="twist" />
        )}
      </div>
      {e.dir && inner[e.path] && (
        inner[e.path].length > 0 ? <Rows {...props} entries={inner[e.path]} deep={deep + 1} /> : <p className="row dim !min-h-9 text-[13px]" style={{ paddingLeft: 38 + (deep + 1) * 18 }}>空文件夹</p>
      )}
    </Fragment>
  ))
}

function ago(ms: number): string {
  const min = (Date.now() - ms) / 60_000
  if (min < 1) return '刚刚'
  if (min < 60) return `${Math.floor(min)} 分钟前`
  if (min < 1440) return `${Math.floor(min / 60)} 小时前`
  if (min < 1440 * 30) return `${Math.floor(min / 1440)} 天前`
  const d = new Date(ms)
  return `${d.getFullYear()}/${d.getMonth() + 1}/${d.getDate()}`
}

import { useCallback, useEffect, useState } from 'react'
import { backend, type AppState, type Workspace as Data } from '../backend'
import { DropToast, useFileDrop } from '../drop'
import { File, Folder } from '../icons'
import { FolderButton } from './FolderButton'

export function Workspace({ state, open }: { state: AppState; open: boolean }) {
  const root = state.settings.workspace_root
  const [data, setData] = useState<Data | null>(null)
  const [error, setError] = useState('')
  const load = useCallback(async () => {
    if (!root) return
    try {
      setData(await backend.workspace())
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

  // 空字符串代表 Workspace 本身
  const { hover, message, run } = useFileDrop<string>({
    target: (el) => (root ? (el?.closest<HTMLElement>('[data-folder]')?.dataset.folder ?? '') : null),
    drop: (paths, folder, copy) => backend.drop(paths, folder || null, copy),
    reload: load,
  })

  if (!root) {
    return (
      <div className="grid h-full place-content-center gap-4 px-6 text-center">
        <p className="text-[15px]">放自己写的小项目，点一下就打开对应的文件夹</p>
        <FolderButton state={state} setting="workspace_root" />
      </div>
    )
  }

  return (
    <div className="drop" data-hover={(hover?.target === '') || undefined}>
      <button className="crumb" title={root} onClick={() => void backend.reveal(null).catch((e) => setError(String(e)))}>
        <Folder width={18} height={18} />
        <span className="line">{root.split(/[\\/]/).filter(Boolean).pop()}</span>
        <span className="dim">打开</span>
      </button>
      {error && <p className="warn px-1" role="alert">{error}</p>}
      {data?.entries.length === 0 && <p className="dim px-1 py-6 text-center">还是空的。把文件或文件夹拖到这里</p>}
      {data && data.entries.length > 0 && (
        <div className="group">
          {data.entries.map((e) => (
            <button
              key={e.path}
              className="row file"
              data-folder={e.dir ? e.path : undefined}
              data-hover={(e.dir && hover?.target === e.path) || undefined}
              title={e.dir ? '打开这个文件夹' : '在文件夹里显示'}
              onClick={() => void backend.reveal(e.path).catch((x) => setError(String(x)))}
            >
              {e.dir ? <Folder width={18} height={18} /> : <File width={18} height={18} />}
              <span className="line flex-1 text-left">{e.name}</span>
              <span className="dim text-[12px]">{ago(e.modified)}</span>
            </button>
          ))}
        </div>
      )}
      <DropToast
        hover={hover}
        to={hover?.target.split(/[\\/]/).pop() || 'Workspace'}
        message={message}
        canUndo={!!data?.canUndo}
        onUndo={() => run(backend.undoDrop())}
      />
    </div>
  )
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

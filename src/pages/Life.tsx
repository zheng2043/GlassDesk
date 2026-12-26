import { useCallback, useEffect, useState } from 'react'
import { backend, type AppState, type Apps } from '../backend'
import { DropBar, useFileDrop } from '../drop'
import { useGone } from '../Gone'
import { Folder, Plus } from '../icons'
import { Shelf } from '../Shelf'

/** 工作以外的应用，按自己的分组放。 */
export function Life({ state, open }: { state: AppState; open: boolean }) {
  const { data, error, load, attempt, setError, gone } = useApps(open)
  const [name, setName] = useState<string | null>(null)
  const drop = useFileDrop<number>({
    target: (el) => {
      const id = el?.closest<HTMLElement>('[data-shelf]')?.dataset.shelf
      return id ? Number(id) : null
    },
    drop: (paths, group) => backend.appAdd(paths, group),
    reload: load,
  })
  if (!data) return error ? <p className="warn px-1" role="alert">{error}</p> : null
  const over = data.groups.find((g) => g.id === drop.hover?.target)
  return (
    <div className="drop !gap-4">
      {(error || data.note) && <p className="warn px-1" role="alert">{error || data.note}</p>}
      {data.groups.map((g) => (
        <Shelf key={g.id} group={g.id} title={g.name} apps={g.apps} gone={gone} settings={state.settings} hover={over === g} run={drop.run} attempt={attempt} say={(e) => setError(String(e))} />
      ))}
      {name === null ? (
        <div className="flex flex-wrap gap-2">
          <button className="chip" onClick={() => setName('')}>
            <Plus width={15} height={15} />
            新分组
          </button>
          <button className="chip" title="每个分组是里面的一个文件夹" onClick={() => attempt(backend.appsReveal(null))}>
            <Folder width={15} height={15} />
            打开生活文件夹
          </button>
        </div>
      ) : (
        <form
          className="flex gap-2"
          onSubmit={(e) => {
            e.preventDefault()
            attempt(backend.groupSave(null, name).then(() => setName(null)))
          }}
        >
          <input className="min-w-0 flex-1" autoFocus aria-label="新分组的名字" placeholder="比如 购物、学车" maxLength={12} value={name} onChange={(e) => setName(e.target.value)} />
          <button type="button" className="chip" onClick={() => setName(null)}>取消</button>
          <button className="chip yes" disabled={!name.trim()}>新建</button>
        </form>
      )}
      <p className="note hint !pt-0">把快捷方式或 .exe 拖到分组里，就放进了那个分组的文件夹；在文件夹里直接放也一样。按住图标往外拖，会在那里放一个快捷方式，这里的还在。</p>
      <DropBar drop={drop} verb={`添加到${over?.name}，桌面上的图标不会动`} />
    </div>
  )
}

/** 展开时、点回面板时各读一次，在资源管理器里的改动就会出现，不用一直看。 */
export function useApps(open: boolean) {
  const [data, setData] = useState<Apps | null>(null)
  const [error, setError] = useState('')
  const load = useCallback(() => backend.apps().then(setData, (e) => setError(String(e))), [])
  useEffect(() => {
    if (!open) return
    setError('')
    void load()
    window.addEventListener('focus', load)
    return () => window.removeEventListener('focus', load)
  }, [load, open])
  const attempt = (work: Promise<void>) =>
    void work.then(
      () => (setError(''), load()),
      (e) => setError(String(e)),
    )
  const gone = useGone(open, data?.work && [...data.work, ...data.groups.flatMap((g) => g.apps)].map((a) => a.id), backend.appsGone)
  return { data, error, load, attempt, setError, gone }
}

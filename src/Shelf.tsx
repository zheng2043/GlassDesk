import { useEffect, useState } from 'react'
import { backend, type App, type Gone } from './backend'
import { dragSource } from './drop'
import { Fold } from './Fold'
import { AskGone, GONE } from './Gone'
import { Plus, Tick, Trash } from './icons'
import { TileIcon, useIcon } from './tiles'

interface Props {
  /** 空的是工作台上那一排，其余是生活页的分组 */
  group: number | null
  title: string
  apps: App[]
  gone: Map<number, Gone>
  settings: Record<string, string>
  hover: boolean
  run: (work: Promise<string>) => Promise<void>
  /** 做完重新读取，出错时说明 */
  attempt: (work: Promise<void>) => void
  say: (e: unknown) => void
}

/** 一排应用：点一下打开。添加和移除只动这个分组的文件夹，桌面上的和软件本身不变。 */
export function Shelf({ group, title, apps, gone, settings, hover, run, attempt, say }: Props) {
  const [adding, setAdding] = useState(false)
  const [editing, setEditing] = useState(false)
  const [asking, setAsking] = useState<number | null>(null)
  const asked = apps.find((a) => a.id === asking && gone.has(a.id))
  const tidy = editing && (apps.length > 0 || group !== null)
  return (
    <section className="kind" data-shelf={group ?? 'work'} data-hover={hover || undefined} aria-label={title}>
      <Fold
        id={group === null ? 'work' : `g${group}`}
        title={title}
        count={apps.length}
        settings={settings}
        actions={
          (apps.length > 0 || group !== null) && (
            <button className="chip small" aria-pressed={tidy} onClick={() => (setEditing(!editing), setAdding(false))}>
              {tidy ? '完成' : '整理'}
            </button>
          )
        }
      >
        {tidy && group !== null && <GroupForm key={title} id={group} name={title} apps={apps.length} attempt={attempt} />}
        <div className="games">
          {apps.map((a) => (
            <Tile
              key={a.id}
              app={a}
              gone={gone.get(a.id)}
              editing={tidy}
              say={say}
              onClick={() => (tidy ? attempt(backend.appRemove(a.id)) : gone.has(a.id) ? setAsking(asking === a.id ? null : a.id) : attempt(backend.appStart(a.id)))}
            />
          ))}
          {!tidy && (
            <button className="game add" aria-expanded={adding} onClick={() => setAdding(!adding)}>
              <span className="game-icon">
                <Plus width={22} height={22} />
              </span>
              <b>添加</b>
            </button>
          )}
        </div>
        {asked && !tidy && (
          <div className="group mt-2">
            <AskGone
              name={asked.name}
              gone={gone.get(asked.id)!}
              onKeep={() => setAsking(null)}
              onStart={() => attempt(backend.appStart(asked.id))}
              onRemove={() => attempt(backend.appRemove(asked.id))}
            />
          </div>
        )}
        {adding && !tidy && <Picker group={group} has={apps.map((a) => a.name)} run={run} onClose={() => setAdding(false)} />}
      </Fold>
    </section>
  )
}

function Tile({ app, gone, editing, say, onClick }: { app: App; gone?: Gone; editing: boolean; say: Props['say']; onClick: () => void }) {
  const icon = useIcon(`app${app.id}`, () => backend.appIcon(app.id))
  return (
    <button className="game" data-editing={editing || undefined} data-gone={gone} title={gone && !editing ? `${app.name}\n${GONE[gone]}` : editing ? `移除 ${app.name}：快捷方式进回收站，软件不变` : `${app.name}\n点一下打开，按住可以拖出一个快捷方式`} {...(editing || gone ? {} : dragSource(() => backend.appDrag(app.id), say))} onClick={onClick}>
      <span className="game-icon">
        <TileIcon src={icon}>
          <span className="letter">{[...app.name][0]}</span>
        </TileIcon>
        {editing && <em aria-hidden>×</em>}
      </span>
      <b>{app.name}</b>
      {gone && <span>{GONE[gone]}</span>}
    </button>
  )
}

function GroupForm({ id, name, apps, attempt }: { id: number; name: string; apps: number; attempt: (work: Promise<void>) => void }) {
  const [text, setText] = useState(name)
  const [sure, setSure] = useState(false)
  const remove = () => (apps && !sure ? setSure(true) : attempt(backend.groupRemove(id)))
  const clean = text.trim()
  return (
    <form
      className="mb-2 flex flex-wrap items-center gap-2"
      onSubmit={(e) => {
        e.preventDefault()
        attempt(backend.groupSave(id, text))
      }}
    >
      <input className="min-w-0 flex-1" aria-label="分组的名字" maxLength={12} value={text} onChange={(e) => setText(e.target.value)} />
      <button className="chip yes" disabled={!clean || clean === name}>改名</button>
      <button type="button" className="chip danger" onClick={remove}>
        <Trash width={15} height={15} />
        {sure ? `连同 ${apps} 个图标放进回收站？` : '删除分组'}
      </button>
    </form>
  )
}

/** 从 Windows 的应用列表里挑，商店装的也在里面 */
function Picker({ group, has, run, onClose }: { group: number | null; has: string[]; run: Props['run']; onClose: () => void }) {
  const [all, setAll] = useState<[string, string][] | null>(null)
  const [error, setError] = useState('')
  const [text, setText] = useState('')
  useEffect(() => {
    let live = true
    backend.appsInstalled().then(
      (a) => live && setAll(a),
      (e) => live && (setAll([]), setError(String(e))),
    )
    return () => void (live = false)
  }, [])
  const file = async () => {
    const path = await backend.pickApp()
    if (path) await run(backend.appAdd([path], group))
  }
  const want = text.trim().toLowerCase()
  const shown = (all ?? []).filter(([name]) => name.toLowerCase().includes(want))
  const have = new Set(has.map((n) => n.toLowerCase()))
  return (
    <div className="group picker-box">
      <input autoFocus placeholder="找一个应用" aria-label="找一个应用" value={text} onChange={(e) => setText(e.target.value)} />
      <div className="picker-list">
        {shown.map(([name, id]) => {
          const added = have.has(name.toLowerCase())
          return (
            <button key={id} className="row file" disabled={added} onClick={() => void run(backend.appAddListed(name, id, group))}>
              <span className="line !flex-1 text-left">{name}</span>
              {added ? <Tick width={16} height={16} /> : <Plus width={16} height={16} />}
            </button>
          )
        })}
        {!shown.length && <p className={`px-3 py-3 text-[13px] ${error ? 'warn' : 'dim'}`}>{!all ? '正在读应用列表…' : error || '没找到，可以从文件里选'}</p>}
      </div>
      <div className="flex justify-between gap-2">
        <button className="chip" title="选 .exe 或快捷方式，原来的不动" onClick={() => void file()}>从文件里选</button>
        <button className="chip" onClick={onClose}>收起</button>
      </div>
    </div>
  )
}

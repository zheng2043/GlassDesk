import { useCallback, useEffect, useState } from 'react'
import { backend, type AppState, type Game, type Gone, type Games as Data } from '../backend'
import { DropBar, dragSource, useFileDrop } from '../drop'
import { AskGone, GONE, useGone } from '../Gone'
import { Folder, Gamepad, Plus } from '../icons'
import { squareIcon } from '../picture'
import { TileIcon, useIcon } from '../tiles'
import { longPlaytime, parseHours, playtime } from '../playtime'
import { FolderButton } from './FolderButton'

export function Games({ state, open }: { state: AppState; open: boolean }) {
  const root = state.settings.games_root
  const [data, setData] = useState<Data | null>(null)
  const [error, setError] = useState('')
  const [problem, setProblem] = useState('')
  const [selected, setSelected] = useState<number | null>(null)

  const load = useCallback(async () => {
    if (!root) return
    try {
      setData(await backend.games())
      setError('')
    } catch (e) {
      setData(null)
      setError(String(e))
    }
  }, [root])
  useEffect(() => {
    if (!open) return
    void load()
    const t = setInterval(load, 4000)
    return () => clearInterval(t)
  }, [load, open])

  const drop = useFileDrop<true>({
    target: () => (root ? true : null),
    drop: (paths, _, copy) => backend.gameAdd(paths, copy),
    reload: load,
  })
  const { hover, run } = drop

  const gone = useGone(open, data?.games.map((g) => g.id), backend.gamesGone)

  if (!root) {
    return (
      <div className="grid h-full place-content-center gap-4 px-6 text-center">
        <p className="text-[15px]">选择放游戏快捷方式的文件夹，里面的游戏会列在这里</p>
        <FolderButton state={state} setting="games_root" />
      </div>
    )
  }
  if (error) return <p className="warn px-1" role="alert">{error}</p>
  if (!data) return null

  const attempt = (work: Promise<void>) =>
    void work.then(
      () => (setProblem(''), load()),
      (e) => setProblem(String(e)),
    )
  const add = async () => {
    const path = await backend.pickGame()
    if (path) await run(backend.gameAdd([path], false))
  }
  const current = data.games.find((g) => g.id === selected)
  return (
    <div className="drop !gap-3" data-hover={!!hover || undefined}>
      <div className="group today" data-playing={data.games.some((g) => g.state === 'playing') || undefined}>
        <span>今天一共玩了</span>
        <b>{longPlaytime(data.today)}</b>
      </div>
      {problem && <p className="warn px-1" role="alert">{problem}</p>}
      {data.games.length > 0 ? (
        <div className="games">
          {data.games.map((g) => (
            <Tile key={g.id} game={g} gone={g.state === 'off' ? gone.get(g.id) : undefined} selected={g.id === selected} onSelect={() => setSelected(g.id)} onStart={() => attempt(backend.gameStart(g.id))} say={(e) => setProblem(String(e))} />
          ))}
        </div>
      ) : (
        <p className="group dim px-3 py-4 text-center text-[13px]">把游戏的快捷方式拖到这里</p>
      )}
      {current && <Detail key={current.id} game={current} gone={current.state === 'off' ? gone.get(current.id) : undefined} attempt={attempt} />}
      <div className="chips">
        <button className="chip" title="选一个 .exe，只建快捷方式，不动游戏本身" onClick={() => void add()}>
          <Plus width={15} height={15} />
          添加游戏
        </button>
        <button className="chip" onClick={() => attempt(backend.gameReveal(null))}>
          <Folder width={16} height={16} />
          打开文件夹
        </button>
      </div>
      <p className="note hint !pt-0">把快捷方式或 .exe 拖进来就能添加。按住图标往外拖，会在那里放一个快捷方式，这里的游戏和时长都还在。</p>
      <DropBar drop={drop} verb="添加到游戏" />
    </div>
  )
}

const STATE = { off: '', starting: '启动中', playing: '正在玩', lost: '没在计时' }

function Tile({ game, gone, selected, onSelect, onStart, say }: { game: Game; gone?: Gone; selected: boolean; onSelect: () => void; onStart: () => void; say: (e: unknown) => void }) {
  const icon = useIcon(`${game.path}|${game.icon ?? ''}`, () => backend.gameIcon(game.id))
  return (
    <button
      className="game"
      aria-pressed={selected}
      title={`${game.name}\n${gone ? GONE[gone] : '双击启动，按住可以拖出一个快捷方式'}`}
      data-gone={gone}
      {...(gone ? {} : dragSource(() => backend.gameDrag(game.id), say))}
      onClick={onSelect}
      onDoubleClick={() => !gone && onStart()}
      onKeyDown={(e) => {
        if (e.key !== 'Enter') return
        e.preventDefault()
        if (gone) onSelect()
        else onStart()
      }}
    >
      <span className="game-icon">
        <TileIcon src={icon}>
          <Gamepad width={34} height={34} />
        </TileIcon>
        {game.state === 'playing' && <i />}
      </span>
      <b>{game.name}</b>
      <span>{(gone && GONE[gone]) || STATE[game.state] || (game.total ? playtime(game.total) : '还没玩过')}</span>
    </button>
  )
}

function Detail({ game, gone, attempt }: { game: Game; gone?: Gone; attempt: (work: Promise<void>) => void }) {
  const [mode, setMode] = useState<'pick' | 'adjust' | null>(null)
  const [windows, setWindows] = useState<[string, string][]>([])
  const [hours, setHours] = useState('')
  const minutes = parseHours(hours)
  const change = async () => {
    const path = await backend.pickPicture()
    if (path) attempt(backend.gamePicture(path).then(squareIcon).then((image) => backend.gameSetIcon(game.id, image)))
  }
  const pick = async () => {
    setWindows(await backend.gameWindows())
    setMode('pick')
  }
  return (
    <section className="group" aria-label={game.name}>
      <div className="row">
        <b className="line !flex-1">{game.name}</b>
        {!gone && <button className="chip yes !px-4" onClick={() => attempt(backend.gameStart(game.id))}>启动</button>}
      </div>
      {gone && (
        <AskGone
          name={game.name}
          gone={gone}
          keeps="时长会留着，装回来接着算。"
          onStart={() => attempt(backend.gameStart(game.id))}
          onRemove={() => attempt(backend.gameRemove(game.id))}
        />
      )}
      <dl className="stats">
        <div><dt>今日</dt><dd>{playtime(game.today)}</dd></div>
        <div><dt>{game.state === 'playing' ? '本次' : '上次'}</dt><dd>{playtime(game.last)}</dd></div>
        <div><dt>累计</dt><dd>{playtime(game.total)}</dd></div>
      </dl>
      {game.state === 'lost' && <p className="warn px-3 pb-2">没认出它的进程，所以没计时。游戏开着时，点「指认窗口」选一下，以后就会自动计时。</p>}
      {mode === 'pick' && (
        <div className="picker">
          <p className="dim text-[12px]">{windows.length ? '哪个是这个游戏？' : '没看到别的窗口，先把游戏打开'}</p>
          {windows.map(([title, exe]) => (
            <button
              key={exe}
              className="chip !justify-start !px-3"
              title={exe}
              onClick={() => {
                setMode(null)
                attempt(backend.gameExe(game.id, exe))
              }}
            >
              <span className="line">{title}</span>
            </button>
          ))}
        </div>
      )}
      {mode === 'adjust' && (
        <form
          className="row"
          onSubmit={(e) => {
            e.preventDefault()
            if (minutes === null) return
            setMode(null)
            setHours('')
            attempt(backend.gameAdjust(game.id, minutes))
          }}
        >
          <label className="flex min-w-0 flex-1 items-center gap-2">
            <input className="w-20" autoFocus inputMode="decimal" aria-label="小时" value={hours} onChange={(e) => setHours(e.target.value)} />
            <span className="dim text-[12px]">小时，减少就写 -1</span>
          </label>
          <button className="chip yes !px-3" disabled={minutes === null}>补上</button>
        </form>
      )}
      <div className="flex flex-wrap gap-2 px-3 pb-3">
        <button className="chip small" onClick={() => (mode === 'pick' ? setMode(null) : void pick())}>指认窗口</button>
        {game.exe && <button className="chip small" title={game.exe} onClick={() => attempt(backend.gameExe(game.id, null))}>恢复自动辨认</button>}
        <button className="chip small" onClick={() => setMode(mode === 'adjust' ? null : 'adjust')}>补时长</button>
        <button className="chip small" title="选一张图片、.ico 或 .exe，不会动游戏本身" onClick={() => void change()}>换图标</button>
        {game.icon && <button className="chip small" onClick={() => attempt(backend.gameSetIcon(game.id, null))}>恢复原图标</button>}
        <button className="chip small" onClick={() => attempt(backend.gameReveal(game.id))}>显示文件</button>
      </div>
    </section>
  )
}

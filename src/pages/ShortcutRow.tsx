import { useState, type KeyboardEvent } from 'react'
import { backend, type Shortcut } from '../backend'
import { accelerator, pretty } from '../keys'

export function ShortcutRow({ label, shortcut }: { label: string; shortcut: Shortcut }) {
  const [recording, setRecording] = useState(false)
  const [message, setMessage] = useState('')

  const start = (on: boolean) => {
    setRecording(on)
    backend.hold(on)
  }
  const save = async (keys: string) => {
    start(false)
    try {
      await backend.setShortcut(shortcut.id, keys)
      setMessage('')
    } catch (e) {
      setMessage(String(e))
    }
  }
  const onKeyDown = (e: KeyboardEvent) => {
    if (!recording) return
    e.preventDefault()
    if (e.key === 'Escape') return start(false)
    if (e.key === 'Backspace' || e.key === 'Delete') return void save('')
    const r = accelerator(e.nativeEvent)
    if (r.keys) void save(r.keys)
    else if (r.problem) setMessage(r.problem)
  }

  const conflict = !shortcut.ok && !message && '被别的程序占用了，点右边换一个'
  return (
    <div className="row flex-wrap">
      <span>{label}</span>
      <button className="keycap" data-recording={recording || undefined} onClick={() => start(!recording)} onBlur={() => recording && start(false)} onKeyDown={onKeyDown}>
        {recording ? '请按下组合键' : pretty(shortcut.keys)}
      </button>
      {recording && !message && <p className="dim basis-full text-[12px]">Esc 取消，Backspace 停用</p>}
      {(message || conflict) && <p className="warn basis-full text-[12px]" role="alert">{message || conflict}</p>}
    </div>
  )
}

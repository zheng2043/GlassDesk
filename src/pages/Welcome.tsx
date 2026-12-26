import { useState } from 'react'
import { backend, type AppState } from '../backend'
import { pretty } from '../keys'
import { FolderButton } from './FolderButton'
import { TermForm } from './TermForm'

export function Welcome({ state, onDone }: { state: AppState; onDone: () => void }) {
  const [autostart, setAutostart] = useState(true)
  const [error, setError] = useState('')
  const toggle = state.shortcuts.find((s) => s.id === 'toggle')

  const finish = async () => {
    try {
      await backend.setAutostart(autostart)
      await backend.set('onboarded', '1')
      onDone()
    } catch (e) {
      setError(String(e))
    }
  }

  return (
    <div className="page grid content-start gap-5">
      <p className="px-1 text-[15px] leading-relaxed">先选好文件放在哪里。可以跳过，以后在设置里改。</p>
      <div className="group">
        <div className="row">
          <span>学习</span>
          <FolderButton state={state} setting="study_root" />
        </div>
        <div className="row">
          <span>游戏</span>
          <FolderButton state={state} setting="games_root" />
        </div>
        <div className="row">
          <span>Workspace</span>
          <FolderButton state={state} setting="workspace_root" />
        </div>
      </div>
      <div className="group">
        <TermForm term={state.term} />
      </div>
      <div className="group">
        <label className="row">
          <span>随 Windows 启动</span>
          <input type="checkbox" className="switch" checked={autostart} onChange={(e) => setAutostart(e.target.checked)} />
        </label>
      </div>
      {error && <p className="warn px-1" role="alert">{error}</p>}
      <button className="primary" onClick={finish}>开始使用</button>
      {toggle?.ok && toggle.keys && (
        <p className="dim px-1 text-center text-[12px]">收起后，点一下屏幕边上的挂件，或按 {pretty(toggle.keys)} 展开</p>
      )}
    </div>
  )
}

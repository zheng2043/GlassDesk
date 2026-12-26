import { useState } from 'react'
import { backend, type AppState, type Dates, type Plan } from '../backend'
import { pretty } from '../keys'
import { FolderButton } from './FolderButton'
import { BLANK_PLAN, PlanForm } from './PlanForm'
import { SchoolForm } from './SchoolForm'

const TITLES = ['学校的课件放在哪里', '这个学期怎么排', '最后几样']

/** 第一次打开：学校文件夹、学期、其他文件夹，每一步都能跳过 */
export function Welcome({ state, onDone }: { state: AppState; onDone: () => void }) {
  const [step, setStep] = useState(0)
  const [plan, setPlan] = useState<{ plan: Plan; dates: Dates | null }>({ plan: state.sem?.plan ?? BLANK_PLAN, dates: null })
  const [autostart, setAutostart] = useState(true)
  const [error, setError] = useState('')
  const toggle = state.shortcuts.find((s) => s.id === 'toggle')
  const next = () => (setError(''), setStep(step + 1))

  const savePlan = async () => {
    try {
      if (plan.dates && state.sem) await backend.semSave(state.sem.id, plan.plan)
      next()
    } catch (e) {
      setError(String(e))
    }
  }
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
    <div className="page grid content-start gap-4" key={step}>
      <div className="flex items-center justify-between px-1">
        <h3 className="text-[17px] font-[650]">{TITLES[step]}</h3>
        <span className="steps" role="img" aria-label={`第 ${step + 1} 步，共 3 步`}>
          {TITLES.map((t, i) => <i key={t} data-on={i <= step || undefined} />)}
        </span>
      </div>
      {step === 0 && (
        <>
          <SchoolForm initial={state.school} at={null} action="建好，下一步" onSaved={next} />
          <button className="inline dim justify-self-center text-[12.5px]" onClick={next}>先跳过，以后在设置里填</button>
        </>
      )}
      {step === 1 && (
        <>
          <PlanForm plan={plan.plan} onChange={(p, dates) => setPlan({ plan: p, dates })} />
          {error && <p className="warn px-1" role="alert">{error}</p>}
          <div className="flex gap-2">
            <button className="secondary !flex-none" onClick={() => setStep(0)}>上一步</button>
            <button className="primary flex-1" onClick={savePlan}>{plan.dates ? '下一步' : '先跳过'}</button>
          </div>
        </>
      )}
      {step === 2 && (
        <>
          <div className="group">
            <div className="row">
              <span>游戏</span>
              <FolderButton state={state} setting="games_root" />
            </div>
            <div className="row">
              <span>工作台</span>
              <FolderButton state={state} setting="workspace_root" />
            </div>
          </div>
          <div className="group">
            <label className="row">
              <span>随 Windows 启动</span>
              <input type="checkbox" className="switch" checked={autostart} onChange={(e) => setAutostart(e.target.checked)} />
            </label>
          </div>
          {error && <p className="warn px-1" role="alert">{error}</p>}
          <div className="flex gap-2">
            <button className="secondary !flex-none" onClick={() => setStep(1)}>上一步</button>
            <button className="primary flex-1" onClick={finish}>开始使用</button>
          </div>
          {toggle?.ok && toggle.keys && (
            <p className="dim px-1 text-center text-[12px]">收起后，点一下屏幕边上的挂件，或按 {pretty(toggle.keys)} 展开</p>
          )}
        </>
      )}
    </div>
  )
}

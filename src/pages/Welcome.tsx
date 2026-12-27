import { useState } from 'react'
import { backend, type AppState, type Dates, type Plan } from '../backend'
import { Chevron, Folder } from '../icons'
import { pretty } from '../keys'
import { FolderButton } from './FolderButton'
import { homeFolders, HomeForm } from './HomeForm'
import { BLANK_PLAN, PlanForm } from './PlanForm'
import { SchoolForm } from './SchoolForm'

const TITLES = { how: '文件放在哪里', home: '帮你建好文件夹', school: '学校的课件放在哪里', years: '学年和学期', plan: '这个学期怎么排', last: '最后几样' }
type Step = keyof typeof TITLES
/** 两种办法各走哪几步 */
const AUTO: Step[] = ['how', 'home', 'years', 'plan', 'last']
const OWN: Step[] = ['how', 'school', 'plan', 'last']

/** 第一次打开：全部文件夹一次建好，或者自己一个一个选。每一步都能跳过 */
export function Welcome({ state, onDone }: { state: AppState; onDone: () => void }) {
  const [steps, setSteps] = useState(OWN)
  const [at, setAt] = useState(0)
  /** 刚建好的学校文件夹 */
  const [made, setMade] = useState<{ root: string; school: string } | null>(null)
  const [plan, setPlan] = useState<{ plan: Plan; dates: Dates | null }>({ plan: state.sem?.plan ?? BLANK_PLAN, dates: null })
  const [autostart, setAutostart] = useState(state.settings.onboarded ? state.autostart : true)
  const [error, setError] = useState('')
  const toggle = state.shortcuts.find((s) => s.id === 'toggle')
  const step = steps[at]
  const go = (n: number) => (setError(''), setAt(n))
  const next = () => go(at + 1)
  const back = () => go(at - 1)
  const start = (how: Step[]) => (setSteps(how), go(1))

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
        <span className="steps" role="img" aria-label={`第 ${at + 1} 步，共 ${steps.length} 步`}>
          {steps.map((s, i) => <i key={s} data-on={i <= at || undefined} />)}
        </span>
      </div>
      {step === 'how' && (
        <>
          <div className="group">
            <button className="row how" onClick={() => start(AUTO)}>
              <span>
                <b>帮我建好文件夹</b>
                <i>填上名字和学校，在「文档」里一次建好，再把文件放进去就行。不知道选哪个就选这个</i>
              </span>
              <Chevron />
            </button>
          </div>
          <div className="group">
            <button className="row how" onClick={() => start(OWN)}>
              <span>
                <b>我自己选文件夹</b>
                <i>电脑里已经有整理好的课件、游戏或工作文件夹，直接用原来的</i>
              </span>
              <Chevron />
            </button>
          </div>
          <p className="note !pt-0">以后都能在设置里换。两种都不会动你原来的文件。</p>
        </>
      )}
      {step === 'home' && <HomeForm onMade={(root, school) => (setMade({ root, school }), next())} onBack={back} />}
      {step === 'years' && made && (
        <>
          <SchoolForm initial={{ root: made.root, sems: [] }} at={null} made action="下一步" onSaved={next} onCancel={back} cancel="上一步" />
          <button className="inline dim justify-self-center text-[12.5px]" onClick={next}>先跳过，以后在设置里填</button>
        </>
      )}
      {step === 'school' && (
        <>
          <SchoolForm initial={state.school} at={null} action="建好，下一步" onSaved={next} onCancel={back} cancel="上一步" />
          <button className="inline dim justify-self-center text-[12.5px]" onClick={next}>先跳过，以后在设置里填</button>
        </>
      )}
      {step === 'plan' && (
        <>
          <PlanForm plan={plan.plan} onChange={(p, dates) => setPlan({ plan: p, dates })} />
          {error && <p className="warn px-1" role="alert">{error}</p>}
          <div className="flex gap-2">
            <button className="secondary !flex-none" onClick={back}>上一步</button>
            <button className="primary flex-1" onClick={savePlan}>{plan.dates ? '下一步' : '先跳过'}</button>
          </div>
        </>
      )}
      {step === 'last' && (
        <>
          {made && steps === AUTO ? (
            <div className="group home-tree">
              <b className="line">文件夹建好了，把文件放进去就行</b>
              {homeFolders(made.school).map(([folder, what]) => (
                <span key={what}>
                  <b className="line">{folder}</b>
                  <i>{what}</i>
                </span>
              ))}
              <button className="chip mt-1 justify-self-start" onClick={() => void backend.homeReveal().catch((e) => setError(String(e)))}>
                <Folder width={15} height={15} />
                打开看看
              </button>
            </div>
          ) : (
            <div className="group">
              <div className="row">
                <span>游戏</span>
                <FolderButton state={state} setting="games_root" />
              </div>
              <div className="row">
                <span>工作台</span>
                <FolderButton state={state} setting="workspace_root" />
              </div>
              <div className="row">
                <span>生活</span>
                <FolderButton state={state} setting="life_root" />
              </div>
            </div>
          )}
          <div className="group">
            <label className="row">
              <span>随 Windows 启动</span>
              <input type="checkbox" className="switch" checked={autostart} onChange={(e) => setAutostart(e.target.checked)} />
            </label>
          </div>
          {error && <p className="warn px-1" role="alert">{error}</p>}
          <div className="flex gap-2">
            <button className="secondary !flex-none" onClick={back}>上一步</button>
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

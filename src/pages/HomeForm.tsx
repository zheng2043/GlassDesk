import { useEffect, useState } from 'react'
import { backend } from '../backend'

/** 会建出来的文件夹，和各自放什么。名字和后台的 `home.rs` 一致 */
export const homeFolders = (school: string) => [
  ['APP', '生活：社交、音乐这类应用'],
  ['Game', '游戏的快捷方式'],
  [school, '课件和作业，按学年和学期分'],
  ['WorkSpace', '工作台：工作用的文件和应用'],
]

/** 填个名字，在「文档」里建好全部文件夹 */
export function HomeForm({ onMade, onBack }: { onMade: (schoolRoot: string, school: string) => void; onBack: () => void }) {
  const [name, setName] = useState('')
  const [school, setSchool] = useState('')
  const [plan, setPlan] = useState<{ path: string; exists: boolean } | null>(null)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const filled = !!name.trim() && !!school.trim()

  useEffect(() => {
    if (!filled) return (setPlan(null), setError(''))
    let live = true
    void backend.homePlan(name, school).then(
      (p) => live && (setPlan(p), setError('')),
      (e) => live && (setPlan(null), setError(String(e))),
    )
    return () => void (live = false)
  }, [name, school, filled])

  const make = async () => {
    setBusy(true)
    try {
      onMade(await backend.homeMake(name, school), school.trim())
    } catch (e) {
      setError(String(e))
      setBusy(false)
    }
  }
  return (
    <form className="grid gap-3" onSubmit={(e) => (e.preventDefault(), plan && !busy && void make())}>
      <div className="group">
        <label className="row">
          <span>你的名字</span>
          <input className="min-w-0 flex-1" autoFocus maxLength={40} placeholder="比如 小明" value={name} onChange={(e) => setName(e.target.value)} />
        </label>
        <label className="row">
          <span>学校名字</span>
          <input className="min-w-0 flex-1" maxLength={40} placeholder="比如 XMUM" value={school} onChange={(e) => setSchool(e.target.value)} />
        </label>
      </div>
      <div className="group home-tree">
        <b className="line">文档 › {name.trim() || '你的名字'}</b>
        {homeFolders(school.trim() || '学校名字').map(([folder, what]) => (
          <span key={what}>
            <b className="line">{folder}</b>
            <i>{what}</i>
          </span>
        ))}
      </div>
      {error ? (
        <p className="warn px-1" role="alert">{error}</p>
      ) : (
        <p className="note !pt-0">{plan ? `${plan.exists ? '已经有这个文件夹，会接着用，里面的东西不动：' : '会建在 '}${plan.path}` : '建好以后，把自己的文件放进去就会出现在面板上。'}</p>
      )}
      <div className="flex gap-2">
        <button type="button" className="secondary !flex-none" onClick={onBack}>上一步</button>
        <button className="primary flex-1" disabled={!plan || busy}>建好，下一步</button>
      </div>
    </form>
  )
}

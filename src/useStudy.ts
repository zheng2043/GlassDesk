import { useCallback, useEffect, useState } from 'react'
import { backend, type Study } from './backend'

type Attempt = (work: Promise<void>) => void
/** 只拿得到 attempt 的地方，用它来重新读取和说明出错 */
export const refresh = (attempt: Attempt) => () => attempt(Promise.resolve())
export const fail = (attempt: Attempt) => (e: unknown) => attempt(Promise.reject(e))

/** 读取课程。`sem` 是正在看的旧学期，不给就是现在的。展开时读一次，之后每几秒看一眼，在资源管理器里的改动也会出现。 */
export function useStudy(root: string | null | undefined, open: boolean, sem?: number) {
  const [data, setData] = useState<Study | null>(null)
  const [error, setError] = useState('')
  const load = useCallback(async () => {
    if (!root) return null
    try {
      const next = await backend.study(sem)
      setData(next)
      setError('')
      return next
    } catch (e) {
      setData(null)
      setError(String(e))
      return null
    }
  }, [root, sem])
  useEffect(() => {
    if (!open) return
    void load()
    const t = setInterval(load, 4000)
    return () => clearInterval(t)
  }, [load, open])
  const attempt = useCallback((work: Promise<void>) => void work.then(load, (e) => setError(String(e))), [load])
  return { data, error, load, attempt }
}

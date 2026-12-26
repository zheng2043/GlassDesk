import { backend } from './backend'
import type { FileDrop } from './drop'
import { File, Folder } from './icons'

/** 提交一份 Tutorial 或 Lab：选文件，或者把整个文件夹交上来。选的留在原处，交的是副本 */
export function Submit({ id, drop, before }: { id: number; drop: FileDrop<unknown>; before?: () => void }) {
  const go = async (folder: boolean) => {
    const picked = folder ? await backend.pickFolder('选择要提交的文件夹') : await backend.pickWork()
    const paths = typeof picked === 'string' ? [picked] : (picked ?? [])
    if (!paths.length) return
    before?.()
    await drop.run(backend.workDrop(paths, id, true))
  }
  return (
    <div className="submit">
      <button className="chip small" onClick={() => void go(false)}>
        <File width={14} height={14} />
        选文件
      </button>
      <button className="chip small" onClick={() => void go(true)}>
        <Folder width={14} height={14} />
        选文件夹
      </button>
      <span className="dim">或直接拖到这里</span>
    </div>
  )
}

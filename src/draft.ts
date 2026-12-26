import type { Backend } from './backend'

type Api = Pick<Backend, 'noteRead' | 'noteSave' | 'noteClear'>
/** 一直在写时，每隔这么久存一次 */
const EVERY = 800

/**
 * 正在写的一份笔记。它不属于任何界面，所以面板收起、换页或存盘失败时，没存上的字都还在这里。
 * 读和存排成一队，前一次没做完不会开始下一次。
 */
export class Draft {
  text = ''
  ready = false
  error = ''
  message = ''
  private saved = ''
  private stamp: string | null = null
  private timer = 0
  private queue: Promise<void> = Promise.resolve()
  private listeners = new Set<() => void>()

  constructor(
    readonly id: number,
    private api: Api,
  ) {}

  /** 清空不算改动：关掉时才处理，免得手滑清空就把原来的盖掉 */
  get dirty() {
    return this.text !== this.saved && this.text.trim() !== ''
  }
  get exists() {
    return this.stamp !== null
  }

  /** 还有界面开着它 */
  get watched() {
    return this.listeners.size > 0
  }

  watch(f: () => void) {
    this.listeners.add(f)
    return () => void this.listeners.delete(f)
  }
  private tell() {
    this.listeners.forEach((f) => f())
  }
  private then(work: () => Promise<void>) {
    this.queue = this.queue.then(work).then(() => this.tell())
    return this.queue
  }

  /** 还有没存上的字时不重新读 */
  load() {
    return this.then(async () => {
      if (this.ready && this.text !== this.saved) return
      try {
        const note = await this.api.noteRead(this.id)
        if (this.ready && this.text !== this.saved) return
        this.text = this.saved = note?.text ?? ''
        this.stamp = note?.stamp ?? null
        this.ready = true
        this.error = ''
      } catch (e) {
        this.error = String(e)
      }
    })
  }

  type(text: string) {
    this.text = text
    this.timer ||= setTimeout(() => void this.flush(), EVERY) as unknown as number
    this.tell()
  }

  flush() {
    clearTimeout(this.timer)
    this.timer = 0
    return this.then(async () => {
      while (this.ready && this.dirty) {
        const text = this.text
        try {
          const done = await this.api.noteSave(this.id, text, this.stamp)
          this.stamp = done.stamp
          this.saved = text
          this.error = ''
          if (done.message) this.message = done.message
        } catch (e) {
          this.error = String(e)
          return
        }
      }
    })
  }

  /** 离开这份笔记。清空了的，把文件放进回收站，里面还是清空之前的内容 */
  async close() {
    await this.flush()
    await this.then(async () => {
      if (this.ready && this.exists && !this.text.trim()) await this.remove()
    })
    return !this.dirty
  }

  private async remove() {
    try {
      await this.api.noteClear(this.id)
      this.text = this.saved = ''
      this.stamp = null
    } catch (e) {
      this.error = String(e)
    }
  }

  clear() {
    clearTimeout(this.timer)
    this.timer = 0
    return this.then(() => this.remove())
  }
}

const drafts = new Map<number, Draft>()

export function draftOf(id: number, api: Api): Draft {
  let d = drafts.get(id)
  if (!d) drafts.set(id, (d = new Draft(id, api)))
  return d
}
/** 存好了就忘掉；没存上的留着，下次打开还在 */
export async function leave(d: Draft) {
  if ((await d.close()) && !d.watched) drafts.delete(d.id)
}

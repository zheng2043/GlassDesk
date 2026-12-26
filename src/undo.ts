import type { Undone } from './backend'

/** 撤销以后告诉用户的话。只有全都撤成了才说已放回。 */
export function undone({ back, binned, failed }: Undone): { text: string; tone: 'done' | 'failed' } {
  if (failed.length) {
    const some = back + binned
    return { tone: 'failed', text: `${some ? `放回了 ${some} 项，` : ''}没放回 ${failed.join('；')}` }
  }
  if (!back && !binned) return { tone: 'failed', text: '没有可以撤销的了' }
  // 当时按着 Ctrl 复制进来的：原来的一直在原处，这里的副本进回收站
  return { tone: 'done', text: back ? '已放回' : '已撤销，副本在回收站' }
}

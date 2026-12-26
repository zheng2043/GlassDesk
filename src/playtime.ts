/** 图标下面和详情里的时长，seconds 是秒 */
export function playtime(seconds: number): string {
  const minutes = Math.floor(seconds / 60)
  if (minutes < 60) return `${minutes} 分钟`
  const hours = seconds / 3600
  return `${hours < 100 ? Math.floor(hours * 10) / 10 : Math.floor(hours)} 小时`
}

/** 顶部的今日总时长，写到分钟 */
export function longPlaytime(seconds: number): string {
  const minutes = Math.floor(seconds / 60)
  if (minutes < 60) return `${minutes} 分钟`
  return `${Math.floor(minutes / 60)} 小时${minutes % 60 ? ` ${minutes % 60} 分钟` : ''}`
}

/** 「2」是 2 小时，「1.5」是一个半小时，「-0.5」是减半小时；看不懂时返回 null。返回分钟 */
export function parseHours(text: string): number | null {
  const n = Number(text.trim().replace('−', '-'))
  return text.trim() && Number.isFinite(n) && n !== 0 && Math.abs(n) <= 10_000 ? Math.round(n * 60) : null
}

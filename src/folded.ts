/** 收起来的分区记在一个设置里，用逗号隔开，下次打开还是这样 */
const list = (settings: Record<string, string>) => (settings.folded ?? '').split(',').filter(Boolean)
export const isFolded = (settings: Record<string, string>, id: string) => list(settings).includes(id)
export const toggled = (settings: Record<string, string>, id: string) =>
  (isFolded(settings, id) ? list(settings).filter((x) => x !== id) : [...list(settings), id]).join(',')

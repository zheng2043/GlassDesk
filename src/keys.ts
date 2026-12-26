type Press = Pick<KeyboardEvent, 'code' | 'ctrlKey' | 'altKey' | 'shiftKey' | 'metaKey'>

const ALLOWED = /^(Key[A-Z]|Digit\d|F([1-9]|1[01])|Space|Arrow(Up|Down|Left|Right)|Minus|Equal|Comma|Period|Slash|Semicolon|Backquote)$/
const MODIFIER = /^(Control|Alt|Shift|Meta|OS)/

/** 把按键变成全局快捷键。只按了修饰键时两个字段都为空，继续等。 */
export function accelerator(e: Press): { keys?: string; problem?: string } {
  if (MODIFIER.test(e.code)) return {}
  if (e.metaKey) return { problem: '带 Windows 键的组合留给系统使用' }
  if (e.code === 'F12') return { problem: 'F12 由系统保留，换一个试试' }
  if (!ALLOWED.test(e.code)) return { problem: '这个键不能用作快捷键' }
  // 单个字母或只加 Shift 会挡住正常打字
  if (!e.ctrlKey && !e.altKey && !e.code.startsWith('F')) return { problem: '请加上 Ctrl 或 Alt' }
  const mods = [e.ctrlKey && 'Ctrl', e.altKey && 'Alt', e.shiftKey && 'Shift'].filter(Boolean)
  return { keys: [...mods, e.code].join('+') }
}

const NAMES: Record<string, string> = {
  Space: '空格', ArrowUp: '↑', ArrowDown: '↓', ArrowLeft: '←', ArrowRight: '→',
  Minus: '-', Equal: '=', Comma: ',', Period: '.', Slash: '/', Semicolon: ';', Backquote: '`',
}

export const pretty = (keys: string) =>
  keys ? keys.split('+').map((k) => NAMES[k] ?? k.replace(/^(Key|Digit)/, '')).join(' + ') : '未设置'

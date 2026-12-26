export const AIS = { claude: 'Claude', chatgpt: 'ChatGPT' } as const
export type AiId = keyof typeof AIS

/** 选了哪个；没选过，或者存着现在没有的，就当没选 */
export const chosen = (settings: Record<string, string>): AiId | undefined => (settings.ai in AIS ? (settings.ai as AiId) : undefined)

/** 用户选了用 Edge 小窗口打开的。和后台的 `choice` 一致 */
export const inEdge = (settings: Record<string, string>, ai: string): boolean => (settings.ai_edge ?? '').split(',').includes(ai)

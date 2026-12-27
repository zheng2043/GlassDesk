export const AIS = { claude: 'Claude', chatgpt: 'ChatGPT', doubao: '豆包', deepseek: 'DeepSeek' } as const
export type AiId = keyof typeof AIS

/** 选了哪个；没选过，或者存着现在没有的，就当没选 */
export const chosen = (settings: Record<string, string>): AiId | undefined => (settings.ai in AIS ? (settings.ai as AiId) : undefined)

/** 点了 Google 或 Apple 登录时，改用什么办法 */
export const SIGN_IN: Record<AiId, string> = {
  claude: '在下面的邮箱框里填同一个邮箱就能登录：用浏览器打开邮件里的链接，显示验证码的话填回这里。',
  chatgpt: '在下面的邮箱框里填同一个邮箱就能登录。',
  doubao: '改用手机号或抖音登录。',
  deepseek: '改用手机号，或者邮箱和密码登录。',
}

/** 用户选了用 Edge 小窗口打开的。和后台的 `choice` 一致 */
export const inEdge = (settings: Record<string, string>, ai: string): boolean => (settings.ai_edge ?? '').split(',').includes(ai)

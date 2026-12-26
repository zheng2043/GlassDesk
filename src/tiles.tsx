import { useEffect, useState, type ReactNode } from 'react'

const icons = new Map<string, string>()

/** 图标取一次就留着。`key` 变了会重新取 */
export function useIcon(key: string, get: () => Promise<string>) {
  const [src, setSrc] = useState(icons.get(key))
  useEffect(() => {
    setSrc(icons.get(key))
    if (icons.has(key)) return
    let live = true
    get().then(
      (url) => {
        icons.set(key, url)
        if (live) setSrc(url)
      },
      () => {},
    )
    return () => void (live = false)
  }, [key])
  return src
}

/** 只有 32 点的老图标放大会糊，所以按原大小放在一块底板上 */
export function TileIcon({ src, children }: { src?: string; children: ReactNode }) {
  const [small, setSmall] = useState(false)
  if (!src) return children
  return <img src={src} alt="" draggable={false} data-small={small || undefined} onLoad={(e) => setSmall(e.currentTarget.naturalWidth < 44 * devicePixelRatio && e.currentTarget.naturalWidth < 64)} />
}

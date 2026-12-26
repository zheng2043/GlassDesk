const SIDE = 256

/** 裁成方形图标：照片取中间填满；带透明的图（多半是标志）完整放进去。 */
export async function squareIcon(url: string): Promise<string> {
  const img = new Image()
  img.src = url
  await img.decode().catch(() => Promise.reject('这张图打不开，换一张试试'))
  const c = document.createElement('canvas')
  c.width = c.height = SIDE
  const g = c.getContext('2d')!
  g.imageSmoothingQuality = 'high'
  const draw = (scale: number) => {
    g.clearRect(0, 0, SIDE, SIDE)
    const [w, h] = [img.naturalWidth * scale, img.naturalHeight * scale]
    g.drawImage(img, (SIDE - w) / 2, (SIDE - h) / 2, w, h)
  }
  draw(SIDE / Math.max(img.naturalWidth, img.naturalHeight))
  const [w, h] = [img.naturalWidth, img.naturalHeight].map((n) => (n * SIDE) / Math.max(img.naturalWidth, img.naturalHeight))
  // 图的四个角都不透明，就当作照片
  const corners = [[0, 0], [1, 0], [0, 1], [1, 1]].map(([x, y]) => g.getImageData((SIDE - w) / 2 + 2 + x * (w - 5), (SIDE - h) / 2 + 2 + y * (h - 5), 1, 1).data[3])
  if (corners.every((a) => a > 250)) {
    draw(SIDE / Math.min(img.naturalWidth, img.naturalHeight))
    g.globalCompositeOperation = 'destination-in'
    g.beginPath()
    g.roundRect(0, 0, SIDE, SIDE, 52)
    g.fill()
  }
  return c.toDataURL('image/png')
}

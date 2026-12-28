/** AI 在旁边或正在弹出、收回时的玻璃：面板和气泡连成一整块，外形每一帧由 `shape.ts` 填进来。 */
export function Goo({ solid }: { solid: boolean }) {
  return (
    <div className="goo" data-solid={solid || undefined} aria-hidden>
      <svg>
        <defs>
          <filter id="goo-soft" x="-5%" y="-5%" width="110%" height="110%">
            <feGaussianBlur stdDeviation="7" />
          </filter>
          <filter id="burst-soft" x="-60%" y="-60%" width="220%" height="220%">
            <feGaussianBlur stdDeviation="1.1" />
          </filter>
        </defs>
        <path className="goo-shadow" />
      </svg>
      <div className="goo-glass">
        <div className="goo-view" />
        <div className="goo-tint" />
      </div>
      <svg>
        <defs>
          <clipPath id="goo-inside">
            <path />
          </clipPath>
          <linearGradient id="goo-rim" x1="0" y1="0" x2="0" y2="1">
            <stop offset="0" stopColor="#fff" stopOpacity="0.95" />
            <stop offset="0.12" stopColor="#fff" stopOpacity="0.5" />
            <stop offset="0.8" stopColor="#fff" stopOpacity="0.3" />
            <stop offset="1" stopColor="#d6ebff" stopOpacity="0.65" />
          </linearGradient>
        </defs>
        <g clipPath="url(#goo-inside)">
          <path className="goo-glow" />
          <path className="goo-rim" />
        </g>
        <g className="goo-bits" />
      </svg>
    </div>
  )
}

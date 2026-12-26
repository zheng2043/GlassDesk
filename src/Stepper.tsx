import type { ReactNode } from 'react'
import { Minus, Plus } from './icons'

/** 减号、数字、加号。`value` 为空表示还没填，按加号从 `from` 开始。 */
export function Stepper({ label, value, min, max, from = min, unit = '', onChange, small }: {
  label: string
  value: number | null
  min: number
  max: number
  from?: number
  unit?: ReactNode
  onChange: (v: number) => void
  small?: boolean
}) {
  const to = (v: number) => onChange(Math.min(max, Math.max(min, v)))
  return (
    <span className="stepper" role="group" aria-label={label} data-small={small || undefined}>
      <button type="button" className="round tiny" aria-label={`${label}减少`} disabled={value === null || value <= min} onClick={() => to(value! - 1)}>
        <Minus />
      </button>
      <input
        aria-label={label}
        inputMode="numeric"
        value={value ?? ''}
        placeholder="?"
        onChange={(e) => {
          const n = parseInt(e.target.value.replace(/\D/g, '').slice(-2), 10)
          if (!Number.isNaN(n)) to(n)
        }}
      />
      <button type="button" className="round tiny" aria-label={`${label}增加`} disabled={value !== null && value >= max} onClick={() => to(value === null ? from : value + 1)}>
        <Plus />
      </button>
      {unit && <span className="dim">{unit}</span>}
    </span>
  )
}

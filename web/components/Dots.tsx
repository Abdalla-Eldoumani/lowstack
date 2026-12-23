import { colour } from '@/lib/screen'

/** A small picture as you would draw it on the board's screen, for decoration only. */
export function Dots({ rows, className }: { rows: string[]; className?: string }) {
  const paths = new Map<number, string>()
  rows.forEach((row, y) =>
    [...row].forEach((c, x) => {
      const v = Number.parseInt(c, 16)
      if (v) paths.set(v, `${paths.get(v) ?? ''}M${x} ${y}h.88v.88h-.88z`)
    }),
  )
  return (
    <svg className={className} viewBox="-0.6 -0.6 17.1 17.1" aria-hidden="true" focusable="false">
      <rect x="-0.6" y="-0.6" width="17.1" height="17.1" rx="0.9" fill={colour(0)[1]} />
      {[...paths].map(([v, d]) => (
        <path key={v} d={d} fill={colour(v)[1]} />
      ))}
    </svg>
  )
}

'use client'

import type { Lane, Look } from '@/lib/engine'
import { useScrolls } from '@/lib/useScrolls'
import { useMemo, useRef } from 'react'
import css from './Values.module.css'

/** More than this is slow to draw, and nobody reads it. */
const ROWS = 60
const COLUMNS = 40

/** The table that people draw on paper when they follow a program: a row for every line that ran. */
export function Values({ machine, step, still }: { machine: Look; step: number; still?: boolean }) {
  const box = useRef<HTMLDivElement>(null)
  const keys = useScrolls(box)
  const all = machine.overview.steps
  // While a question is open, nobody gets to see what comes next.
  const total = still ? step : all
  const start = total <= ROWS ? 0 : Math.max(0, Math.min(total - ROWS, Math.floor((step - 12) / 30) * 30))
  const end = Math.min(total, start + ROWS)
  const lanes = useMemo(
    // One step more tells apart what is still there and what has just gone.
    () => machine.lanes(start, Math.min(all, end + 1)).filter((l) => l.changes.some((c) => c[0] <= end && c[2])),
    [machine, start, end, all],
  )
  const shown = lanes.slice(0, COLUMNS)

  const calls: { id: string; func: string; lanes: Lane[] }[] = []
  for (const l of shown) {
    const id = l.id.split('.', 1)[0] ?? ''
    const last = calls.at(-1)
    if (last && (last.id === id || !l.func)) last.lanes.push(l)
    else calls.push({ id, func: l.func, lanes: [l] })
  }
  const at = (l: Lane, k: number) =>
    k >= l.from && (k < l.to || (k === l.to && k === all)) ? l.changes.findLast((c) => c[0] <= k) : undefined
  const begin = shown.some((l) => at(l, start)?.[2]) ? start : start + 1
  const rows = Array.from({ length: Math.max(0, end - begin + 1) }, (_, i) => begin + i)

  if (!shown.length || !rows.length) return <p>No variable holds anything yet.</p>
  return (
    <div className={css.box} ref={box} role="group" aria-label="The same as a table" {...keys}>
      <table>
        <thead>
          {calls.some((c) => c.func) && (
            <tr>
              <td />
              {calls.map((c) => (
                <th key={c.id} scope="colgroup" colSpan={c.lanes.length}>
                  {c.func || 'global'}
                </th>
              ))}
            </tr>
          )}
          <tr>
            <th scope="col">after line</th>
            {shown.map((l) => (
              <th key={l.id} scope="col">
                {l.name}
              </th>
            ))}
          </tr>
        </thead>
        <tbody>
          {rows.map((k) => (
            <tr key={k} aria-current={k === step ? 'step' : undefined}>
              <th scope="row">{k ? machine.lines[k - 1] : 'start'}</th>
              {shown.map((l) => {
                const c = at(l, k)
                return (
                  <td key={l.id} className={c?.[0] === k && c[2] ? css.fresh : undefined}>
                    {c && (c[2] ? c[1] : 'not set')}
                  </td>
                )
              })}
            </tr>
          ))}
        </tbody>
      </table>
      {lanes.length > COLUMNS && <p>{lanes.length - COLUMNS} more variables are not shown.</p>}
    </div>
  )
}

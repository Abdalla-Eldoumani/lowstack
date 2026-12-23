import type { Machine } from '@/lib/engine'
import { useMemo } from 'react'
import css from './Listing.module.css'
import { hex } from './Memory'

/** The program as the processor gets it. The instructions of the line that runs next are marked. */
export function Listing({ machine, step }: { machine: Machine; step: number }) {
  const rows = useMemo(() => machine.listing(), [machine])
  const { line, pc } = machine.state(step)
  return (
    <div className={css.listing} role="region" aria-label="Instructions" tabIndex={0}>
      <table>
        <thead className="unseen">
          <tr>
            <th scope="col">Address</th>
            <th scope="col">Instruction</th>
            <th scope="col">Made from line</th>
          </tr>
        </thead>
        <tbody>
          {rows.map(([addr, text, from, label], i) => (
            <tr
              key={`${addr}${i}`}
              className={`${label ? css.label : ''} ${!label && from === line ? css.mine : ''} ${!label && addr === pc ? css.next : ''} ${
                !label && from > 0 && rows[i - 1]?.[2] !== from ? css.first : ''
              }`}
            >
              <td>{label ? '' : hex(addr)}</td>
              <td>{label ? `${text}:` : text}</td>
              <td>{!label && from > 0 && rows[i - 1]?.[2] !== from ? from : ''}</td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  )
}

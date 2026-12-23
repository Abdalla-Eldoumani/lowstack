import type { Machine } from '@/lib/engine'
import css from './Bytes.module.css'
import { hex } from './Memory'

const two = (b: number | null) => (b === null ? '??' : b.toString(16).padStart(2, '0'))

/** The stack byte by byte, high addresses on top. What the compiler keeps between the variables shows as well. */
export function Bytes({ machine, step }: { machine: Machine; step: number }) {
  const rows = machine
    .stackBytes(step)
    .filter((r) => r.owner || r.bytes.some((b) => b !== null))
    .reverse()
  const before = new Map(step > 0 ? machine.stackBytes(step - 1).map((r) => [r.addr, r.bytes]) : [])
  return (
    <table className={css.bytes}>
      <thead>
        <tr>
          <th scope="col">Address</th>
          {[0, 1, 2, 3].map((i) => (
            <th key={i} scope="col">
              +{i}
            </th>
          ))}
          <th scope="col">What it is</th>
        </tr>
      </thead>
      <tbody>
        {rows.map((r) => (
          <tr key={r.addr} className={/return address/.test(r.owner) ? css.back : undefined}>
            <th scope="row">{hex(r.addr)}</th>
            {r.bytes.map((b, i) => (
              <td key={i} className={b !== null && before.get(r.addr)?.[i] !== b ? css.changed : undefined}>
                {two(b)}
              </td>
            ))}
            <td>{r.owner || 'nothing'}</td>
          </tr>
        ))}
      </tbody>
    </table>
  )
}

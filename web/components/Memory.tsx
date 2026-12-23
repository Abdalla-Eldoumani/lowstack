'use client'

import type { Cell, Look, Register, State, Variable } from '@/lib/engine'
import { colour, type WireOf } from '@/lib/wires'
import { useId, useLayoutEffect, useRef, useState } from 'react'
import css from './Memory.module.css'

interface Props {
  machine: Look
  step: number
  wire: WireOf
  bits?: boolean
}

export const hex = (n: number) => `0x${n.toString(16).padStart(4, '0')}`

/** Said in the box of a pointer. An address alone tells nobody whether it is a good one. */
const GONE: Record<string, string> = { null: '', dead: 'points to something that is gone', wild: 'points to nothing of yours' }

function Value({ cell, single }: { cell: Cell; single: boolean }) {
  const p = cell.points
  const leads = p && (p.state === 'ok' || p.state === 'end')
  return (
    <span
      className={`${css.value} ${cell.set ? '' : css.unset} ${cell.changed ? css.changed : ''}`}
      data-at={cell.addr}
      data-size={cell.size}
      data-to={leads ? p.addr : undefined}
      data-state={p?.state}
    >
      {cell.set ? (p?.state === 'null' ? 'NULL' : cell.value) : single ? 'not set' : '?'}
      {p && <span className="unseen">{GONE[p.state] ?? `, points to ${p.to}`}</span>}
    </span>
  )
}

/** Eight switches for the lowest eight bits, with their values above. */
function Bits({ value }: { value: number }) {
  return (
    <span className={css.bits} aria-label={`in binary ${(value & 255).toString(2).padStart(8, '0')}`} role="img">
      {[7, 6, 5, 4, 3, 2, 1, 0].map((b) => (
        <span key={b} className={(value >> b) & 1 ? css.on : ''}>
          <small>{1 << b}</small>
          {(value >> b) & 1}
        </span>
      ))}
    </span>
  )
}

function Row({ v, func, wire, bits }: { v: Variable; func: string; wire: WireOf; bits?: boolean }) {
  const many = v.cells.length > 1
  const first = v.cells[0]
  const number = first && first.set && !first.points ? Number(first.value) : NaN
  return (
    <tr className={many ? css.wide : undefined}>
      <td className={css.addr}>{v.addr < 0 ? '' : hex(v.addr)}</td>
      <th scope="row" className={css.name} style={{ '--wire': colour(wire(func, v.name)) } as React.CSSProperties}>
        <span>{v.name || <span className="unseen">no name</span>}</span>
        {v.line && <small>line {v.line}</small>}
      </th>
      <td>
        <span className={css.cells} data-many={many || undefined}>
          {v.cells.map((c) => (
            <span key={c.addr} className={css.cell}>
              <Value cell={c} single={!many} />
              {many && <small>{c.path.replace(/^\[(\d+)\]$/, '$1').replace(/^\./, '')}</small>}
            </span>
          ))}
          {v.more > 0 && <span className={css.more}>and {v.more} more</span>}
        </span>
        {v.note && <span className={css.more}>{v.note}</span>}
        {v.text !== undefined && <span className={css.text}>reads as {v.text}</span>}
        {bits && !many && Number.isInteger(number) && <Bits value={number} />}
      </td>
    </tr>
  )
}

function Group({
  title,
  note,
  vars,
  func,
  wire,
  bits,
}: {
  title: string
  note?: string
  vars: Variable[]
  func: string
  wire: WireOf
  bits?: boolean
}) {
  return (
    <table className={css.group}>
      <caption>
        <strong>{title}</strong> {note}
      </caption>
      <thead className="unseen">
        <tr>
          <th scope="col">Address</th>
          <th scope="col">Name</th>
          <th scope="col">Value</th>
        </tr>
      </thead>
      <tbody>
        {vars.map((v) => (
          <Row key={v.id} v={v} func={func} wire={wire} bits={bits} />
        ))}
        {vars.length === 0 && (
          <tr>
            <td colSpan={3} className={css.none}>
              no variables yet
            </td>
          </tr>
        )}
      </tbody>
    </table>
  )
}

const GAP = 9
const ROUND = 7

/** A path along right angles with rounded corners, the way a trace runs on a circuit board. */
function trace(points: [number, number][]): string {
  let d = `M${points[0]?.join(' ')}`
  for (let i = 1; i < points.length - 1; i++) {
    const [a, b, c] = [points[i - 1], points[i], points[i + 1]]
    if (!a || !b || !c) continue
    const cut = (from: [number, number], by: number): [number, number] => {
      const far = Math.hypot(from[0] - b[0], from[1] - b[1]) || 1
      const t = Math.min(by, far / 2) / far
      return [b[0] + (from[0] - b[0]) * t, b[1] + (from[1] - b[1]) * t]
    }
    d += `L${cut(a, ROUND).join(' ')}Q${b.join(' ')} ${cut(c, ROUND).join(' ')}`
  }
  return `${d}L${points.at(-1)?.join(' ')}`
}

interface Drawn {
  traces: { d: string; ends: boolean }[]
  size: [number, number]
}

/** Lines from every pointer to what it points to, measured from the boxes on the page. */
function useTraces(box: React.RefObject<HTMLDivElement | null>, state: State): Drawn {
  const [drawn, setDrawn] = useState<Drawn>({ traces: [], size: [0, 0] })
  useLayoutEffect(() => {
    const el = box.current
    if (!el) return
    const draw = () => {
      const zero = el.getBoundingClientRect()
      const cells = [...el.querySelectorAll<HTMLElement>('[data-at]')].map((node) => {
        const r = node.getBoundingClientRect()
        const row = node.closest('[data-many]')
        const last = !row || node.parentElement === row.lastElementChild
        return {
          at: Number(node.dataset.at),
          end: Number(node.dataset.at) + Number(node.dataset.size),
          to: Number(node.dataset.to),
          past: node.dataset.state === 'end',
          many: row !== null,
          last,
          left: r.left - zero.left,
          right: r.right - zero.left,
          top: r.top - zero.top,
          middle: r.top + r.height / 2 - zero.top,
        }
      })
      const edge = Math.max(0, ...cells.map((c) => c.right))
      const lead = (c: (typeof cells)[number]) => cells.find((t) => t.at === c.to && !c.past) ?? cells.find((t) => t.end === c.to && c.past)
      // Short lines run closest to the boxes, so that the long ones go around them.
      const pointers = cells
        .filter((c) => c.to && lead(c) && lead(c) !== c)
        .sort((a, b) => Math.abs((lead(a)?.top ?? 0) - a.top) - Math.abs((lead(b)?.top ?? 0) - b.top))
      const traces = pointers.flatMap((c, i) => {
        const target = lead(c)
        if (!target) return []
        const x = edge + 14 + i * GAP
        const away: [number, number][] = c.last
          ? [[c.right, c.middle]]
          : [
              [(c.left + c.right) / 2, c.top],
              [(c.left + c.right) / 2, c.top - 6],
            ]
        const level = c.last ? c.middle : c.top - 6
        // Several pointers may lead to one box. They arrive side by side instead of on one spot.
        const same = pointers.slice(0, i).filter((p) => p.to === c.to && p.past === c.past).length
        let home: [number, number][]
        if (target.many) {
          const at = c.past ? target.right + 3 : Math.min(target.right - 4, (target.left + target.right) / 2 + same * 7)
          home = [
            [x, target.top - 11],
            [at, target.top - 11],
            [at, target.top - 1],
          ]
        } else {
          const y = target.middle + same * 6
          home = [
            [x, y],
            [target.right + 2, y],
          ]
        }
        return [{ d: trace([...away, [x, level], ...home]), ends: c.past }]
      })
      setDrawn({ traces, size: [edge + 26 + pointers.length * GAP, el.scrollHeight] })
    }
    draw()
    const watch = new ResizeObserver(draw)
    watch.observe(el)
    return () => watch.disconnect()
  }, [box, state])
  return drawn
}

/** A register looks like a variable that has no address. */
const register = (r: Register): Variable => ({
  id: r.name,
  name: r.name,
  ty: '',
  addr: -1,
  size: 4,
  cells: [
    {
      path: '',
      addr: -1,
      size: 4,
      value: r.real ?? (r.points || r.name === 'sp' || r.name === 'ra' ? hex(r.value) : String(r.value | 0)),
      set: r.set,
      changed: r.changed,
      points: r.points,
    },
  ],
  more: 0,
  note: r.note,
  param: false,
})

const word = (c: Cell): Variable => ({
  id: `s${c.addr}`,
  name: c.path,
  ty: '',
  addr: c.addr,
  size: c.size,
  cells: [{ ...c, path: '' }],
  more: 0,
  param: false,
})

/** Memory as boxes: one group per running call, the newest at the bottom, where the addresses are lowest. */
export function Memory({ machine, step, wire, bits }: Props) {
  const state = machine.state(step)
  const box = useRef<HTMLDivElement>(null)
  const { traces, size } = useTraces(box, state)
  const running = state.frames.length
  const given = state.heap.filter((v) => v.line === undefined)
  const made = state.heap.filter((v) => v.line !== undefined)
  const handed = given.length > 0 && <Group title="Handed over" note="there before it began" vars={given} func="" wire={wire} />
  if (machine.lang === 'asm') {
    const used = state.regs.filter((r) => wire('', r.name) !== undefined)
    return (
      <div className={css.memory} ref={box} style={{ minWidth: size[0] }}>
        <Group title="Registers" note="inside the processor" vars={used.map(register)} func="" wire={wire} bits={bits} />
        {state.globals.length > 0 && <Group title="Data" note="in memory" vars={state.globals} func="" wire={wire} bits={bits} />}
        {handed}
        {state.stack.length > 0 && (
          <Group title="Stack" note="in memory, from sp upwards" vars={[...state.stack].reverse().map(word)} func="" wire={wire} />
        )}
        <Traces traces={traces} size={size} />
      </div>
    )
  }
  return (
    <div className={css.memory} ref={box} style={{ minWidth: size[0] }}>
      {state.globals.length > 0 && <Group title="Outside all functions" vars={state.globals} func="" wire={wire} bits={bits} />}
      {state.frames.map((f, i) => (
        <Group
          key={f.id}
          title={f.name}
          note={i === running - 1 ? undefined : `waiting on line ${f.line}`}
          vars={f.vars}
          func={f.name}
          wire={wire}
          bits={bits}
        />
      ))}
      {running === 0 && <p className={css.none}>The program is over, and its variables are gone.</p>}
      {handed}
      {made.length > 0 && <Group title="From malloc" note="there until it is freed" vars={made} func="malloc" wire={wire} />}
      <Traces traces={traces} size={size} />
    </div>
  )
}

function Traces({ traces, size }: Drawn) {
  const id = useId()
  return (
    <svg className={css.traces} width={size[0]} height={size[1]} aria-hidden="true">
      <defs>
        <marker id={id} viewBox="0 0 10 10" refX="8.6" refY="5" markerWidth="4.6" markerHeight="4.6" orient="auto">
          <path d="M0 0 10 5 0 10z" fill="context-stroke" />
        </marker>
      </defs>
      {traces.map((t, i) => (
        <path key={i} d={t.d} className={t.ends ? css.edge : undefined} markerEnd={`url(#${id})`} />
      ))}
    </svg>
  )
}

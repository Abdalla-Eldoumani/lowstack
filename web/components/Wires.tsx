'use client'

import type { Lane, Look } from '@/lib/engine'
import { useScrolls } from '@/lib/useScrolls'
import { colour, line, type WireOf } from '@/lib/wires'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import css from './Wires.module.css'

interface Props {
  machine: Look
  step: number
  /** Without it the picture stands still, and what comes next stays hidden: a question is open. */
  go?: (step: number) => void
  wire: WireOf
  /** Written where the rest of the run would be. */
  wait?: string
}

/** Steps drawn at once. Enough to see where you are, few enough to stay quick. */
const WINDOW = 160
const HALF = WINDOW / 2

const HEAD = 30
const HEADER = 18

interface Placed {
  lane: Lane
  y: number
  wire: number | undefined
}

interface Box {
  name: string
  from: number
  to: number
  y: number
  height: number
}

/** The call a lane belongs to. Globals and registers are there from start to end. */
const owner = (lane: Lane) => (/^\d/.test(lane.id) ? (lane.id.split('.', 1)[0] ?? '') : 'all')

/** Gives every lane a row. A call gets its rows below its caller's, and gives them back at the end. */
function arrange(lanes: Lane[], wire: WireOf, height: number) {
  const groups = new Map<string, Lane[]>()
  for (const l of lanes) groups.set(owner(l), [...(groups.get(owner(l)) ?? []), l])
  const busy: { y: number; end: number; until: number }[] = []
  const placed: Placed[] = []
  const boxes: Box[] = []
  let bottom = 0
  for (const group of groups.values()) {
    const from = Math.min(...group.map((l) => l.from))
    const to = Math.max(...group.map((l) => l.to))
    const named = group[0]?.func ?? ''
    const tall = group.length * height + (named ? HEADER : 0)
    let y = 0
    for (;;) {
      const clash = busy.find((b) => b.until + 1 > from && b.y < y + tall && b.end > y)
      if (!clash) break
      y = clash.end + 8
    }
    busy.push({ y, end: y + tall, until: to })
    if (named) boxes.push({ name: named, from, to, y, height: tall })
    group.forEach((lane, i) => placed.push({ lane, y: y + (named ? HEADER : 0) + height * (i + 0.5), wire: wire(lane.func, lane.name) }))
    bottom = Math.max(bottom, y + tall)
  }
  return { placed, boxes, height: bottom }
}

const short = (text: string, room: number) => {
  const most = Math.floor((room - 12) / 8)
  if (text.length <= most) return text
  return most >= 5 ? `${text.slice(0, most - 1)}…` : ''
}

/** How wide a letter of a name is. */
const LETTER = 8.5

/** A name that is too long loses its beginning, because elements differ at the end. */
const ending = (name: string, room: number) => {
  const most = Math.floor(room / LETTER)
  return name.length <= most ? name : `…${name.slice(1 - most)}`
}

const tagWidth = (text: string) => text.length * 8 + 9

function Tag({ x, y, text, fresh }: { x: number; y: number; text: string; fresh?: boolean }) {
  return (
    <g>
      <rect className={`${css.tag} ${fresh ? css.fresh : ''}`} x={x + 5} y={y - 10} width={tagWidth(text)} height={20} rx={3} />
      <text className={css.value} x={x + 9.5} y={y + 4.5}>
        {text}
      </text>
    </g>
  )
}

export function Wires({ machine, step, go, wire, wait }: Props) {
  const total = machine.overview.steps
  const box = useRef<HTMLDivElement>(null)
  const [room, setRoom] = useState(0)
  const keys = useScrolls(box, room > 0)

  useLayoutEffect(() => {
    const el = box.current
    if (!el) return
    const measure = () => setRoom(el.clientWidth)
    measure()
    const watch = new ResizeObserver(measure)
    watch.observe(el)
    return () => watch.disconnect()
  }, [])

  const start = total <= WINDOW ? 0 : Math.max(0, Math.min(total - WINDOW, Math.floor((step - 24) / HALF) * HALF))
  const end = Math.min(total, start + WINDOW)
  const lanes = useMemo(() => machine.lanes(start, end), [machine, start, end])
  const height = lanes.length > 9 ? 25 : 34
  const { placed, boxes, height: tall } = useMemo(() => arrange(lanes, wire, height), [lanes, wire, height])

  const narrow = room < 560
  const longest = Math.max(...lanes.map((l) => l.name.length), 0)
  const gutter = Math.max(narrow ? 64 : 92, Math.min(narrow ? 98 : 152, longest * LETTER + 18))
  const count = Math.max(1, end - start)
  const width = Math.max(count > 26 ? 34 : 44, Math.min(134, (room - gutter - 16) / count))
  const x = (k: number) => (k - start) * width
  const cursor = x(step)
  const whole = count * width + 16

  // Keep the present in view, with more past than future beside it.
  useEffect(() => {
    const el = box.current
    if (!el) return
    const seen = el.clientWidth - gutter
    const at = cursor - el.scrollLeft
    if (at < width || at > seen - width * 2) {
      el.scrollTo({ left: cursor - seen * 0.62, behavior: 'smooth' })
    }
  }, [cursor, gutter, width])

  const drag = (e: React.PointerEvent<HTMLDivElement>) => {
    const left = e.currentTarget.getBoundingClientRect().left
    go?.(Math.max(0, Math.min(total, start + Math.round((e.clientX - left) / width))))
  }

  const now = placed.filter((p) => p.lane.from <= step && (p.lane.to > step || (p.lane.to === step && step === end)))
  const byId = new Map(placed.map((p) => [p.lane.id, p]))
  const latest = (p: Placed) => p.lane.changes.findLast((c) => c[0] <= step)
  /** The value that a wire got in this very step. */
  const made = (p: Placed) => {
    const last = latest(p)
    return last?.[0] === step && last[2] && step > 0 ? last[1] : undefined
  }
  /** Where a wire ends right now: at the present, or behind its new value. */
  const edge = (p: Placed) => {
    const text = made(p)
    return text ? cursor + tagWidth(text) + 5 : cursor
  }

  const picture = (past: boolean) => (
    <svg className={past ? css.past : css.future} width={whole} height={tall + 8} aria-hidden="true">
      {boxes.map((b) => (
        <g key={`${b.name}${b.from}`}>
          <rect className={css.call} x={x(b.from)} y={b.y} width={Math.max(8, x(b.to) - x(b.from))} height={b.height} />
          {past && x(b.to) - x(b.from) > 20 && (
            <text className={css.name} x={x(b.from) + 7} y={b.y + 13}>
              {b.name}
            </text>
          )}
        </g>
      ))}
      {placed.map(({ lane, y, wire: w }) => {
        const first = lane.changes.find((c) => c[2])
        if (!first) return null
        const cuts = lane.changes.filter((c) => c[2])
        return (
          <g key={lane.id} style={{ '--wire': colour(w) } as React.CSSProperties}>
            {first[0] > lane.from && <path className={css.unset} d={`M${x(lane.from) + 3} ${y}H${x(first[0]) - 3}`} />}
            {cuts.map((c, i) => {
              const a = x(c[0])
              const b = x(cuts[i + 1]?.[0] ?? lane.to)
              // A new value is a new piece of wire. The gap shows where the old one was cut.
              const d = `M${a} ${y}H${Math.max(a + 1, b - (cuts[i + 1] ? 5 : 2))}`
              return (
                <g key={c[0]}>
                  <path className={css.edge} d={d} />
                  <path className={css.wire} d={d} />
                </g>
              )
            })}
            {past && lane.to < end && <path className={css.cap} d={`M${x(lane.to) - 2} ${y - 7}v14`} />}
          </g>
        )
      })}
      {placed.flatMap(({ lane, y }) =>
        lane.changes.flatMap((c) =>
          c[3].map((id) => {
            const from = byId.get(id)
            if (!from || c[0] <= start) return null
            const [a, b] = [x(c[0] - 1) + width * 0.12, x(c[0])]
            const mid = (b - a) * 0.62
            const d = `M${a} ${from.y}C${a + mid} ${from.y} ${b - mid} ${y} ${b} ${y}`
            return (
              <g key={`${lane.id}${c[0]}${id}`} style={{ '--wire': colour(from.wire) } as React.CSSProperties}>
                <path className={css.edge} d={d} />
                <path className={css.wire} d={d} />
              </g>
            )
          }),
        ),
      )}
      {past &&
        placed.flatMap(({ lane, y }) =>
          lane.changes.map((c, i) => {
            if (!c[2]) return null
            const seen = Math.min(x(lane.changes[i + 1]?.[0] ?? lane.to), whole) - x(c[0])
            const text = short(c[1], seen)
            return text ? <Tag key={`${lane.id}${c[0]}`} x={x(c[0])} y={y} text={text} /> : null
          }),
        )}
    </svg>
  )

  // Drawn before its width is known, the timeline would slide into place in front of everybody.
  if (!room) return <div className={css.box} ref={box} />

  return (
    <div className={css.box} ref={box} role="group" aria-label="Timeline" {...keys}>
      <div className={css.gutter} style={{ width: gutter, height: tall + HEAD + 8 }} aria-hidden="true">
        <span className={css.lines}>line</span>
        {now.map((p) => (
          <span key={p.lane.id} className={css.who} style={{ top: HEAD + p.y, '--wire': line(p.wire) } as React.CSSProperties}>
            {ending(p.lane.name, gutter - 18)}
          </span>
        ))}
      </div>
      <div
        className={`${css.sheet} ${go ? '' : css.still}`}
        style={{ width: whole, height: tall + HEAD + 8 }}
        onPointerDown={(e) => {
          e.currentTarget.setPointerCapture(e.pointerId)
          drag(e)
        }}
        onPointerMove={(e) => e.buttons === 1 && drag(e)}
      >
        <div className={css.head} aria-hidden="true">
          {Array.from({ length: count }, (_, i) => (
            <span key={i} className={start + i < step ? css.ran : ''} style={{ left: i * width, width }}>
              {(go || start + i < step) && start + i !== step && machine.lines[start + i]}
            </span>
          ))}
        </div>
        <div className={css.pictures} style={{ height: tall + 8 }}>
          {go && picture(false)}
          <div className={css.clip} style={{ clipPath: `inset(-2rem ${whole - cursor - 1}px -1rem -1rem)` }}>
            {picture(true)}
          </div>
          <svg className={css.arrows} width={whole} height={tall + 8} aria-hidden="true">
            {now.map((p) => {
              // After the end, nothing points anywhere any more.
              const to = step < total ? byId.get(latest(p)?.[4] ?? '') : undefined
              if (!to || !now.includes(to)) return null
              const [from, tip] = [edge(p), edge(to) + 5]
              const bend = 26 + Math.abs(to.y - p.y) * 0.16
              return (
                <path
                  key={p.lane.id}
                  className={css.arrow}
                  d={`M${from} ${p.y}C${from + bend} ${p.y} ${Math.max(from, tip) + bend} ${to.y} ${tip} ${to.y}m7 -5l-7 5l7 5`}
                />
              )
            })}
            {now.map((p) => {
              // What this step has just made is shown at once, not when the wire has grown past it.
              const text = made(p)
              return text && <Tag key={p.lane.id} x={cursor} y={p.y} text={text} fresh />
            })}
          </svg>
        </div>
        {wait && (
          <p
            className={css.wait}
            style={{ left: cursor + (narrow ? 34 : 62), top: HEAD + 12, width: Math.max(130, Math.min(320, room - gutter - cursor - 40)) }}
          >
            {wait}
          </p>
        )}
        <div className={`${css.cursor} ${step === total ? css.last : ''}`} style={{ transform: `translateX(${cursor}px)` }}>
          <span>{step < total ? machine.lines[step] : 'end'}</span>
        </div>
      </div>
    </div>
  )
}

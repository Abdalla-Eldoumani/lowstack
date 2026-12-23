'use client'

import type { Inputs, Machine, Overview } from '@/lib/engine'
import { type Picture, Reel } from '@/lib/screen'
import { useMemo, useRef } from 'react'
import css from './Board.module.css'
import { Screen } from './Screen'

type Events = NonNullable<Inputs['events']>

/** Switched faster than this, a light looks dimmed instead of blinking. */
const BLUR = 16_000

/** How bright a light is to an eye, from 0 to 1: the part of the last moment in which it was on. */
export function glow(pins: Overview['pins'], bit: number, at: number): number {
  const from = Math.max(0, at - BLUR)
  let lit = 0
  let value = 0
  let since = from
  for (const [when, leds] of pins) {
    if (when > at) break
    if (when > since) {
      if ((value >> bit) & 1) lit += when - since
      since = when
    }
    value = leds
  }
  if ((value >> bit) & 1) lit += at - since
  return at === from ? (value >> bit) & 1 : lit / (at - from)
}

const held = (events: Events, at: number) =>
  events.findLast((e) => e.buttons !== undefined && e.buttons !== null && e.ms * 1000 <= at)?.buttons ?? 0

interface Props {
  pins: Overview['pins']
  events: Events
  /** The moment that is shown, in microseconds. */
  at: number
  picture?: Picture
  press?: (button: number, down: boolean) => void
}

const LIGHTS = [7, 6, 5, 4, 3, 2, 1, 0]
const BUTTONS = [3, 2, 1, 0]
/** The arrow keys that stand for them. */
const WAYS = ['right', 'down', 'up', 'left']

/** What the screen of a run shows at any moment, if its program draws. */
export function usePicture(machine: Machine | null, at: number): Picture | undefined {
  const reel = useMemo(() => (machine?.overview.screen ? new Reel(machine.dots()) : null), [machine])
  return reel?.show(at)
}

/** The board: eight lights, bit 7 on the left as in a number, four buttons, and a screen for those who use it. */
export function Board({ pins, events, at, picture, press }: Props) {
  /** A key makes a click too, and that one must not count again. */
  const keyed = useRef(false)
  const down = held(events, at)
  const lit = LIGHTS.filter((b) => glow(pins, b, at) > 0.5)
  return (
    <div className={css.board}>
      {picture && <Screen picture={picture} />}
      <div className={css.lights} role="img" aria-label={lit.length ? `On: light ${lit.reverse().join(', ')}` : 'All lights are off'}>
        {LIGHTS.map((b) => (
          <span key={b} className={css.light} style={{ '--glow': glow(pins, b, at).toFixed(2) } as React.CSSProperties}>
            <i />
            {b}
          </span>
        ))}
      </div>
      <div className={css.buttons}>
        {BUTTONS.map((b) => {
          const isDown = ((down >> b) & 1) === 1
          return press ? (
            <button
              key={b}
              type="button"
              className={`${css.key} ${isDown ? css.down : ''}`}
              data-way={WAYS[b]}
              aria-pressed={isDown}
              onPointerDown={(e) => {
                e.currentTarget.setPointerCapture(e.pointerId)
                press(b, true)
              }}
              onPointerUp={() => press(b, false)}
              onPointerCancel={() => press(b, false)}
              onKeyDown={(e) => {
                if ((e.key !== ' ' && e.key !== 'Enter') || e.repeat) return
                keyed.current = true
                press(b, true)
              }}
              onKeyUp={(e) => {
                if (e.key !== ' ' && e.key !== 'Enter') return
                press(b, false)
                setTimeout(() => (keyed.current = false))
              }}
              // Software that presses for somebody, such as voice control, sends nothing but a click.
              onClick={(e) => {
                if (e.detail > 0 || keyed.current) return
                press(b, true)
                press(b, false)
              }}
            >
              <span className="unseen">Button </span>
              {b}
            </button>
          ) : (
            <span
              key={b}
              className={`${css.cap} ${isDown ? css.down : ''}`}
              role="img"
              aria-label={`Button ${b} is ${isDown ? 'down' : 'up'}`}
            >
              {b}
            </span>
          )
        })}
      </div>
    </div>
  )
}

interface Line {
  name: string
  /** Where the signal changes, in microseconds, starting low. */
  turns: number[]
  on: boolean
}

const rises = (steps: [number, number][], bit: number): Line['turns'] => {
  const turns: number[] = []
  let was = 0
  for (const [at, value] of steps) {
    const is = (value >> bit) & 1
    if (is !== was) turns.push(at)
    was = is
  }
  return turns
}

/** What a logic analyser would show: every button and light that does anything, over time. */
export function Signals({
  overview,
  events,
  at,
  total,
  checks = [],
}: Pick<Props, 'events' | 'at'> & {
  overview: Pick<Overview, 'pins' | 'levels'>
  total: number
  /** Moments a check looks at, in milliseconds. */
  checks?: number[]
}) {
  const pressed = events
    .filter((e) => e.buttons !== undefined && e.buttons !== null)
    .map((e): [number, number] => [e.ms * 1000, e.buttons ?? 0])
  const lines: Line[] = [
    ...[0, 1, 2, 3].map((b) => ({ name: `button ${b}`, turns: rises(pressed, b), on: false })),
    ...[0, 1, 2, 3, 4, 5, 6, 7].map((b) => ({ name: `light ${b}`, turns: rises(overview.pins, b), on: true })),
  ].filter((l) => l.turns.length > 0)
  const W = 1000
  const H = 34
  /** What was measured gets as much room as three lights. */
  const TALL = overview.levels.length > 1 ? 3 * H : 0
  const high = lines.length * H + TALL
  const x = (us: number) => (us / total) * W
  const wave = (turns: number[]) => {
    let high = false
    let d = `M0 ${H - 8}`
    for (const t of turns) {
      d += `H${x(t).toFixed(1)}`
      high = !high
      d += `V${high ? 7 : H - 8}`
    }
    return `${d}H${W}`
  }
  const [least, most] = overview.levels.reduce(([a, b], [, v]) => [Math.min(a, v), Math.max(b, v)], [Infinity, -Infinity])
  const y = (v: number) => high - 10 - ((v - least) / Math.max(1, most - least)) * (TALL - 20)
  const measured = TALL ? `M${overview.levels.map(([ms, v]) => `${x(ms * 1000).toFixed(1)} ${y(v).toFixed(1)}`).join('L')}H${W}` : ''
  const tick = [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000, 2000].find((t) => total / 1000 / t < 9) ?? 5000
  // The unit stands at the right end, so the last number leaves it that room.
  const marks = Array.from({ length: Math.floor(total / 1000 / tick) + 1 }, (_, i) => i * tick).filter((ms) => ms * 1000 < total * 0.95)

  return (
    <div className={css.signals}>
      <div className={css.names} aria-hidden="true">
        {lines.map((l) => (
          <span key={l.name}>{l.name}</span>
        ))}
        {TALL > 0 && (
          <span className={css.tall}>
            <i>{most}</i>
            sensor
            <i>{least}</i>
          </span>
        )}
      </div>
      <div className={css.scope}>
        <svg viewBox={`0 0 ${W} ${high + 4}`} preserveAspectRatio="none" style={{ height: high + 4 }} aria-hidden="true">
          {checks.map((ms) => (
            <path key={ms} className={css.check} d={`M${x(ms * 1000)} 0V${high}`} />
          ))}
          {lines.map((l, i) => (
            <path key={l.name} className={css.wave} transform={`translate(0 ${i * H})`} d={wave(l.turns)} />
          ))}
          {TALL > 0 && <path className={css.wave} d={measured} />}
        </svg>
        <div className={css.time} aria-hidden="true">
          {marks.map((ms) => (
            <span key={ms} style={{ left: `${(100 * ms * 1000) / total}%` }}>
              {ms}
            </span>
          ))}
          <b>ms</b>
        </div>
        <div className={css.later} style={{ left: `${Math.min(100, (100 * at) / total)}%` }} />
      </div>
      <p className="unseen">
        {lines
          .map(
            (l) =>
              `${l.name} ${l.turns
                .map((t, i) => `${i % 2 ? 'goes off' : 'comes on'} at ${Math.round(t / 1000)}`)
                .slice(0, 12)
                .join(', ')} milliseconds`,
          )
          .join('. ')}
        {TALL > 0 && `. The sensor stays between ${least} and ${most}, and ends at ${overview.levels.at(-1)?.[1]}`}
      </p>
    </div>
  )
}

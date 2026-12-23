'use client'

import { type Inputs, type Lang, Live, type Overview } from '@/lib/engine'
import { blank, type Picture } from '@/lib/screen'
import { useCallback, useEffect, useRef, useState } from 'react'
import { Board } from './Board'
import css from './LiveBoard.module.css'

/** Longer than a light needs to look dimmed. Older changes are not needed any more. */
const KEEP = 60_000
/** A press lasts at least as long as this, or a program that looks now and then would miss it. */
const SHORTEST = 80
/** A page in the background stands still, and does not have to catch up afterwards. */
const LONGEST = 100

const KEYS: Record<string, number> = { ArrowLeft: 3, ArrowUp: 2, ArrowDown: 1, ArrowRight: 0 }
/** Where the arrow keys already have something to do. */
const TAKEN = 'textarea, select, input:not([type=checkbox]), [contenteditable=true]'

interface Shown {
  at: number
  pins: Overview['pins']
  picture?: Picture
  printed: string
  level?: number
}
const OFF: Shown = { at: 0, pins: [], printed: '' }

interface Props {
  source: string
  lang: Lang
  inputs?: Inputs
  /** Somebody has just asked for the program to run, so it does not wait for its own switch. */
  begin?: boolean
}

/** The board with somebody's fingers on it. The program runs at the speed it has on the board. */
export function LiveBoard({ source, lang, inputs = {}, begin }: Props) {
  const uses = /\bBUTTONS\b/.test(source)
  const [on, setOn] = useState(false)
  const [shown, setShown] = useState<Shown>(OFF)
  const [down, setDown] = useState(0)
  /** Whether a button stays down until it is pressed again. */
  const [stays, setStays] = useState(false)
  const board = useRef<Live | null>(null)
  const buttons = useRef(0)
  const since = useRef<number[]>([])
  const frame = useRef(0)

  const off = useCallback(() => {
    cancelAnimationFrame(frame.current)
    board.current?.free()
    board.current = null
    buttons.current = 0
    setDown(0)
    setOn(false)
  }, [])
  useEffect(() => off, [off, source])

  const start = () => {
    off()
    const live = new Live(source, lang, { ...inputs, events: [] })
    board.current = live
    let picture = /\bSCREEN\b/.test(source) ? blank() : undefined
    let pins: Overview['pins'] = []
    let printed = ''
    let at = 0
    let before = performance.now()
    setOn(true)
    const tick = (now: number) => {
      at += Math.min(LONGEST, Math.max(0, now - before)) * 1000
      before = now
      const runs = live.advance(at, buttons.current)
      live.pins().forEach((when, i, all) => i % 2 === 0 && pins.push([when, all[i + 1] ?? 0]))
      const last = pins.findLastIndex(([when]) => when < at - KEEP)
      pins = last > 0 ? pins.slice(last) : [...pins]
      const dots = live.dots()
      if (picture && dots.length) {
        const next = picture.slice()
        dots.forEach((dot, i) => i % 2 === 0 && (next[dot] = dots[i + 1] ?? 0))
        picture = next
      }
      printed = (printed + live.printed()).slice(-600)
      setShown({ at, pins, picture, printed, level: live.level() })
      // A program that has ended leaves everything as it is.
      if (runs) frame.current = requestAnimationFrame(tick)
    }
    frame.current = requestAnimationFrame(tick)
  }
  const hold = (button: number, isDown: boolean) => {
    if (!board.current) return
    buttons.current = isDown ? buttons.current | (1 << button) : buttons.current & ~(1 << button)
    setDown(buttons.current)
  }
  const press = (button: number, isDown: boolean) => {
    if (stays) return isDown ? hold(button, !((buttons.current >> button) & 1)) : undefined
    if (isDown) since.current[button] = performance.now()
    const began = since.current[button] ?? 0
    const left = SHORTEST - (performance.now() - began)
    if (isDown || left <= 0) hold(button, isDown)
    // Unless it has been pressed again by then.
    else setTimeout(() => since.current[button] === began && hold(button, false), left)
  }
  useEffect(() => {
    if (begin) start()
    // Once. Every run gets a board of its own.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  const latest = useRef(press)
  useEffect(() => {
    latest.current = press
  })
  // The keys work wherever somebody is on the page, or they would scroll it away under the game.
  useEffect(() => {
    if (!on || !uses) return
    const key = (e: KeyboardEvent) => {
      const button = KEYS[e.key]
      const isDown = e.type === 'keydown'
      if (button === undefined) return
      if (isDown && (e.ctrlKey || e.metaKey || e.altKey || (e.target instanceof Element && e.target.closest(TAKEN)))) return
      if (isDown) e.preventDefault()
      if (!e.repeat) latest.current(button, isDown)
    }
    window.addEventListener('keydown', key)
    window.addEventListener('keyup', key)
    return () => {
      window.removeEventListener('keydown', key)
      window.removeEventListener('keyup', key)
    }
  }, [on, uses])

  return (
    <div className={css.live}>
      <Board
        pins={shown.pins}
        events={[{ ms: 0, buttons: down }]}
        at={shown.at}
        picture={shown.picture ?? (/\bSCREEN\b/.test(source) ? blank() : undefined)}
        press={press}
      />
      <div className={css.switch}>
        <button type="button" className="key small second" onClick={on ? off : start}>
          {on ? 'Switch it off' : 'Switch it on'}
        </button>
        {on && uses && (
          <>
            <span>
              Press the buttons<span className={css.keys}>, or use the arrow keys</span>.
            </span>
            <label className={css.stays}>
              <input
                type="checkbox"
                checked={stays}
                onChange={(e) => {
                  setStays(e.target.checked)
                  buttons.current = 0
                  setDown(0)
                }}
              />
              They stay down until I press them again
            </label>
          </>
        )}
        {on && shown.level !== undefined && <span>The sensor is at {shown.level}.</span>}
      </div>
      {shown.printed && <output className={css.printed}>{shown.printed}</output>}
    </div>
  )
}

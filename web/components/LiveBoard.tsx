'use client'

import { type Inputs, type Lang, lights, type Overview } from '@/lib/engine'
import { useCallback, useEffect, useRef, useState } from 'react'
import { Board } from './Board'
import css from './LiveBoard.module.css'

type Events = NonNullable<Inputs['events']>

/** How long the board stays on. Long enough to try everything, short enough to work out at every press. */
const SECONDS = 30

/**
 * The board with somebody's fingers on it. The program is run from the beginning at every press, with
 * the new press added, and since it always does the same with the same presses, nothing that has
 * already happened changes.
 */
export function LiveBoard({ source, lang }: { source: string; lang: Lang }) {
  const [on, setOn] = useState(false)
  const [at, setAt] = useState(0)
  const [pins, setPins] = useState<Overview['pins']>([])
  const events = useRef<Events>([])
  const began = useRef(0)
  const frame = useRef(0)
  const until = useRef(0)

  const work = useCallback(() => {
    const [p, micros, end] = lights(source, lang, { events: events.current }, SECONDS * 1000)
    // A program that has ended leaves the lights as they are. One that ran out of steps does not go on.
    until.current = end.kind === 'steps' ? micros : SECONDS * 1_000_000
    setPins(p)
  }, [source, lang])

  const off = useCallback(() => {
    cancelAnimationFrame(frame.current)
    events.current = []
    setOn(false)
    setPins([])
    setAt(0)
  }, [])
  useEffect(() => off, [off, source])

  const start = () => {
    events.current = []
    work()
    began.current = performance.now()
    setOn(true)
    const tick = (now: number) => {
      const t = Math.max(0, now - began.current) * 1000
      if (t >= until.current) return off()
      setAt(t)
      frame.current = requestAnimationFrame(tick)
    }
    frame.current = requestAnimationFrame(tick)
  }
  const press = (button: number, down: boolean) => {
    if (!on) return
    const was = events.current.at(-1)?.buttons ?? 0
    const now = down ? was | (1 << button) : was & ~(1 << button)
    if (now === was) return
    events.current = [...events.current, { ms: Math.round(performance.now() - began.current), buttons: now }]
    work()
  }

  return (
    <div className={css.live}>
      <Board overview={{ pins } as Overview} events={events.current} at={at} press={press} />
      <button type="button" className="key small second" onClick={on ? off : start}>
        {on ? 'Switch it off' : 'Switch it on'}
      </button>
    </div>
  )
}

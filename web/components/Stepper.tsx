'use client'

import type { Look } from '@/lib/engine'
import { useEffect, useRef, useState } from 'react'
import { Icon } from './Icon'
import { Said } from './Rich'
import css from './Stepper.module.css'

interface Props {
  machine: Look
  step: number
  go: (step: number) => void
  /** Bounds of a step in a lesson. The rest of the run is still there, only not reached. */
  first?: number
  last?: number
}

/** Slow enough to read what one step did, and quicker for long runs. */
const pace = (steps: number) => Math.max(110, Math.min(620, 9000 / Math.max(steps, 1)))

/** The controls: buttons for one step, a slider for all of them, and the step in words. */
export function Stepper({ machine, step, go, first = 0, last = machine.overview.steps }: Props) {
  const [playing, setPlaying] = useState(false)
  const at = useRef(step)
  useEffect(() => {
    at.current = step
  }, [step])

  useEffect(() => {
    if (!playing) return
    const every = setInterval(
      () => {
        if (at.current >= last) setPlaying(false)
        else go(at.current + 1)
      },
      pace(last - first),
    )
    return () => clearInterval(every)
  }, [playing, first, last, go])

  const move = (to: number) => {
    setPlaying(false)
    go(Math.max(first, Math.min(last, to)))
  }
  const line = machine.lines[step] ?? 0
  const where = step >= machine.overview.steps ? 'the end of the program' : `before line ${line}`
  const story = machine.state(step).story

  return (
    <div className={css.stepper}>
      <div className={css.keys} role="group" aria-label="Step through the program">
        <button type="button" onClick={() => move(first)} disabled={step <= first} aria-label="Back to the start">
          <Icon name="start" />
        </button>
        <button type="button" onClick={() => move(step - 1)} disabled={step <= first} aria-label="One step back">
          <Icon name="back" />
        </button>
        <button
          type="button"
          onClick={() => {
            if (!playing && step >= last) go(first)
            setPlaying(!playing)
          }}
          aria-label={playing ? 'Pause' : 'Play'}
        >
          <Icon name={playing ? 'pause' : 'play'} />
        </button>
        <button type="button" className={css.step} onClick={() => move(step + 1)} disabled={step >= last}>
          Step
          <Icon name="forward" />
        </button>
        <button type="button" onClick={() => move(last)} disabled={step >= last} aria-label="To the end">
          <Icon name="end" />
        </button>
      </div>
      <input
        className={css.slider}
        type="range"
        min={first}
        max={last}
        value={Math.max(first, Math.min(last, step))}
        onChange={(e) => move(e.target.valueAsNumber)}
        aria-label="Position in the run"
        aria-valuetext={`Step ${step - first} of ${last - first}, ${where}`}
        style={{ '--at': `${(100 * (step - first)) / Math.max(1, last - first)}%` } as React.CSSProperties}
      />
      <p className={css.story} aria-live="polite">
        {step === 0 ? 'Nothing has run yet.' : <Said text={story} />}
      </p>
    </div>
  )
}

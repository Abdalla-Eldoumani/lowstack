'use client'

import { useCallback, useEffect, useRef, useState } from 'react'

/** Whether somebody has asked their device for less motion. */
export const still = () => typeof matchMedia !== 'undefined' && matchMedia('(prefers-reduced-motion: reduce)').matches

/** Slow enough to follow what one step did, and quicker for long runs. */
export const pace = (steps: number) => Math.max(110, Math.min(700, 9000 / Math.max(steps, 1)))

/** A position in a run that can walk to another one by itself. */
export function usePlay(start: number) {
  const [step, setStep] = useState(start)
  const [running, setRunning] = useState(false)
  const timer = useRef<ReturnType<typeof setInterval>>(undefined)
  const at = useRef(start)

  const halt = useCallback(() => {
    clearInterval(timer.current)
    setRunning(false)
  }, [])
  const go = useCallback(
    (to: number) => {
      halt()
      at.current = to
      setStep(to)
    },
    [halt],
  )
  const playTo = useCallback(
    (to: number) => {
      halt()
      if (still() || to <= at.current) return go(to)
      setRunning(true)
      timer.current = setInterval(
        () => {
          at.current += 1
          setStep(at.current)
          if (at.current >= to) halt()
        },
        pace(to - at.current),
      )
    },
    [halt, go],
  )
  useEffect(() => () => clearInterval(timer.current), [])
  return { step, go, playTo, running }
}

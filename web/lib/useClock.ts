'use client'

import { useCallback, useEffect, useRef, useState } from 'react'

/** Below this a run is over before anybody has seen it, so it is slowed down. */
const SHORTEST = 2_400_000

/** Microseconds that pass as they do on the wall, or slower when the whole run is short. */
export function useClock(total: number) {
  const [at, setAt] = useState(0)
  const [running, setRunning] = useState(false)
  const frame = useRef(0)

  const stop = useCallback(() => {
    cancelAnimationFrame(frame.current)
    setRunning(false)
  }, [])
  const start = useCallback(() => {
    stop()
    setRunning(true)
    const speed = Math.min(1, total / SHORTEST)
    const began = performance.now()
    const tick = (now: number) => {
      const t = Math.min(total, Math.max(0, now - began) * 1000 * speed)
      setAt(t)
      if (t < total) frame.current = requestAnimationFrame(tick)
      else setRunning(false)
    }
    frame.current = requestAnimationFrame(tick)
  }, [stop, total])
  const finish = useCallback(() => {
    stop()
    setAt(total)
  }, [stop, total])

  useEffect(() => stop, [stop])
  return { at, start, finish, running, slow: total < SHORTEST ? Math.round(SHORTEST / total) : 1 }
}

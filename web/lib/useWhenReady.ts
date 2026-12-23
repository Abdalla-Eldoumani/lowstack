'use client'

import { useEffect, useRef, useState } from 'react'

/**
 * Does something now, or as soon as the machine has started. Nobody has to press a button twice on a
 * slow line, and nobody hears about the machine before they need it. The second thing says whether a
 * press is waiting.
 */
export function useWhenReady(ready: boolean, act: () => void): [() => void, boolean] {
  const [waiting, setWaiting] = useState(false)
  const latest = useRef(act)
  useEffect(() => {
    latest.current = act
  })
  useEffect(() => {
    if (!ready || !waiting) return
    setWaiting(false)
    latest.current()
  }, [ready, waiting])
  return [() => (ready ? act() : setWaiting(true)), waiting]
}

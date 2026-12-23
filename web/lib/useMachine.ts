'use client'

import { useEffect, useMemo, useState } from 'react'
import { preload } from 'react-dom'
import { ENGINE, type Inputs, isProblem, type Lang, loadEngine, Machine, type Problem } from './engine'
import { type WireOf, wires } from './wires'

/** Whether the engine has arrived. `failed` is true when it could not be fetched. */
export function useEngine(): { ready: boolean; failed: boolean; retry: () => void } {
  // The browser finds this in the page itself, so it need not wait until the page has woken up.
  preload(ENGINE.toString(), { as: 'fetch', crossOrigin: 'anonymous', fetchPriority: 'low' })
  const [ready, setReady] = useState(false)
  const [failed, setFailed] = useState(false)
  const [tries, setTries] = useState(0)
  useEffect(() => {
    let here = true
    setFailed(false)
    loadEngine().then(
      () => here && setReady(true),
      () => here && setFailed(true),
    )
    return () => {
      here = false
    }
  }, [tries])
  return { ready, failed, retry: () => setTries((n) => n + 1) }
}

export interface Run {
  machine: Machine | null
  problem: Problem | null
  wire: WireOf
}

const NOTHING: Run = { machine: null, problem: null, wire: () => undefined }

/** Runs a program whenever it changes. */
export function useRun(ready: boolean, source: string, lang: Lang, inputs?: Inputs, millis = 0): Run {
  const given = JSON.stringify(inputs ?? {})
  const run = useMemo((): Run => {
    if (!ready || source.trim() === '') return NOTHING
    const m = Machine.run(source, lang, JSON.parse(given), millis)
    if (isProblem(m)) return { ...NOTHING, problem: m }
    return { machine: m, problem: null, wire: wires(m.overview.scopes, source, lang) }
  }, [ready, source, lang, given, millis])
  return run
}

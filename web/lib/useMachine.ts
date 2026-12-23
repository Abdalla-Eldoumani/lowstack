'use client'

import { useEffect, useMemo, useState } from 'react'
import { type Inputs, isProblem, type Lang, loadEngine, Machine, type Problem } from './engine'
import { type WireOf, wires } from './wires'

/** Whether the engine has arrived. `failed` is true when it could not be fetched. */
export function useEngine(): { ready: boolean; failed: boolean; retry: () => void } {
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

/** Runs a program whenever it changes, and gives the memory of the old run back. */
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

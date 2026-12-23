'use client'

// The server, for classes. Lessons and practice never call it. A copy of the site that was built
// without one has an empty address here, and says so instead of failing.

import { useCallback, useEffect, useState } from 'react'
import type { Exercise, Idea, Lang, Lane, Question, Report, Scope, State } from './engine'

export const hasServer = process.env.API !== '' && process.env.API !== undefined

export class Refused extends Error {
  constructor(
    readonly status: number,
    message: string,
  ) {
    super(message)
  }
}

/** A busy server turns people away before it has done anything for them, so asking again is safe. */
const TRIES = 4
const moment = (n: number) => new Promise((go) => setTimeout(go, 1000 * n + Math.random() * 1000))

export async function api<T>(method: 'GET' | 'POST' | 'PUT' | 'DELETE', path: string, body?: unknown, tried = 1): Promise<T> {
  let answer: Response
  try {
    answer = await fetch(`${process.env.API}${path}`, {
      method,
      credentials: 'same-origin',
      headers: body === undefined ? undefined : { 'content-type': 'application/json' },
      body: body === undefined ? undefined : JSON.stringify(body),
    })
  } catch {
    throw new Refused(0, 'The server cannot be reached. Check your connection and try again.')
  }
  if (answer.status === 503 && tried < TRIES) {
    await moment(tried)
    return api(method, path, body, tried + 1)
  }
  const text = await answer.text()
  let data: unknown
  try {
    data = JSON.parse(text)
  } catch {
    data = {}
  }
  if (!answer.ok) throw new Refused(answer.status, (data as { error?: string }).error ?? 'The server did not understand that.')
  return data as T
}

export const said = (e: unknown) => (e instanceof Refused ? e.message : 'Something went wrong. Try again.')

/** Fetches something now, and again whenever `again` is called. */
export function useFetched<T>(path: string | null): { data: T | null; error: Refused | null; again: () => void } {
  const [data, setData] = useState<T | null>(null)
  const [error, setError] = useState<Refused | null>(null)
  const [tries, setTries] = useState(0)
  useEffect(() => {
    if (!path) return
    let here = true
    api<T>('GET', path).then(
      (d) => {
        if (!here) return
        setData(d)
        setError(null)
      },
      (e: unknown) => here && setError(e instanceof Refused ? e : new Refused(0, said(e))),
    )
    return () => {
      here = false
    }
  }, [path, tries])
  return { data, error, again: useCallback(() => setTries((n) => n + 1), []) }
}

export interface Me {
  user: { id: number; email: string; name: string }
  classes: { id: string; name: string; term: string; teaches: boolean; students: number }[]
}

export interface ClassView {
  id: string
  name: string
  term: string
  teaches: boolean
  code?: string
  /** `extra` is how much more time somebody has in checks, in percent. */
  people?: { id: number; name: string; email: string; teaches: boolean; extra: number }[]
  assignments: {
    id: string
    title: string
    due: number | null
    open: boolean
    mine: string | null
    sat: boolean | null
    handedIn?: number
    checked?: number
  }[]
}

export interface Student {
  id: number
  name: string
  email: string
  handedIn: number | null
  passed: number
  total: number
  check: { right: number; asked: number; done: boolean } | null
}

export interface AssignmentView {
  id: string
  class: { id: string; name: string }
  teaches: boolean
  title: string
  text: string
  start: string
  exercise: Exercise
  hiddenChecks: number
  due: number | null
  /** The results are those of the checks above, in the same order. The hidden ones are only counted. */
  mine: { source: string; report: Report & { hiddenPassed: number }; made: number } | null
  /** A student is told their own minutes. `longer` is how many students have more than that. */
  check: { minutes: number; questions: number; open: boolean; code?: string; longer?: number } | null
  sitting: { id: string; done: boolean } | null
  /** Which checks students do not see. Only an instructor is told. */
  hidden?: number[]
  students?: Student[]
  ideas?: { idea: Idea; students: number }[]
}

/** What a run was given. */
export interface GivenView {
  call: string | null
  stdin: string
}

export interface Reviewed {
  question: Question
  given: string | null
  right: boolean
  idea: Idea | null
}

export interface SittingView {
  id: string
  assignment: string
  title: string
  total: number
  source: string
  lang: Lang
  given: GivenView
  done?: boolean
  right?: number
  review?: Reviewed[]
  n?: number
  until?: number
  now?: number
  question?: Pick<Question, 'kind' | 'form' | 'blind' | 'prompt' | 'line' | 'step'>
  options?: string[]
  picture?: { step: number; lines: number[]; state: State; lanes: Lane[]; scopes: Scope[] } | null
}

const DAY = new Intl.DateTimeFormat('en-CA', {
  weekday: 'short',
  day: 'numeric',
  month: 'short',
  hour: '2-digit',
  minute: '2-digit',
  hourCycle: 'h23',
})
/** A moment as a field for a date wants it, in the time of this computer. */
export const toField = (seconds: number | null) => {
  if (seconds === null) return ''
  const d = new Date(seconds * 1000)
  return new Date(d.getTime() - d.getTimezoneOffset() * 60_000).toISOString().slice(0, 16)
}
export const fromField = (text: string) => (text ? Math.floor(new Date(text).getTime() / 1000) : null)

export const when = (seconds: number) => DAY.format(new Date(seconds * 1000))

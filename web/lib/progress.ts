'use client'

// What a visitor has done, kept in this browser and nowhere else.

import { useSyncExternalStore } from 'react'

export interface Memo {
  /** Days until it is asked again, doubled every time it goes well. */
  gap: number
  due: number
  missed: number
  right: number
}

export interface Saved {
  lessons: Record<string, { at: number; far: number; done?: boolean }>
  /** Wrong ideas that have shown up in an answer, and how it went since. */
  ideas: Record<string, Memo>
  drills: Record<string, Memo>
  /** Small problems, and when they were solved. */
  solved: Record<string, number>
  code: Record<string, string>
}

const KEY = 'lowstack'
const EMPTY: Saved = { lessons: {}, ideas: {}, drills: {}, solved: {}, code: {} }
export const DAY = 86_400_000

let saved: Saved | null = null
const readers = new Set<() => void>()

function read(): Saved {
  if (saved) return saved
  try {
    saved = { ...EMPTY, ...(JSON.parse(localStorage.getItem(KEY) ?? '{}') as Partial<Saved>) }
  } catch {
    saved = EMPTY
  }
  return saved
}

export function save(change: (old: Saved) => Partial<Saved>) {
  const old = read()
  saved = { ...old, ...change(old) }
  try {
    localStorage.setItem(KEY, JSON.stringify(saved))
  } catch {
    // Private windows and full disks: it lasts as long as the page does.
  }
  readers.forEach((r) => r())
}

export function forget() {
  saved = EMPTY
  try {
    localStorage.removeItem(KEY)
  } catch {
    // There was nothing to forget.
  }
  readers.forEach((r) => r())
}

/** Everything this browser remembers, to be carried to another one. */
export const take = () => JSON.stringify({ lowstack: 1, ...read() })

type Rec = Record<string, unknown>
const isRec = (v: unknown): v is Rec => typeof v === 'object' && v !== null && !Array.isArray(v)
/** The entries of a list that look as they should. */
const good = <T>(list: unknown, looks: (v: unknown) => v is T) =>
  Object.entries(isRec(list) ? list : {}).filter((e): e is [string, T] => looks(e[1]))
const isPlace = (v: unknown): v is Saved['lessons'][string] => isRec(v) && typeof v.at === 'number' && typeof v.far === 'number'
const isMemo = (v: unknown): v is Memo => isRec(v) && [v.gap, v.due, v.missed, v.right].every((n) => typeof n === 'number')
const isNumber = (v: unknown) => typeof v === 'number'
const isText = (v: unknown) => typeof v === 'string'

/** Goes on from what `take` wrote on another computer. What was done on either of them stays done. */
export function put(text: string): boolean {
  let file: unknown
  try {
    file = JSON.parse(text)
  } catch {
    return false
  }
  if (!isRec(file) || file.lowstack !== 1) return false
  const { lessons, ideas, drills, solved, code } = file
  const longer = (mine: Record<string, Memo>, theirs: unknown) => {
    const all = { ...mine }
    for (const [id, m] of good(theirs, isMemo)) {
      const old = all[id]
      if (!old || m.missed + m.right > old.missed + old.right) all[id] = m
    }
    return all
  }
  save((mine) => {
    const places = { ...mine.lessons }
    for (const [id, p] of good(lessons, isPlace)) {
      const old = places[id]
      const done = Boolean(old?.done || p.done)
      places[id] = { ...(old && old.far > p.far ? old : p), done }
    }
    return {
      lessons: places,
      ideas: longer(mine.ideas, ideas),
      drills: longer(mine.drills, drills),
      solved: { ...Object.fromEntries(good(solved, isNumber)), ...mine.solved },
      code: { ...mine.code, ...Object.fromEntries(good(code, isText)) },
    }
  })
  return true
}

const subscribe = (r: () => void) => {
  readers.add(r)
  return () => readers.delete(r)
}

export const useSaved = (): Saved => useSyncExternalStore(subscribe, read, () => EMPTY)

/** Right answers move the next time further away, and a wrong one brings it back to today. */
export function remember(old: Memo | undefined, right: boolean, now = Date.now()): Memo {
  const { gap = 0, missed = 0, right: good = 0 } = old ?? {}
  return right
    ? { gap: Math.min(60, Math.max(1, gap * 2)), due: now + Math.max(1, gap * 2) * DAY, missed, right: good + 1 }
    : { gap: 0, due: now, missed: missed + 1, right: good }
}

/** Keeps score of an answer: the idea behind it if it was wrong, the ideas it did not fall for if not. */
export function score(right: boolean, idea: string | undefined, tempted: string[]) {
  save((s) => {
    const ideas = { ...s.ideas }
    if (!right && idea) ideas[idea] = remember(ideas[idea], false)
    // An idea somebody never had needs no practice, so only known ones are moved on.
    if (right) for (const t of tempted) if (ideas[t]) ideas[t] = remember(ideas[t], true)
    return { ideas }
  })
}

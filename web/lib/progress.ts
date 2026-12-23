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

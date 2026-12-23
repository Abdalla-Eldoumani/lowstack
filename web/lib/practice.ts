// Which questions come up in a practice session, and with which numbers.

import type { Drill } from './course'
import type { Saved } from './progress'

export const TOPICS: Record<string, { name: string; about: string }> = {
  control: { name: 'Choices and loops', about: 'Which line runs next, and how often.' },
  memory: { name: 'Memory and pointers', about: 'Copies, addresses, arrays and what lies next to them.' },
  text: { name: 'Text', about: 'Characters in a row, and the zero that ends them.' },
  lifetime: { name: 'Calls, malloc and free', about: 'What is still there after a function returns, and what is not.' },
  numbers: { name: 'Numbers and bits', about: 'What does not fit, what rounds, and what comes first.' },
  board: { name: 'The board', about: 'Lights, buttons and a screen, each at an address of its own.' },
  work: { name: 'How much work it is', about: 'Counting what a program does, and then making it do less.' },
  assembly: { name: 'RISC-V assembly', about: 'Loads, stores, branches and calls.' },
}

/** How hard a small problem is. */
export const LEVELS = { 1: 'a few lines', 2: 'some thought', 3: 'a good idea' } as const

/** Every blank gets one of its values, so the same question rarely looks the same twice. */
export function fill(drill: Drill, roll = Math.random): string {
  let code = drill.code
  for (const name of Object.keys(drill.fill).sort()) {
    const values = drill.fill[name] ?? []
    code = code.replaceAll(`{{${name}}}`, values[Math.floor(roll() * values.length)] ?? '')
  }
  return code
}

/**
 * What went wrong before comes first, then what has never been asked, then what has not been asked
 * for the longest time. Assembly only turns up for people who chose it or have begun with it.
 */
export function choose(drills: Drill[], saved: Saved, count: number, topic: string | null, now = Date.now(), roll = Math.random): Drill[] {
  const asm = topic === 'assembly' || Object.keys(saved.lessons).some((id) => ['registers', 'load-store', 'branches'].includes(id))
  const rank = (d: Drill) => {
    const idea = saved.ideas[d.idea]
    const seen = saved.drills[d.id]
    if (idea && idea.missed > 0 && idea.due <= now) return 0
    if (seen && seen.missed > 0 && seen.due <= now) return 1
    if (!seen) return 2
    return seen.due <= now ? 3 : 4
  }
  return drills
    .filter((d) => (topic ? d.topic === topic : asm || d.topic !== 'assembly'))
    .map((d) => ({ d, at: rank(d) + roll() * 0.9 }))
    .sort((a, b) => a.at - b.at)
    .slice(0, count)
    .map((x) => x.d)
    .sort(() => roll() - 0.5)
}

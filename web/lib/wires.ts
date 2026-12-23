// Which variable is which wire. The same variable has the same colour everywhere on a page, and
// keeps it for the whole run, also when a function calls itself.

import type { Lang, Scope } from './engine'
import { tokenize } from './tokens'

/** Colours in the order of the resistor code, starting with brown as a ribbon cable does. */
export const WIRES = 10

export type WireOf = (func: string, name: string) => number | undefined

const key = (func: string, name: string) => `${func}/${name}`

/** `a[2].x` is kept on the wire of `a`, and so is `a+4`, a part without a name. */
export const base = (name: string) => name.split(/[[.+]/, 1)[0] ?? name

export function wires(scopes: Scope[], source: string, lang: Lang): WireOf {
  const at = new Map<string, number>()
  const add = (func: string, name: string) => {
    const k = key(func, name)
    if (!at.has(k)) at.set(k, (at.size % WIRES) + 1)
  }
  if (lang === 'asm') {
    // Registers and names in memory carry values. Names of places in the code do not.
    const data = new Set(scopes.find((s) => s.func === '')?.names)
    for (const line of source.split('\n')) {
      for (const t of tokenize(line, 'asm')) {
        const name = t.text.replace(/:$/, '')
        if (data.has(name)) add('', name)
        else if (t.kind === 'name' && REGISTER.test(name)) add('', usual(name))
      }
    }
  } else {
    // main comes first, because that is where a reader starts.
    const rank = (s: Scope) => (s.func === 'main' ? 0 : s.func === '' ? 1 : 2)
    for (const s of [...scopes].sort((a, b) => rank(a) - rank(b))) s.names.forEach((n) => add(s.func, n))
  }
  const find = (func: string, name: string) => at.get(key(func, name)) ?? at.get(key('', name))
  return (func, name) => find(func, base(name)) ?? (lang === 'asm' ? find('', usual(name)) : undefined)
}

export const REGISTER = /^(ra|sp|fp|gp|tp|zero|f?t\d{1,2}|f?s\d{1,2}|f?a[0-7]|[xf]\d{1,2})$/

const NAMES = 'zero ra sp gp tp t0 t1 t2 s0 s1 a0 a1 a2 a3 a4 a5 a6 a7 s2 s3 s4 s5 s6 s7 s8 s9 s10 s11 t3 t4 t5 t6'.split(' ')
const REAL_NAMES = [
  ...'ft0 ft1 ft2 ft3 ft4 ft5 ft6 ft7 fs0 fs1 fa0 fa1 fa2 fa3 fa4 fa5 fa6 fa7'.split(' '),
  ...'fs2 fs3 fs4 fs5 fs6 fs7 fs8 fs9 fs10 fs11 ft8 ft9 ft10 ft11'.split(' '),
]

/** The machine calls a register t0, also where the program calls it x5. */
function usual(name: string): string {
  const [, kind, number] = /^([xf])(\d+)$/.exec(name) ?? []
  const names = kind === 'x' ? NAMES : REAL_NAMES
  return name === 'fp' ? 's0' : (number && names[Number(number)]) || name
}

export const colour = (wire: number | undefined) => (wire === undefined ? 'var(--soft)' : `var(--wire-${wire % WIRES})`)

/** The same for the line under a name, where white would be lost on a white page, and black on a dark one. */
export const line = (wire: number | undefined) => (wire === undefined ? colour(wire) : `var(--line-${wire % WIRES}, ${colour(wire)})`)

/** The function whose names are meant on a line. */
export function scopeAt(scopes: Scope[], line: number): Scope | undefined {
  return scopes.find((s) => s.func !== '' && line >= s.from && line <= s.to)
}

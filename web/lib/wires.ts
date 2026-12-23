// Which variable is which wire. The same variable has the same colour everywhere on a page, and
// keeps it for the whole run, also when a function calls itself.

import type { Lang, Scope } from './engine'
import { tokenize } from './tokens'

/** Colours in the order of the resistor code, starting with brown as a ribbon cable does. */
export const WIRES = 10

export type WireOf = (func: string, name: string) => number | undefined

const key = (func: string, name: string) => `${func}/${name}`

/** `a[2].x` is kept on the wire of `a`. */
export const base = (name: string) => name.split(/[[.]/, 1)[0] ?? name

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
        if (data.has(name) || (t.kind === 'name' && REGISTER.test(name))) add('', name)
      }
    }
  } else {
    // main comes first, because that is where a reader starts.
    const rank = (s: Scope) => (s.func === 'main' ? 0 : s.func === '' ? 1 : 2)
    for (const s of [...scopes].sort((a, b) => rank(a) - rank(b))) s.names.forEach((n) => add(s.func, n))
  }
  return (func, name) => at.get(key(func, base(name))) ?? at.get(key('', base(name)))
}

export const REGISTER = /^(ra|sp|gp|tp|t[0-6]|s\d{1,2}|a[0-7]|zero|x\d{1,2})$/

export const colour = (wire: number | undefined) => (wire === undefined ? 'var(--soft)' : `var(--wire-${wire % WIRES})`)

/** The function whose names are meant on a line. */
export function scopeAt(scopes: Scope[], line: number): Scope | undefined {
  return scopes.find((s) => s.func !== '' && line >= s.from && line <= s.to)
}

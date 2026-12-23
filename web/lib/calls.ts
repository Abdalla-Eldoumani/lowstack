// Calls as an instructor types them, such as `largest({3, 9, 2}, 3)`, in the form the engine wants.

import type { Call } from './engine'

type Argument = Call['args'][number]

const ESCAPES: Record<string, string> = { n: '\n', t: '\t', '0': '\0' }

const text = (s: string) => s.replace(/\\(.)/g, (_, c: string) => ESCAPES[c] ?? c)

function number(s: string): number | null {
  const letter = /^'(\\?.)'$/.exec(s)?.[1]
  if (letter) return text(letter).charCodeAt(0)
  return /^-?(0x[\da-f]+|\d+(\.\d*)?(e[+-]?\d+)?|\.\d+)$/i.test(s) ? (s.startsWith('-') ? -Number(s.slice(1)) : Number(s)) : null
}

/** A number, a text in double quotes, or numbers in braces. */
export function readValue(source: string): Argument | null {
  const s = source.trim()
  if (/^"(\\.|[^"\\])*"$/.test(s)) return text(s.slice(1, -1))
  const list = /^\{([^{}]*)\}$/.exec(s)?.[1]?.trim()
  if (list === undefined) return number(s)
  if (list === '') return []
  const numbers = list.split(',').map((n) => number(n.trim()))
  return numbers.some((n) => n === null) ? null : (numbers as number[])
}

/** Which argument is an array or a text, so that a function can change what is in it. */
export const changeable = (call: Call): number => call.args.findIndex((a) => typeof a !== 'number')

export function readCall(source: string): Call | null {
  const [, name, inside] = /^\s*([A-Za-z_]\w*)\s*\(([^]*)\)\s*;?\s*$/.exec(source) ?? []
  if (!name || inside === undefined) return null
  if (!inside.trim()) return { name, args: [] }
  // Commas inside braces, quotes and letters belong to the argument.
  const pieces = inside.match(/("(\\.|[^"\\])*"|'\\?.'|\{[^{}]*\}|[^,"'{}])+/g) ?? []
  const args = pieces.map(readValue)
  if (pieces.join(',') !== inside || args.some((a) => a === null)) return null
  return { name, args: args as Argument[] }
}

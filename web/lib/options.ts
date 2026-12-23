import type { Question } from './engine'

/** The number that an option stands for, written as `12`, `0x1f`, `1.5`, `'a'` or `line 7`. */
function number(text: string): number {
  const s = text.replace(/^line /, '').trim()
  const char = /^'(\\?)(.)'$/.exec(s)
  if (char) return char[1] ? ({ '0': 0, n: 10, t: 9 }[char[2] ?? ''] ?? NaN) : (char[2] ?? '').charCodeAt(0)
  return s === '' ? NaN : Number(s)
}

/** The answer among the wrong ones, in an order that `seed` decides. It takes no engine, so a question can be read at once. */
export function options({ answer, wrong }: Pick<Question, 'answer' | 'wrong'>, seed: number): string[] {
  const all = [answer, ...wrong.map((w) => w.text)]
  // Numbers in order are easier to look through, and give nothing away.
  if (all.every((a) => !Number.isNaN(number(a)))) return all.sort((a, b) => number(a) - number(b))
  let x = seed ^ 0x5bd1e995
  for (let i = all.length - 1; i > 0; i--) {
    x = Math.imul(x ^ (x >>> 15), 0x2c1b3c6d) + 0x6d2b79f5
    const j = ((x ^ (x >>> 13)) >>> 0) % (i + 1)
    ;[all[i], all[j]] = [all[j] as string, all[i] as string]
  }
  return all
}

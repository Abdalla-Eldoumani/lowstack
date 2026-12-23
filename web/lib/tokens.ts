// Splits code into pieces for display. It does not have to understand the program, the engine does
// that. It only has to find names, so that they can wear the colour of their wire.

import type { Lang } from './engine'

export type Kind = 'space' | 'comment' | 'text' | 'number' | 'word' | 'name' | 'field' | 'mark' | 'setup' | 'label'

export interface Token {
  kind: Kind
  text: string
  /** Counted from 1, as the engine does. */
  col: number
}

const C_WORDS = new Set(
  `auto break case char const continue default do double else enum extern float for goto if int long
  register return short signed sizeof static struct switch typedef union unsigned void volatile while
  bool true false NULL int8_t uint8_t int16_t uint16_t int32_t uint32_t size_t`.split(/\s+/),
)

const C_RULES: [Kind, RegExp][] = [
  ['space', /^\s+/],
  ['comment', /^\/\/.*|^\/\*.*?(\*\/|$)/],
  ['setup', /^#.*/],
  ['text', /^"(\\.|[^"\\])*"?|^'(\\.|[^'\\])*'?/],
  ['number', /^(0[xX][\da-fA-F]+|0[bB][01]+|(\d+\.?\d*|\.\d+)([eE][+-]?\d+)?)[uUlLfF]*/],
  ['name', /^[A-Za-z_]\w*/],
  ['mark', /^./],
]

const ASM_RULES: [Kind, RegExp][] = [
  ['space', /^\s+/],
  ['comment', /^#.*/],
  ['label', /^[A-Za-z_.][\w.]*:/],
  ['setup', /^\.[a-z]+/],
  ['text', /^"(\\.|[^"\\])*"?|^'(\\.|[^'\\])*'?/],
  ['number', /^-?(0[xX][\da-fA-F]+|\d+(\.\d*)?([eE][+-]?\d+)?)/],
  ['name', /^[A-Za-z_.][\w.]*/],
  ['mark', /^./],
]

export function tokenize(line: string, lang: Lang): Token[] {
  const rules = lang === 'asm' ? ASM_RULES : C_RULES
  const out: Token[] = []
  let at = 0
  let first = true
  while (at < line.length) {
    const rest = line.slice(at)
    for (const [kind, rule] of rules) {
      const hit = rule.exec(rest)?.[0]
      if (!hit) continue
      let is = kind
      if (kind === 'name' && lang === 'c') {
        if (C_WORDS.has(hit)) is = 'word'
        // In n->value the second name belongs to the struct, whatever else is called that.
        else if (/(->|\.)\s*$/.test(line.slice(0, at))) is = 'field'
      }
      // The first name on a line of assembly is the instruction.
      if (kind === 'name' && lang === 'asm' && first) is = 'word'
      if (kind === 'name' || kind === 'setup') first = false
      out.push({ kind: is, text: hit, col: at + 1 })
      at += hit.length
      break
    }
  }
  return out
}

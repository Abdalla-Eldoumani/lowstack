import type { Lang } from '@/lib/engine'
import { Fragment } from 'react'
import { Code } from './Code'

/** Quotation marks and apostrophes as a printer would set them. The start of a line opens, and so does a space. */
const printed = (text: string, starts: boolean) =>
  text
    .replace(starts ? /(^|[\s(])"/g : /([\s(])"/g, '$1“')
    .replace(starts ? /(^|[\s(])'/g : /([\s(])'/g, '$1‘')
    .replaceAll('"', '”')
    .replaceAll("'", '’')

/** `code` and **bold** inside a line. */
export function Inline({ text }: { text: string }) {
  return text.split(/(`[^`]+`|\*\*[^*]+\*\*)/).map((part, i) => {
    if (part.startsWith('`')) return <code key={i}>{part.slice(1, -1)}</code>
    if (part.startsWith('**')) return <strong key={i}>{part.slice(2, -2)}</strong>
    return <Fragment key={i}>{printed(part, i === 0)}</Fragment>
  })
}

/** A sentence that the machine wrote. It can quote what a program prints, so only the code in it is marked. */
export function Said({ text }: { text: string }) {
  return text.split('`').map((part, i) => (i % 2 ? <code key={i}>{part}</code> : <Fragment key={i}>{part}</Fragment>))
}

/** The text of a lesson: paragraphs, and pieces of code between fences. */
export function Rich({ text, lang = 'c' }: { text: string; lang?: Lang }) {
  const blocks = text.trim().split(/\n*^```\n?/m)
  return blocks.map((block, i) =>
    i % 2 === 1 ? (
      <Code key={i} source={block} lang={lang} label={blocks.length > 3 ? `Piece of code ${(i + 1) / 2}` : 'A piece of code'} plain />
    ) : (
      block
        .split(/\n{2,}/)
        .filter((p) => p.trim())
        .map((p, k) => (
          <p key={`${i}.${k}`}>
            <Inline text={p.trim()} />
          </p>
        ))
    ),
  )
}

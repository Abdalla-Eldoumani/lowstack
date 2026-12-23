import type { Lang } from '@/lib/engine'
import { Fragment } from 'react'
import { Code } from './Code'

/** `code` and **bold** inside a line. */
export function Inline({ text }: { text: string }) {
  return text.split(/(`[^`]+`|\*\*[^*]+\*\*)/).map((part, i) => {
    if (part.startsWith('`')) return <code key={i}>{part.slice(1, -1)}</code>
    if (part.startsWith('**')) return <strong key={i}>{part.slice(2, -2)}</strong>
    return <Fragment key={i}>{part}</Fragment>
  })
}

/** The text of a lesson: paragraphs, and pieces of code between fences. */
export function Rich({ text, lang = 'c' }: { text: string; lang?: Lang }) {
  return text
    .trim()
    .split(/\n*^```\n?/m)
    .map((block, i) =>
      i % 2 === 1 ? (
        <Code key={i} source={block} lang={lang} label="A piece of code" plain />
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

'use client'

import type { Lang, Problem, Scope } from '@/lib/engine'
import { tokenize } from '@/lib/tokens'
import { line as under, scopeAt, type WireOf } from '@/lib/wires'
import { useEffect, useRef } from 'react'
import css from './Code.module.css'

interface Props {
  source: string
  lang: Lang
  scopes?: Scope[]
  wire?: WireOf
  /** The line that is about to run. */
  now?: number
  /** Where a mistake is, underlined. */
  problem?: Pick<Problem, 'line' | 'col' | 'len'>
  /** Lines can be chosen as an answer. */
  pick?: { chosen: number | null; choose: (line: number) => void; right?: number; name: string }
  label: string
  /** Without line numbers, for a few lines inside a text. */
  plain?: boolean
}

export function Code({ source, lang, scopes = [], wire, now, problem, pick, label, plain }: Props) {
  const lines = source.replace(/\n$/, '').split('\n')
  const box = useRef<HTMLPreElement>(null)
  // A long program scrolls inside its own frame. The line that runs is kept in view, the page is not moved.
  useEffect(() => {
    const row = now ? box.current?.querySelector<HTMLElement>(`[data-line="${now}"]`) : null
    const frame = box.current?.closest<HTMLElement>('[data-scrolls]')
    if (!row || !frame) return
    const follow = () => {
      const [r, f] = [row.getBoundingClientRect(), frame.getBoundingClientRect()]
      if (r.top < f.top + 40) frame.scrollBy({ top: r.top - f.top - 60 })
      else if (r.bottom > f.bottom - 40) frame.scrollBy({ top: r.bottom - f.bottom + 60 })
    }
    const watch = new ResizeObserver(follow)
    watch.observe(frame)
    return () => watch.disconnect()
  }, [now])
  return (
    <pre ref={box} className={`${css.code} ${plain ? css.plain : ''}`} role="region" aria-label={label} tabIndex={0}>
      <code>
        {lines.map((line, i) => {
          const n = i + 1
          const inner = scopeAt(scopes, n)
          const wrong = problem?.line === n ? problem : undefined
          const chosen = pick?.chosen === n
          const row = (
            <span className={css.text}>
              {tokenize(line, lang).map((t) => {
                const w = t.kind === 'name' || t.kind === 'label' ? wire?.(inner?.func ?? '', t.text.replace(':', '')) : undefined
                const bad = wrong && t.col < wrong.col + wrong.len && t.col + t.text.length > wrong.col
                return (
                  <span
                    key={t.col}
                    className={`${css[t.kind] ?? ''} ${w ? css.wired : ''} ${bad ? css.wrong : ''}`}
                    style={w ? ({ '--wire': under(w) } as React.CSSProperties) : undefined}
                  >
                    {t.text}
                  </span>
                )
              })}
              {'\n'}
            </span>
          )
          return (
            <span
              key={n}
              className={`${css.line} ${n === now ? css.now : ''} ${chosen ? css.chosen : ''} ${pick?.right === n ? css.right : ''}`}
              data-line={n}
            >
              {pick && line.trim() !== '' ? (
                <button
                  type="button"
                  className={css.pick}
                  aria-pressed={chosen}
                  aria-label={`Line ${n}: ${line.trim()}`}
                  onClick={() => pick.choose(n)}
                >
                  {n}
                </button>
              ) : (
                !plain && (
                  <span className={css.no} aria-hidden="true">
                    {n}
                  </span>
                )
              )}
              {row}
            </span>
          )
        })}
      </code>
    </pre>
  )
}

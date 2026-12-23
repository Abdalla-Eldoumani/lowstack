'use client'

import type { Lang, Problem, Scope } from '@/lib/engine'
import { barTop, bring } from '@/lib/bring'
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
  // On a low screen a long program scrolls in its own box, and that box in the left half of the page.
  // The line in question is kept in view. At first the text comes before it.
  const moved = useRef(false)
  useEffect(() => {
    const own = box.current
    const row = now ? own?.querySelector(`[data-line="${now}"]`) : null
    if (!own || !row) return
    const watch = new ResizeObserver(() => bring(own, row))
    watch.observe(own)
    if (moved.current) {
      bring(own, row)
      bring(own.closest('[data-scrolls]'), row, barTop())
    }
    moved.current = true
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
              aria-current={n === now ? 'step' : undefined}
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

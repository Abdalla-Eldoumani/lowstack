'use client'

import { Logo } from '@/components/Logo'
import Link from 'next/link'
import css from './Strip.module.css'

export interface Segment {
  name: string
  state: 'past' | 'now' | 'next' | 'right' | 'wrong'
  open?: () => void
}

/** The line at the top: the way out, where you are, and how far it goes. */
export function Strip({
  back,
  title,
  segments,
  label,
}: {
  back: { href: string; name: string }
  title: string
  segments: Segment[]
  label: string
}) {
  return (
    <header className={css.top}>
      <div className={css.strip}>
        <Link href={back.href} className={css.home} aria-label={back.name}>
          <Logo size={28} />
          <span>{back.name}</span>
        </Link>
        <h1>{title}</h1>
        <nav aria-label={label}>
          <ol className={css.steps}>
            {segments.map((s, i) => {
              const text = `${i + 1} of ${segments.length}: ${s.name}${s.state === 'right' ? ', right' : s.state === 'wrong' ? ', not right' : ''}`
              return (
                <li key={i} className={css[s.state]} aria-current={s.state === 'now' ? 'step' : undefined}>
                  {s.open ? (
                    <button type="button" onClick={s.open}>
                      <span className="unseen">{text}</span>
                    </button>
                  ) : (
                    <span>
                      <span className="unseen">{text}</span>
                    </span>
                  )}
                </li>
              )
            })}
          </ol>
        </nav>
      </div>
    </header>
  )
}

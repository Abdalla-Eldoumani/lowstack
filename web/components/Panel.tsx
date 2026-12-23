'use client'

import { useScrolls } from '@/lib/useScrolls'
import { useRef } from 'react'
import css from './Panel.module.css'

/** A part of the machine with its name on it. */
export function Panel({
  name,
  aside,
  children,
  flush,
}: {
  name: string
  aside?: React.ReactNode
  children: React.ReactNode
  flush?: boolean
}) {
  const body = useRef<HTMLDivElement>(null)
  const keys = useScrolls(body)
  return (
    <section className={css.panel} aria-label={name}>
      <header className={css.head}>
        <h3>{name}</h3>
        {aside && <div className={css.aside}>{aside}</div>}
      </header>
      <div ref={body} className={flush ? css.flush : css.body} role="group" aria-label={name} {...keys}>
        {children}
      </div>
    </section>
  )
}

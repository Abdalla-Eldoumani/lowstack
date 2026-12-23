'use client'

import Link from 'next/link'
import { usePathname } from 'next/navigation'
import { useEffect, useRef } from 'react'
import { Logo } from './Logo'
import css from './Nav.module.css'

const PLACES = [
  ['/learn/', 'Lessons'],
  ['/practice/', 'Practice'],
  ['/machine/', 'Your own code'],
  ['/roadmaps/', 'Roadmaps'],
  ['/teach/', 'For instructors'],
] as const

export function Nav() {
  const path = usePathname()
  const places = useRef<HTMLUListElement>(null)
  // On a phone the names do not all fit. The one you are on should be among those you see.
  useEffect(() => {
    const [list, here] = [places.current, places.current?.querySelector<HTMLElement>('[aria-current]')]
    if (list && here) list.scrollLeft = here.offsetLeft - (list.clientWidth - here.offsetWidth) / 2
  }, [path])
  return (
    <header className={css.top}>
      <nav className={`page ${css.nav}`} aria-label="Main">
        <Link href="/" className={css.home}>
          <Logo />
          <span>Lowstack</span>
        </Link>
        <ul className={css.places} ref={places}>
          {PLACES.map(([href, name]) => (
            <li key={href}>
              <Link href={href} aria-current={path.startsWith(href) ? 'page' : undefined}>
                {name}
              </Link>
            </li>
          ))}
        </ul>
      </nav>
    </header>
  )
}

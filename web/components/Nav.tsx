'use client'

import Link from 'next/link'
import { usePathname } from 'next/navigation'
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
  return (
    <header className={css.top}>
      <nav className={`page ${css.nav}`} aria-label="Main">
        <Link href="/" className={css.home}>
          <Logo />
          <span>Lowstack</span>
        </Link>
        <ul className={css.places}>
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

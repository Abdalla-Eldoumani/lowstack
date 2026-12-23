'use client'

import { hasServer } from '@/lib/api'
import Link from 'next/link'
import { usePathname } from 'next/navigation'
import { useEffect, useRef } from 'react'
import { Logo } from './Logo'
import css from './Nav.module.css'

const PLACES: [name: string, address: string, ...more: string[]][] = [
  ['Lessons', '/learn/'],
  ['Practice', '/practice/'],
  ['Your own code', '/machine/'],
  ...(hasServer ? [['Classes', '/class/', '/assignment/'] as [string, string, string]] : []),
  ['Roadmaps', '/roadmaps/'],
  ['For instructors', '/teach/'],
]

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
          {PLACES.map(([name, href, ...more]) => (
            <li key={href}>
              <Link href={href} aria-current={[href, ...more].some((a) => path.startsWith(a)) ? 'page' : undefined}>
                {name}
              </Link>
            </li>
          ))}
        </ul>
      </nav>
    </header>
  )
}

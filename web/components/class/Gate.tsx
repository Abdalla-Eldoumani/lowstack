'use client'

import { hasServer, type Me, useFetched } from '@/lib/api'
import Link from 'next/link'
import css from './class.module.css'
import { SignIn } from './SignIn'

/** Lets people through who are signed in, and helps the others. */
export function Gate({ why, children }: { why: string; children: (me: Me, again: () => void) => React.ReactNode }) {
  const { data: me, error, again } = useFetched<Me | { user: null }>(hasServer ? '/me' : null)

  if (!hasServer) {
    return (
      <main id="main" className={`page ${css.main}`}>
        <h1>Classes need a server</h1>
        <div className="prose">
          <p>
            This copy of Lowstack is only the website. Lessons, practice and your own code all work here, because they run in your browser.
            Classes, handing in and lab checks need the Lowstack server, which keeps the results somewhere that an instructor can trust.
          </p>
          <p>
            <Link href="/teach/">What it does for a course</Link>
          </p>
        </div>
      </main>
    )
  }
  if (error) {
    return (
      <main id="main" className={`page ${css.main}`}>
        <h1>That did not work</h1>
        <p>{error.message}</p>
        <p>
          <button type="button" className="key second" onClick={again}>
            Try again
          </button>
        </p>
      </main>
    )
  }
  if (!me) return <main id="main" className={`page ${css.main}`} aria-busy="true" />
  if (!me.user) {
    return (
      <main id="main" className={`page ${css.main}`}>
        <SignIn done={again} why={why} />
      </main>
    )
  }
  return children(me, again)
}

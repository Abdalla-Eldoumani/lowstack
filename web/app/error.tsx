'use client'

import { Contact } from '@/components/Contact'
import { Footer } from '@/components/Footer'
import { Nav } from '@/components/Nav'
import css from '@/components/Prose.module.css'

/** What people see when a page breaks while it is being drawn. */
export default function Broken() {
  return (
    <>
      <Nav />
      <main id="main" className={`page ${css.text}`}>
        <h1>Something on this page broke</h1>
        <p>That is our mistake and not yours. What you have finished is still saved. It usually helps to load the page again.</p>
        <p>
          <button type="button" className="key" onClick={() => location.reload()}>
            Load it again
          </button>
        </p>
        <p>
          If it happens twice, please <Contact /> and say which page it was.
        </p>
      </main>
      <Footer />
    </>
  )
}

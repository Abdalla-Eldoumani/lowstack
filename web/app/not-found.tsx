import { Footer } from '@/components/Footer'
import { Nav } from '@/components/Nav'
import css from '@/components/Prose.module.css'
import Link from 'next/link'

export const metadata = { title: 'Nothing here' }

export default function Page() {
  return (
    <>
      <Nav />
      <main id="main" className={`page ${css.text}`}>
        <h1>This address points to nothing</h1>
        <p>In C that would have been a segmentation fault. Here it is only a page that does not exist, or that has moved.</p>
        <p>
          <Link className="key" href="/learn/">
            Go to the lessons
          </Link>
        </p>
      </main>
      <Footer />
    </>
  )
}

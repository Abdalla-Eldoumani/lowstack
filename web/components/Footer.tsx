import Link from 'next/link'
import { CODE, Contact } from './Contact'
import css from './Footer.module.css'
import { Theme } from './Theme'

export function Footer() {
  return (
    <footer className={css.foot}>
      <div className={`page ${css.row}`}>
        <p className={css.what}>
          Lowstack is built by four students at the University of Calgary. It runs entirely in your browser, and your code stays there until
          you hand it in to a class.
        </p>
        <ul>
          <li>
            <Link href="/about/">How it works, and where the facts come from</Link>
          </li>
          <li>
            <Link href="/accessibility/">Accessibility</Link>
          </li>
          <li>
            <Link href="/privacy/">Privacy</Link>
          </li>
          <li>
            <Contact write="Write" />
          </li>
          <li>
            <a href={CODE}>The code</a>
          </li>
        </ul>
        <Theme />
      </div>
    </footer>
  )
}

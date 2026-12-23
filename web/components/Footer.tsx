import Link from 'next/link'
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
        </ul>
        <Theme />
      </div>
    </footer>
  )
}

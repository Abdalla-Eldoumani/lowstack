import { Contact } from '@/components/Contact'
import css from '@/components/Prose.module.css'

export const metadata = {
  title: 'Accessibility',
  description:
    'What we have done so that Lowstack works without a mouse, without colours and without seeing the pictures, and what is still missing.',
}

export default function Page() {
  return (
    <main id="main" className={`page ${css.text}`}>
      <h1>Accessibility</h1>
      <p>
        Lowstack shows things that cannot be seen, so it depends on pictures more than most sites. We have tried to make sure that nobody
        needs them. If something does not work for you, that is a mistake of ours, and we would like to know about it: <Contact />.
      </p>

      <h2>What works</h2>
      <ul>
        <li>Everything can be done with the keyboard. In the editor, Tab makes space. Press Escape and then Tab to leave it.</li>
        <li>
          Every step of a run is also a sentence, such as “b is now 3”, and a screen reader reads it when you move on. Memory is a table
          with the name, the value and the address of every variable.
        </li>
        <li>The timeline can be opened as a table, with a row for every line that ran and a column for every variable.</li>
        <li>A colour is never the only sign. Every wire has its name next to it, and right and wrong have a mark and a word.</li>
        <li>Text and controls have a contrast of at least 4.5 to 1 in both the light and the dark version.</li>
        <li>
          The buttons of the board can be told to stay down until they are pressed again, so nobody has to hold a key while something
          happens.
        </li>
        <li>If your device asks for less motion, runs jump to where they end instead of playing.</li>
        <li>An instructor can give a student more time in every lab check, up to three times as much. Other students are not told.</li>
        <li>
          Text can be enlarged to 200 percent, and pages fit a phone without scrolling sideways. Code and tables scroll in their own box.
        </li>
      </ul>

      <h2>What does not work yet</h2>
      <ul>
        <li>The picture on the board’s screen can be read as a list of rows. That is not enough to play a game on it.</li>
        <li>
          We have checked the pages with an automatic tool and with the keyboard. People who use a screen reader every day have not tried
          them yet.
        </li>
      </ul>
      <p>We measure ourselves against level AA of the Web Content Accessibility Guidelines, version 2.2.</p>
    </main>
  )
}

import { Dots } from '@/components/Dots'
import { Hero } from '@/components/Hero'
import { LiveBoard } from '@/components/LiveBoardSection'
import { course, outline } from '@/lib/content'
import Link from 'next/link'
import css from './home.module.css'

export default function Page() {
  return (
    <main id="main">
      <Hero />

      <section className={`page ${css.part}`}>
        <h2>Nearly right is hard to notice</h2>
        <div className={css.words}>
          <p>
            Most people who learn C carry a few ideas that are nearly right. A function can change what I pass to it. A line only changes
            the variable it names. After <code>free</code>, the pointer is empty. They survive every lecture, because a program built on
            them often runs.
          </p>
          <p>
            So Lowstack asks before it shows. When your answer is wrong, it can say which idea it came from, because it has run your program
            the way that idea says, and got your answer. Then it runs it the way the machine does, and you see where the two part ways.
          </p>
        </div>
      </section>

      <section className={`page ${css.part}`}>
        <h2>A screen is a piece of memory</h2>
        <div className={css.words}>
          <p>
            Store a number at the right address, and a dot lights up. That is all this program does. Switch the board on, hold a button down
            and draw something.
          </p>
          <p>
            {outline.length} lessons begin with a single variable and go on to games, networks, robots and the inside of a processor. There
            are {course.problems.length} small programs to write as well, and questions that are new every time.
          </p>
          <p className={css.links}>
            <Link href="/learn/">See all lessons</Link>
            <Link href="/practice/">Go straight to practice</Link>
          </p>
        </div>
        <LiveBoard />
      </section>

      <section className={`page ${css.part}`}>
        <h2>What are you curious about?</h2>
        <div className={css.words}>
          <p>Pick one, and see what to learn for it, in which order, and what to build on the way.</p>
        </div>
        <ul className={css.fields}>
          {course.sectors.map((s) => (
            <li key={s.id}>
              <Dots rows={s.picture} />
              <Link href={`/roadmaps/${s.id}/`}>{s.title}</Link>
            </li>
          ))}
        </ul>
      </section>

      <section className={`page ${css.part}`}>
        <h2>If you teach this</h2>
        <div className={css.words}>
          <p>
            A program that passes its tests no longer tells you whether the student understands it. Lowstack can ask each student about the
            code they handed in: what a variable holds on line 14, which line writes past the end, where a pointer leads. The answers come
            from running that code, so they are marked at once and nobody has to write them.
          </p>
          <p>
            <Link href="/teach/">How it works in a course</Link>
          </p>
        </div>
      </section>
    </main>
  )
}

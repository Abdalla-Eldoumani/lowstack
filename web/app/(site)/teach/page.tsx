import { Beliefs } from '@/components/class/Beliefs'
import { CODE, Contact } from '@/components/Contact'
import { Inline } from '@/components/Rich'
import { course, ideas } from '@/lib/content'
import Link from 'next/link'
import { Example } from './Example'
import css from './teach.module.css'

export const metadata = {
  title: 'For instructors',
  description: 'Ask every student a few questions about the program they handed in themselves. The answers come from running it.',
}

/** Made up, and said to be. It shows what the page looks like, not what any class has done. */
const STUDENTS = 24
const BELIEVED = Object.entries({ 'by-reference': 9, 'only-what-it-names': 6, 'mine-after-free': 4 }).map(([id, students]) => {
  const idea = ideas.find((i) => i.id === id)
  if (!idea) throw new Error(`there is no idea ${id}`)
  return { idea, students }
})

/** What a chapter teaches, in the words that course outlines use. */
const chapters = course.units.map((u) => ({
  ...u,
  terms: [...new Set(u.lessons.flatMap((id) => course.lessons.find((l) => l.id === id)?.terms ?? []))],
}))
const tasks = course.problems.length + course.lessons.flatMap((l) => l.step).filter((s) => s.kind === 'write' && !s.open).length

export default function Page() {
  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <h1>Ask every student about their own program</h1>
        <div className={css.words}>
          <p>
            A program that passes its tests used to tell you that somebody understood it. An oral exam still does, but nobody has the hours
            for two hundred of them.
          </p>
          <p>
            Lowstack asks what you would ask: what does this variable hold on line 14, which line writes past the end, where does this
            pointer lead. It asks about the code each student handed in, and it knows the answers because it has run that code. There is no
            AI model behind it, so the same program always gets the same marks.
          </p>
        </div>
      </header>

      <section className={css.part}>
        <h2>See it on a program</h2>
        <Example />
      </section>

      <section className={css.part}>
        <h2>One lab, from start to finish</h2>
        <ol className={css.steps}>
          <li>
            <h3>You set a task</h3>
            <p>
              One of our {tasks}, or your own with your own tests. Tests can be hidden. It takes about as long as writing the email about
              it.
            </p>
          </li>
          <li>
            <h3>Students hand in</h3>
            <p>
              They write in the browser and see at once which tests pass. The server runs everything again, and it notices what a normal run
              lets through: a write past the end of an array, memory that is used after it was freed, a variable nobody has set.
            </p>
          </li>
          <li>
            <h3>You open the check in the lab</h3>
            <p>
              You write a code of five letters on the board. Each student gets up to eight questions about their own program and has about
              eight minutes. You decide how many of both.
            </p>
          </li>
          <li>
            <h3>You see what the class believes</h3>
            <p>
              Wrong answers are matched with the ideas they come from, so you walk into the next lecture knowing what to explain. The grades
              go into Brightspace or Canvas as a file.
            </p>
          </li>
        </ol>
      </section>

      <section className={css.part}>
        <h2>What comes back to you</h2>
        <div className={css.sample}>
          <p className={css.soft}>An example with invented numbers: {STUDENTS} students, one lab.</p>
          <Beliefs ideas={BELIEVED} of={STUDENTS} taught={ideas} />
          <p>
            How does it know? Every wrong option is what would have come out if that idea were true. When a student gives exactly that
            answer, the idea is a good guess at what they believe, and you see how many of them share it.
          </p>
        </div>
      </section>

      <section className={css.part}>
        <h2>Does it fit your course?</h2>
        <div className={css.sample}>
          <p>
            Students can use the lessons and the practice whenever they like, without an account. These are the {chapters.length} chapters,
            in the words of a course outline.
          </p>
          <dl className={css.covers}>
            {chapters.map((u) => (
              <div key={u.id}>
                <dt>
                  <Link href={`/learn/#${u.id}`}>{u.title}</Link>
                </dt>
                <dd>
                  <Inline text={u.terms.join(', ')} />
                </dd>
              </div>
            ))}
          </dl>
        </div>
      </section>

      <section className={css.part}>
        <h2>What it does not do</h2>
        <ul className={css.limits}>
          <li>It does not watch anybody. Somebody has to be in the room, as in any lab exam.</li>
          <li>It is not a plagiarism checker. It asks whether a student understands the program, wherever it came from.</li>
          <li>
            It covers the C of a first systems course and RISC-V assembly, also when that was written for RARS or Venus or comes out of GCC.
            64-bit integers, threads and files are missing, and an array needs a constant size.
          </li>
          <li>It has not been used in a course yet. That is what we are looking for.</li>
        </ul>
      </section>

      <section className={css.part}>
        <h2>Try it in one lab</h2>
        <div className={css.words}>
          <p>
            We are four students at the University of Calgary, and this is our project in an entrepreneurship course. We would like to see
            it used in one lab section, and to hear what is wrong with it.
          </p>
          <p>
            Students need a browser and nothing else. The server keeps their name, their email, the programs they hand in and their answers,
            and it can show or delete all of it at any time.
          </p>
          {process.env.API ? (
            <p>
              <Link className="key" href="/class/?teach">
                Make a class
              </Link>
            </p>
          ) : (
            <p>
              Classes need a server, and this copy of the site has none. If you would like to try one with your students, <Contact />.
              Everything also runs on your own computer, and the <a href={`${CODE}#readme`}>README</a> says how.
            </p>
          )}
        </div>
      </section>
    </main>
  )
}

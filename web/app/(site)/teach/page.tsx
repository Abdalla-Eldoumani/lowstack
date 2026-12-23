import { Inline } from '@/components/Rich'
import classes from '@/components/class/class.module.css'
import { ideas } from '@/lib/content'
import Link from 'next/link'
import { Example } from './Example'
import css from './teach.module.css'

export const metadata = {
  title: 'For instructors',
  description: 'Ask every student a few questions about the program they handed in themselves. The answers come from running it.',
}

/** Made up, and said to be. It shows what the page looks like, not what any class has done. */
const STUDENTS = 24
const BELIEVED: [id: string, students: number][] = [
  ['by-reference', 9],
  ['only-what-it-names', 6],
  ['mine-after-free', 4],
]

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
            <p>One of ours, or your own with your own tests. Tests can be hidden. It takes about as long as writing the email about it.</p>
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
              You write a code of five letters on the board. Each student gets three questions about their own program and has a few minutes.
              Nobody else has the same ones.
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
          <ul className={classes.ideas}>
            {BELIEVED.map(([id, n]) => {
              const idea = ideas.find((i) => i.id === id)
              if (!idea) throw new Error(`there is no idea ${id}`)
              return (
                <li key={id}>
                  <q>
                    <Inline text={idea.says} />
                  </q>
                  <span className={classes.boxes} role="img" aria-label={`${n} of ${STUDENTS} students`}>
                    {Array.from({ length: STUDENTS }, (_, i) => (
                      <i key={i} className={i < n ? classes.on : undefined} />
                    ))}
                  </span>
                  <span>
                    {n} of {STUDENTS}. <Inline text={idea.truth} />
                  </span>
                </li>
              )
            })}
          </ul>
          <p>
            How does it know? Every wrong option was worked out by running the program the way that idea says it runs. If a student gives
            exactly that answer, the idea is a good guess, and you see how many made it.
          </p>
        </div>
      </section>

      <section className={css.part}>
        <h2>What it does not do</h2>
        <ul className={css.limits}>
          <li>It does not watch anybody. Somebody has to be in the room, as in any lab exam.</li>
          <li>It is not a plagiarism checker. It asks whether a student understands the program, wherever it came from.</li>
          <li>It covers the C of a first systems course and RISC-V assembly. Floating point, 64-bit integers, threads and files are missing.</li>
          <li>It has not been used in a course yet. That is what we are looking for.</li>
        </ul>
      </section>

      <section className={css.part}>
        <h2>Try it in one lab</h2>
        <div className={css.words}>
          <p>
            We are four students at the University of Calgary, and this is our project in an entrepreneurship course. We would like to see it
            used in one lab section, and to hear what is wrong with it.
          </p>
          <p>
            Students need a browser and nothing else. The server keeps their name, their email, the programs they hand in and their answers,
            and it can show or delete all of it at any time.
          </p>
          <p>
            <Link className="key" href="/class/">
              Make a class
            </Link>
          </p>
        </div>
      </section>
    </main>
  )
}

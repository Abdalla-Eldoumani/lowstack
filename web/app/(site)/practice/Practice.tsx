'use client'

import { Inline } from '@/components/Rich'
import { Says } from '@/components/Says'
import type { Taught } from '@/lib/course'
import { TOPICS } from '@/lib/practice'
import { DAY, useSaved } from '@/lib/progress'
import Link from 'next/link'
import css from './Practice.module.css'

const when = (due: number, now: number) => {
  const days = Math.ceil((due - now) / DAY)
  return days <= 0 ? 'comes back in your next session' : days === 1 ? 'comes back tomorrow' : `comes back in ${days} days`
}

export function Practice({ count, ideas }: { count: Record<string, number>; ideas: Taught[] }) {
  const saved = useSaved()
  const now = Date.now()
  const mine = Object.entries(saved.ideas)
    .filter(([, m]) => m.missed > 0)
    .flatMap(([id, memo]) => {
      const idea = ideas.find((i) => i.id === id)
      return idea ? [{ idea, memo }] : []
    })
    .sort((a, b) => a.memo.due - b.memo.due)

  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <h1>Practice</h1>
        <p className="prose">
          Ten small programs, one question about each. Names and numbers are new every time, so there is nothing to learn by heart. What you
          got wrong before comes first.
        </p>
        <p>
          <Link className="key" href="/practice/session/">
            Ask me ten questions
          </Link>
        </p>
      </header>

      <section>
        <h2>Only one topic</h2>
        <ul className={css.topics}>
          {Object.entries(TOPICS).map(([id, t]) => (
            <li key={id}>
              <Link href={`/practice/session/?topic=${id}`}>{t.name}</Link>
              <p>
                {t.about} {count[id]} kinds of question.
              </p>
            </li>
          ))}
        </ul>
      </section>

      <section>
        <h2>Ideas that have caught you</h2>
        {mine.length === 0 ? (
          <p className="prose">
            Nothing here yet. When an answer is wrong in a way that many people are wrong, the idea behind it is written down here, and it
            is asked about again until you no longer fall for it.
          </p>
        ) : (
          <ul className={css.ideas}>
            {mine.map(({ idea, memo }) => (
              <li key={idea.id}>
                <Says idea={idea} />
                <p>
                  <Inline text={idea.truth} />
                </p>
                {idea.lesson && (
                  <p>
                    The lesson about it: <Link href={`/learn/${idea.lesson.id}/`}>{idea.lesson.title}</Link>
                  </p>
                )}
                <p className={css.when}>
                  Caught you {memo.missed === 1 ? 'once' : `${memo.missed} times`}, {when(memo.due, now)}.
                </p>
              </li>
            ))}
          </ul>
        )}
      </section>
    </main>
  )
}

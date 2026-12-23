'use client'

import { Inline } from '@/components/Rich'
import { Says } from '@/components/Says'
import type { Listed, Taught } from '@/lib/course'
import { LEVELS, TOPICS } from '@/lib/practice'
import { DAY, useSaved } from '@/lib/progress'
import Link from 'next/link'
import css from './Practice.module.css'

const when = (due: number, now: number) => {
  const days = Math.ceil((due - now) / DAY)
  return days <= 0 ? 'comes back in your next session' : days === 1 ? 'comes back tomorrow' : `comes back in ${days} days`
}

export function Practice({ kinds, problems, ideas }: { kinds: Record<string, number>; problems: Listed[]; ideas: Taught[] }) {
  const saved = useSaved()
  const now = Date.now()
  const mine = Object.entries(saved.ideas)
    .filter(([, m]) => m.missed > 0)
    .flatMap(([id, memo]) => {
      const idea = ideas.find((i) => i.id === id)
      return idea ? [{ idea, memo }] : []
    })
    .sort((a, b) => a.memo.due - b.memo.due)
  const next = problems.find((p) => !saved.solved[p.id])

  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <h1>Practice</h1>
        <div className={css.ways}>
          <div>
            <h2>Say what happens</h2>
            <p>
              Ten small programs, one question about each. Names and numbers are new every time, so there is nothing to learn by heart.
              {mine.length > 0 && ' What caught you before comes first.'}
            </p>
            <Link className="key" href="/practice/session/">
              Ask me ten questions
            </Link>
          </div>
          <div>
            <h2>Write it yourself</h2>
            <p>
              {problems.length} small programs to write. Some take a few lines, and some take a good idea. The machine checks them, and then
              it asks you about your own code.
            </p>
            {next && (
              <Link className="key" href={`/practice/${next.id}/`}>
                Start with “{next.title}”
              </Link>
            )}
          </div>
        </div>
      </header>

      {Object.entries(TOPICS).map(([id, t]) => (
        <section key={id} id={id} aria-labelledby={`${id}-name`} className={css.topic}>
          <div className={css.about}>
            <h2 id={`${id}-name`}>{t.name}</h2>
            <p>{t.about}</p>
            <p>
              <Link href={`/practice/session/?topic=${id}`}>Ten questions about this</Link>
              <span className={css.soft}>, from {kinds[id]} kinds</span>
            </p>
          </div>
          <ul className={css.list}>
            {problems
              .filter((p) => p.topic === id)
              .map((p) => {
                const state = saved.solved[p.id] ? 'done' : saved.code[`problem/${p.id}`] !== undefined ? 'begun' : 'new'
                return (
                  <li key={p.id} data-state={state}>
                    <Link href={`/practice/${p.id}/`}>{p.title}</Link>
                    <span className={css.soft}>{state === 'done' ? 'solved' : state === 'begun' ? 'begun' : LEVELS[p.level]}</span>
                  </li>
                )
              })}
          </ul>
        </section>
      ))}

      <section className={css.topic} aria-labelledby="caught">
        <h2 id="caught">Ideas that have caught you</h2>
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
                <p className={css.soft}>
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

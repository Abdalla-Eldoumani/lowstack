'use client'

import type { Outline, Unit } from '@/lib/course'
import { useSaved } from '@/lib/progress'
import Link from 'next/link'
import css from './Lessons.module.css'

/** Every lesson in order, with what is done and where to go on. */
export function Lessons({ units, outline }: { units: Unit[]; outline: Outline[] }) {
  const { lessons } = useSaved()
  const begun = outline.find((l) => lessons[l.id] && !lessons[l.id]?.done)
  const next = begun ?? outline.find((l) => !lessons[l.id]?.done) ?? outline[0]
  const some = Object.keys(lessons).length > 0
  const minutes = outline.reduce((n, l) => n + l.minutes, 0)
  const number = new Map(outline.map((l, i) => [l.id, i + 1]))
  const step = next ? (lessons[next.id]?.at ?? 0) + 1 : 1

  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <h1>{outline.length} lessons, one long story</h1>
        <div className="prose">
          <p>
            Each one takes about ten minutes and is made of small steps: read a little, say what will happen, watch it happen, then write
            something yourself. All of it together is about {Math.round(minutes / 60)} hours.
          </p>
          <p>
            Start at the top if C is new to you. If you have written C before and it still surprises you, begin with{' '}
            <Link href="/learn/swap/">Why swap does not swap</Link> and see how it goes.
          </p>
        </div>
        {next && (
          <p>
            <Link className="key" href={`/learn/${next.id}/`}>
              {some ? `Carry on: ${next.title}` : `Start: ${next.title}`}
            </Link>
            {begun && (
              <span className={css.where}>
                step {Math.min(step, next.steps)} of {next.steps}
              </span>
            )}
          </p>
        )}
      </header>
      {units.map((u) => (
        <section key={u.id} className={css.unit} aria-labelledby={u.id}>
          <div className={css.about}>
            <h2 id={u.id}>{u.title}</h2>
            <p>{u.intro}</p>
          </div>
          <ol className={css.list}>
            {u.lessons.map((id) => {
              const l = outline.find((o) => o.id === id)
              if (!l) return null
              const mine = lessons[id]
              const state = mine?.done ? 'done' : mine ? 'begun' : 'new'
              return (
                <li key={id} data-state={state}>
                  <Link href={`/learn/${id}/`}>
                    <span className={css.number}>{number.get(id)}</span>
                    <span className={css.title}>{l.title}</span>
                    <span className={css.can}>
                      {l.can.charAt(0).toUpperCase()}
                      {l.can.slice(1)}
                    </span>
                    <span className={css.time}>
                      {state === 'done'
                        ? 'done'
                        : state === 'begun'
                          ? `at step ${Math.min((mine?.at ?? 0) + 1, l.steps)} of ${l.steps}`
                          : `${l.minutes} min`}
                    </span>
                  </Link>
                </li>
              )
            })}
          </ol>
        </section>
      ))}
    </main>
  )
}

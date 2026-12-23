'use client'

import { Contact } from '@/components/Contact'
import { Inline } from '@/components/Rich'
import type { Outline, Unit } from '@/lib/course'
import { type Saved, useSaved } from '@/lib/progress'
import Link from 'next/link'
import { useDeferredValue, useId, useState } from 'react'
import css from './Lessons.module.css'

/** Pointers should find pointer, and debounce should find debouncing. */
const ENDINGS = ['ing', 'ions', 'ion', 'ives', 'ive', 'es', 'e', 's']
const stem = (word: string) => {
  const ending = ENDINGS.find((e) => word.endsWith(e) && word.length - e.length >= 4)
  return ending ? word.slice(0, -ending.length) : word
}

type Mine = Saved['lessons']
const stateOf = (mine: Mine, id: string) => (mine[id]?.done ? 'done' : mine[id] ? 'begun' : 'new')

/** All lessons: where to start, what there is, and a way to find something. */
export function Lessons({ units, outline }: { units: Unit[]; outline: Outline[] }) {
  const { lessons: mine } = useSaved()
  const [typed, setTyped] = useState('')
  const words = useDeferredValue(typed).toLowerCase().split(/\s+/).filter(Boolean).map(stem)
  const id = useId()
  const begun = outline.find((l) => stateOf(mine, l.id) === 'begun')
  const next = begun ?? outline.find((l) => stateOf(mine, l.id) === 'new') ?? outline[0]
  const some = Object.keys(mine).length > 0
  const number = new Map(outline.map((l, i) => [l.id, i + 1]))

  const matching = (l: Outline, u: Unit) => {
    const text = `${l.title} ${l.can} ${l.terms.join(' ')} ${u.title}`.toLowerCase()
    return words.every((w) => text.includes(w))
  }
  const shown = units.map((u) => ({
    unit: u,
    lessons: u.lessons.flatMap((x) => outline.find((l) => l.id === x) ?? []).filter((l) => words.length === 0 || matching(l, u)),
  }))
  const found = shown.reduce((n, s) => n + s.lessons.length, 0)

  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <h1>{outline.length} lessons</h1>
        <div className="prose">
          <p>
            Each one takes about ten minutes: read a little, say what will happen, watch it happen, then write something yourself. The first
            five chapters build on each other. After that you can go wherever you like.
          </p>
          <p>
            If you have written C before and it still surprises you, begin with <Link href="/learn/swap/">Why swap does not swap</Link>.
          </p>
        </div>
        {next && (
          <p>
            <Link className="key" href={`/learn/${next.id}/`}>
              {some ? `Carry on: ${next.title}` : `Start: ${next.title}`}
            </Link>
            {begun && (
              <span className={css.where}>
                step {Math.min((mine[begun.id]?.at ?? 0) + 1, begun.steps)} of {begun.steps}
              </span>
            )}
          </p>
        )}
        {some && (
          <p>
            <Link href="/privacy/#device">Take my progress to another computer</Link>
          </p>
        )}
      </header>

      <nav className={css.index} aria-label="Chapters">
        <Chapters name="First, in this order" units={units.filter((u) => u.ground)} mine={mine} ordered />
        <Chapters name="Then whatever you like" units={units.filter((u) => !u.ground)} mine={mine} />
      </nav>

      <div className={css.find} role="search">
        <label htmlFor={id}>Find a lesson</label>
        <input
          id={id}
          type="search"
          className="field"
          value={typed}
          onChange={(e) => setTyped(e.target.value)}
          placeholder="malloc, cache, robot, overflow"
          autoComplete="off"
        />
        <p role="status">
          {words.length > 0 &&
            (found === 0 ? (
              <>
                No lesson about that yet. If you would like one, <Contact />.
              </>
            ) : found === 1 ? (
              '1 lesson'
            ) : (
              `${found} lessons`
            ))}
        </p>
      </div>

      {shown.map(({ unit: u, lessons }) =>
        lessons.length === 0 ? null : (
          <section key={u.id} id={u.id} className={css.unit} aria-labelledby={`${u.id}-name`}>
            <div className={css.about}>
              <h2 id={`${u.id}-name`}>{u.title}</h2>
              <p>
                <Inline text={u.intro} />
              </p>
            </div>
            <ol className={css.list}>
              {lessons.map((l) => {
                const state = stateOf(mine, l.id)
                return (
                  <li key={l.id} data-state={state}>
                    <Link href={`/learn/${l.id}/`}>
                      <span className={css.number}>{number.get(l.id)}</span>
                      <span className={css.title}>{l.title}</span>
                      <span className={css.can}>
                        <Inline text={l.can.charAt(0).toUpperCase() + l.can.slice(1)} />
                        {words.length > 0 && (
                          <span className={css.terms}>
                            <Inline text={l.terms.join(', ')} />
                          </span>
                        )}
                      </span>
                      <span className={css.time}>
                        {state === 'done'
                          ? 'done'
                          : state === 'begun'
                            ? `at step ${Math.min((mine[l.id]?.at ?? 0) + 1, l.steps)} of ${l.steps}`
                            : `${l.minutes} min`}
                      </span>
                    </Link>
                  </li>
                )
              })}
            </ol>
          </section>
        ),
      )}
    </main>
  )
}

/** One half of the index. Every lesson is a box, and the boxes fill up. */
function Chapters({ name, units, mine, ordered }: { name: string; units: Unit[]; mine: Mine; ordered?: boolean }) {
  const List = ordered ? 'ol' : 'ul'
  return (
    <div>
      <h2>{name}</h2>
      <List>
        {units.map((u) => {
          const done = u.lessons.filter((l) => mine[l]?.done).length
          return (
            <li key={u.id}>
              <a href={`#${u.id}`}>{u.title}</a>
              <span className={css.boxes} aria-hidden="true">
                {u.lessons.map((l) => (
                  <i key={l} data-state={stateOf(mine, l)} />
                ))}
              </span>
              <span className="unseen">{done > 0 ? `, ${done} of ${u.lessons.length} lessons done` : `, ${u.lessons.length} lessons`}</span>
            </li>
          )
        })}
      </List>
    </div>
  )
}

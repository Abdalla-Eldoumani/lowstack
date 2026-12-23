'use client'

import { Predict } from '@/components/lesson/Predict'
import { Strip } from '@/components/lesson/Strip'
import { Inline } from '@/components/Rich'
import { Says } from '@/components/Says'
import type { Drill, Taught } from '@/lib/course'
import type { Verdict } from '@/lib/engine'
import { choose, fill, TOPICS } from '@/lib/practice'
import { remember, save, useSaved } from '@/lib/progress'
import { useEngine, useRun } from '@/lib/useMachine'
import Link from 'next/link'
import { useEffect, useMemo, useRef, useState } from 'react'
import css from './Session.module.css'

const COUNT = 10

interface Card {
  drill: Drill
  source: string
}

export function Session({ drills, ideas }: { drills: Drill[]; ideas: Taught[] }) {
  const { ready, failed } = useEngine()
  const saved = useSaved()
  const [topic, setTopic] = useState<string | null>(null)
  const [cards, setCards] = useState<Card[]>([])
  const [answers, setAnswers] = useState<Verdict[]>([])

  const deal = (t: string | null) => {
    setAnswers([])
    setCards(choose(drills, saved, COUNT, t).map((drill) => ({ drill, source: fill(drill) })))
  }
  useEffect(() => {
    const t = new URLSearchParams(window.location.search).get('topic')
    const known = t && TOPICS[t] ? t : null
    setTopic(known)
    deal(known)
    // Once, when the session opens. Later answers must not shuffle the cards that are left.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  const at = answers.length
  const card = cards[at]
  const done = (v: Verdict) => {
    if (!card) return
    save((s) => ({ drills: { ...s.drills, [card.drill.id]: remember(s.drills[card.drill.id], v.right) } }))
    setAnswers([...answers, v])
  }

  return (
    <>
      <Strip
        back={{ href: '/practice/', name: 'Stop' }}
        title={topic ? (TOPICS[topic]?.name ?? 'Practice') : 'Practice'}
        label="Questions of this session"
        segments={cards.map((_, i) => {
          const v = answers[i]
          return { name: `Question ${i + 1}`, state: v ? (v.right ? 'right' : 'wrong') : i === at ? 'now' : 'next' }
        })}
      />
      <main id="main">
        {failed ? (
          <p className={css.note}>The machine did not load. Check your connection and reload the page.</p>
        ) : card ? (
          <OneCard key={at} card={card} at={at} total={cards.length} ready={ready} done={done} />
        ) : cards.length > 0 ? (
          <Result answers={answers} ideas={ideas} again={() => deal(topic)} />
        ) : null}
      </main>
    </>
  )
}

function OneCard({ card, at, total, ready, done }: { card: Card; at: number; total: number; ready: boolean; done: (v: Verdict) => void }) {
  const { drill, source } = card
  const run = useRun(ready, source, drill.lang)
  const q = useMemo(() => run.machine?.ask(drill.ask) ?? null, [run.machine, drill.ask])
  if (!q) return null
  return (
    <Predict
      title={`Question ${at + 1}`}
      source={source}
      lang={drill.lang}
      run={run}
      ready={ready}
      q={q}
      seed={source.length * 13 + at}
      focus={at > 0}
      onward={at + 1 === total ? 'See how it went' : 'Next question'}
      done={done}
    />
  )
}

function Result({ answers, ideas, again }: { answers: Verdict[]; ideas: Taught[]; again: () => void }) {
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    window.scrollTo(0, 0)
    heading.current?.focus({ preventScroll: true })
  }, [])
  const right = answers.filter((a) => a.right).length
  const caught = ideas.filter((i) => answers.some((a) => a.idea?.id === i.id))
  return (
    <div className={`page ${css.result}`}>
      <h2 ref={heading} tabIndex={-1}>
        {right} of {answers.length} right
      </h2>
      {caught.length > 0 ? (
        <section className="flow">
          <h3>These ideas caught you</h3>
          <ul>
            {caught.map((i) => (
              <li key={i.id}>
                <Says idea={i} />
                <p>
                  <Inline text={i.truth} />
                </p>
                {i.lesson && (
                  <p>
                    The lesson about it: <Link href={`/learn/${i.lesson.id}/`}>{i.lesson.title}</Link>
                  </p>
                )}
              </li>
            ))}
          </ul>
          <p>They come first in your next session.</p>
        </section>
      ) : (
        <p>None of the usual wrong ideas caught you. The questions you got right will stay away for a few days.</p>
      )}
      <p className={css.keys}>
        <button type="button" className="key" onClick={again}>
          Ten more
        </button>
        <Link href="/practice/">That is enough for today</Link>
      </p>
    </div>
  )
}

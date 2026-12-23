'use client'

import { Code } from '@/components/Code'
import { Inline } from '@/components/Rich'
import { Says } from '@/components/Says'
import { Frame } from '@/components/lesson/Frame'
import { JobBar } from '@/components/lesson/JobBar'
import { Own } from '@/components/lesson/Own'
import { Strip } from '@/components/lesson/Strip'
import { Write } from '@/components/lesson/Write'
import type { Listed, Named, Problem } from '@/lib/course'
import { type Exercise, type Idea, longest } from '@/lib/engine'
import { TOPICS } from '@/lib/practice'
import { save, useSaved } from '@/lib/progress'
import { useEngine } from '@/lib/useMachine'
import Link from 'next/link'
import { useEffect, useMemo, useRef, useState } from 'react'
import css from './Solve.module.css'

const PARTS = ['Write it', 'Questions about your program']

/** One small problem: write the program, answer for it, then compare it with ours. */
export function Solve({ problem: p, lesson, others }: { problem: Problem; lesson?: Named; others: Listed[] }) {
  const { ready, failed, retry } = useEngine()
  const [at, setAt] = useState(0)
  const [moved, setMoved] = useState(false)
  const [tripped, setTripped] = useState<Idea[]>([])
  const slot = `problem/${p.id}`
  const go = (to: number) => {
    setMoved(true)
    setAt(to)
  }
  const shared = { lang: p.exercise.lang, ready, focus: moved }

  return (
    <>
      <Strip
        back={{ href: `/practice/#${p.topic}`, name: 'Practice' }}
        title={p.title}
        label="Parts of this problem"
        segments={PARTS.map((name, i) => ({
          name,
          state: i === at ? 'now' : i < at ? 'past' : 'next',
          open: i < at ? () => go(i) : undefined,
        }))}
      />
      <main id="main">
        {failed ? (
          <Frame
            title="The machine did not start"
            text="Its file did not arrive. Check your connection. Nothing you have done is lost."
            lang="c"
            focus={false}
            bar={<JobBar mood="bad" job="Without the machine the problem cannot be checked." action="Try again" act={retry} />}
          />
        ) : at === 0 ? (
          <Write {...shared} slot={slot} step={{ kind: 'write', note: '', open: false, ...p }} lesson={lesson} done={() => go(1)} />
        ) : at === 1 ? (
          <Own
            {...shared}
            step={{ kind: 'own', title: 'Your own program', text: 'Two questions about what you have just written.', count: 2 }}
            task={{ slot, ...p }}
            skip
            caught={(idea) => setTripped((t) => (t.some((i) => i.id === idea.id) ? t : [...t, idea]))}
            done={() => {
              save((s) => ({ solved: { ...s.solved, [p.id]: Date.now() } }))
              go(2)
            }}
          />
        ) : (
          <End problem={p} slot={slot} others={others} tripped={tripped} />
        )}
      </main>
    </>
  )
}

function Program({ name, label, source, exercise }: { name: string; label: string; source: string; exercise: Exercise }) {
  const cost = useMemo(() => longest(source, exercise), [source, exercise])
  return (
    <section>
      <h3>{name}</h3>
      {cost !== null && <p>{cost.toLocaleString('en-CA')} instructions in the longest of the checks.</p>}
      <Code source={source} lang={exercise.lang} label={label} />
    </section>
  )
}

/** Without spaces and comments. */
const bare = (code: string) => code.replace(/\/\/.*|\/\*[^]*?\*\//g, '').replace(/\s+/g, '')

function End({ problem: p, slot, others, tripped }: { problem: Problem; slot: string; others: Listed[]; tripped: Idea[] }) {
  const { code, solved } = useSaved()
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    window.scrollTo(0, 0)
    heading.current?.focus({ preventScroll: true })
  }, [])
  const mine = code[slot] ?? p.solution
  const same = bare(mine) === bare(p.solution)
  const here = others.findIndex((o) => o.id === p.id)
  const next = [...others.slice(here + 1), ...others.slice(0, here)].find((o) => !solved[o.id])
  const topic = TOPICS[p.topic]?.name
  return (
    <div className={`page ${css.end}`}>
      <h2 ref={heading} tabIndex={-1}>
        {same ? 'Solved, the same way we did it' : 'Solved. This is how we did it'}
      </h2>
      {!same && (
        <div className={css.both}>
          <Program name="Yours" label="Your program" source={mine} exercise={p.exercise} />
          <Program name="Ours" label="Our program" source={p.solution} exercise={p.exercise} />
        </div>
      )}
      {tripped.length > 0 && (
        <section className="flow">
          <h3>What tripped you up</h3>
          <ul className={css.tripped}>
            {tripped.map((i) => (
              <li key={i.id}>
                <Says idea={i} />
                <p>
                  <Inline text={i.truth} />
                </p>
              </li>
            ))}
          </ul>
        </section>
      )}
      {!next && <p>That was the last open one in “{topic}”.</p>}
      <p className={css.keys}>
        {next && (
          <Link className="key" href={`/practice/${next.id}/`}>
            Next: {next.title}
          </Link>
        )}
        <Link className={next ? undefined : 'key'} href={`/practice/#${p.topic}`}>
          Choose another one
        </Link>
      </p>
    </div>
  )
}

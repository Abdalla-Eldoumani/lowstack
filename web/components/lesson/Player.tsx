'use client'

import { Code } from '@/components/Code'
import { Inline } from '@/components/Rich'
import { Says } from '@/components/Says'
import { Moment } from '@/components/Views'
import type { Lesson, Listed, Named, Outline, Step } from '@/lib/course'
import type { Idea } from '@/lib/engine'
import { LEVELS } from '@/lib/practice'
import { save, useSaved } from '@/lib/progress'
import { useEngine, useRun } from '@/lib/useMachine'
import dynamic from 'next/dynamic'
import Link from 'next/link'
import { Fragment, useCallback, useEffect, useRef, useState } from 'react'
import { Frame } from './Frame'
import { JobBar } from './JobBar'
import css from './Lesson.module.css'
import { Own } from './Own'
import { Predict } from './Predict'
import { Strip } from './Strip'
import { Watch } from './Watch'

/** The editor is half of the code of this page, and most lessons begin with something else. */
const load = () => import('./Write').then((m) => m.Write)
const Write = dynamic(load)

const hashStep = () => Number(window.location.hash.slice(1)) - 1

interface Props {
  lesson: Lesson
  next: Outline | null
  /** What it takes for granted. */
  before: Named[]
  /** What somebody can write once they have done it. */
  problems: Listed[]
}

/** A lesson, one screen at a time. */
export function Player({ lesson, next, before, problems }: Props) {
  const { ready, failed, retry } = useEngine()
  const { lessons } = useSaved()
  const saved = lessons[lesson.id]
  const [at, setAt] = useState(0)
  const [moved, setMoved] = useState(false)
  const [tripped, setTripped] = useState<Idea[]>([])
  const total = lesson.step.length

  // Carry on where somebody left off, or at the step a link names.
  useEffect(() => {
    const named = hashStep()
    const mine = saved && !saved.done ? saved.at : 0
    setAt(named >= 0 && named <= total ? named : mine)
    const back = () => setAt(Math.max(0, Math.min(total, hashStep())))
    window.addEventListener('popstate', back)
    return () => window.removeEventListener('popstate', back)
    // Only when the lesson opens. After that the reader is in charge.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lesson.id, total])

  // So that it is there before anybody gets to it.
  useEffect(() => {
    if (ready) void load()
  }, [ready])

  const goTo = useCallback(
    (to: number) => {
      setMoved(true)
      setAt(to)
      window.history.pushState(null, '', `#${to + 1}`)
      save((old) => {
        const was = old.lessons[lesson.id]
        const far = Math.max(was?.far ?? 0, to)
        return { lessons: { ...old.lessons, [lesson.id]: { at: to, far, done: was?.done || to >= total } } }
      })
    },
    [lesson.id, total],
  )
  const done = useCallback(() => goTo(at + 1), [goTo, at])
  const caught = (idea: Idea) => setTripped((t) => (t.some((i) => i.id === idea.id) ? t : [...t, idea]))

  const far = Math.max(saved?.far ?? 0, at)
  const step = lesson.step[at]
  const shared = { lang: lesson.lang, ready, focus: moved }

  return (
    <>
      <Strip
        back={{ href: '/learn/', name: 'All lessons' }}
        title={lesson.title}
        label="Steps of this lesson"
        segments={lesson.step.map((s, i) => ({
          name: s.title,
          state: i === at ? 'now' : i <= far ? 'past' : 'next',
          open: i <= far && i !== at ? () => goTo(i) : undefined,
        }))}
      />
      <main id="main">
        {at === 0 && <Before lessons={before.filter((l) => !lessons[l.id]?.done)} />}
        {failed ? (
          <Frame
            title="The machine did not start"
            text="Its file did not arrive. Check your connection. Nothing you have done is lost."
            lang="c"
            focus={false}
            bar={<JobBar mood="bad" job="Without the machine the lesson cannot go on." action="Try again" act={retry} />}
          />
        ) : step ? (
          <OneStep key={at} lesson={lesson} at={at} step={step} shared={shared} done={done} caught={caught} />
        ) : (
          <End lesson={lesson} next={next} problems={problems} tripped={tripped} focus={moved} />
        )}
      </main>
    </>
  )
}

/** For somebody who jumped into the middle of things. */
function Before({ lessons }: { lessons: Named[] }) {
  if (lessons.length === 0) return null
  return (
    <p className={css.before}>
      This builds on{' '}
      {lessons.map((l, i) => (
        <Fragment key={l.id}>
          {i > 0 && (i === lessons.length - 1 ? ' and ' : ', ')}
          <Link href={`/learn/${l.id}/`}>{l.title}</Link>
        </Fragment>
      ))}
      . Go there first if something here looks new.
    </p>
  )
}

function OneStep({
  lesson,
  at,
  step,
  shared,
  done,
  caught,
}: {
  lesson: Lesson
  at: number
  step: Step
  shared: { lang: Lesson['lang']; ready: boolean; focus: boolean }
  done: () => void
  caught: (idea: Idea) => void
}) {
  const slot = (i: number) => `${lesson.id}/${i}`
  const program = 'program' in step && step.program ? (lesson.programs[step.program] ?? '') : ''
  const watch = step.kind === 'watch' ? step : null
  const run = useRun(shared.ready, program, lesson.lang, watch?.inputs, watch?.millis ?? 0)

  switch (step.kind) {
    case 'read':
      return <Read step={step} program={program} run={run} shared={shared} done={done} />
    case 'predict':
      return (
        <Predict
          {...shared}
          title={step.title}
          text={step.text}
          source={program}
          run={run}
          q={step.question}
          seed={at + lesson.id.length * 7}
          note={step.note}
          onward="Continue"
          done={({ idea }) => {
            if (idea) caught(idea)
            done()
          }}
        />
      )
    case 'watch':
      return <Watch step={step} source={program} lang={lesson.lang} run={run} focus={shared.focus} done={done} />
    case 'write':
      return <Write {...shared} slot={slot(at)} step={step} done={done} />
    case 'own': {
      const from = lesson.step.findLastIndex((s, i) => i < at && s.kind === 'write')
      const task = lesson.step[from]
      return task?.kind === 'write' ? (
        <Own {...shared} step={step} task={{ slot: slot(from), ...task }} caught={caught} done={done} />
      ) : null
    }
  }
}

function Read({
  step,
  program,
  run,
  shared,
  done,
}: {
  step: Extract<Step, { kind: 'read' }>
  program: string
  run: ReturnType<typeof useRun>
  shared: { lang: Lesson['lang']; focus: boolean }
  done: () => void
}) {
  const { machine, wire } = run
  const at = machine && step.at ? machine.find(step.at.line, step.at.time) : undefined
  return (
    <Frame
      title={step.title}
      text={step.text}
      lang={shared.lang}
      focus={shared.focus}
      act={
        program && (
          <>
            <Code
              source={program}
              lang={shared.lang}
              scopes={machine?.overview.scopes}
              wire={wire}
              now={at !== undefined ? step.at?.line : undefined}
              label="The program"
            />
            {machine && at !== undefined && <Moment machine={machine} step={at} wire={wire} panel={step.panel} />}
          </>
        )
      }
      bar={<JobBar job={program ? 'Read this next to the program, then go on.' : 'Read this, then go on.'} action="Continue" act={done} />}
    />
  )
}

function End({
  lesson,
  next,
  problems,
  tripped,
  focus,
}: Pick<Props, 'lesson' | 'next' | 'problems'> & { tripped: Idea[]; focus: boolean }) {
  const { solved } = useSaved()
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    if (!focus) return
    window.scrollTo(0, 0)
    heading.current?.focus({ preventScroll: true })
  }, [focus])
  return (
    <div className={`page ${css.end}`}>
      <h2 ref={heading} tabIndex={-1}>
        You can now <Inline text={lesson.can} />
      </h2>
      <p className={css.terms}>
        In textbooks: <Inline text={lesson.terms.join(', ')} />.
      </p>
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
          <p>
            These come back in <Link href="/practice/">Practice</Link>, in other programs, until you no longer fall for them.
          </p>
        </section>
      )}
      <p>
        {next ? (
          <Link className="key" href={`/learn/${next.id}/`}>
            Next: {next.title}
          </Link>
        ) : (
          <Link className="key" href="/practice/">
            That was the last lesson. Go and practise
          </Link>
        )}
      </p>
      {problems.length > 0 && (
        <section className="flow">
          <h3>What you can write now</h3>
          <ul className={css.write}>
            {problems.map((p) => (
              <li key={p.id} data-done={solved[p.id] ? true : undefined}>
                <Link href={`/practice/${p.id}/`}>{p.title}</Link>
                <span>{solved[p.id] ? 'solved' : LEVELS[p.level]}</span>
              </li>
            ))}
          </ul>
        </section>
      )}
      {lesson.source.length > 0 && (
        <section className="flow">
          <h3>Where the facts in this lesson come from</h3>
          <ul className={css.sources}>
            {lesson.source.map((s) => (
              <li key={s.url}>
                {s.fact} <a href={s.url}>{s.from}</a>
              </li>
            ))}
          </ul>
        </section>
      )}
    </div>
  )
}

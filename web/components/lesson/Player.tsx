'use client'

import { Code } from '@/components/Code'
import { Inline } from '@/components/Rich'
import { Says } from '@/components/Says'
import { Moment } from '@/components/Views'
import type { Lesson, Outline, Step } from '@/lib/course'
import type { Idea } from '@/lib/engine'
import { save, useSaved } from '@/lib/progress'
import { useEngine, useRun } from '@/lib/useMachine'
import Link from 'next/link'
import { useCallback, useEffect, useRef, useState } from 'react'
import { Frame } from './Frame'
import { JobBar } from './JobBar'
import css from './Lesson.module.css'
import { Own } from './Own'
import { Predict } from './Predict'
import { Strip } from './Strip'
import { Watch } from './Watch'
import { Write } from './Write'

const hashStep = () => Number(window.location.hash.slice(1)) - 1

/** A lesson, one screen at a time. */
export function Player({ lesson, next }: { lesson: Lesson; next: Outline | null }) {
  const { ready, failed, retry } = useEngine()
  const saved = useSaved().lessons[lesson.id]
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
        {failed ? (
          <Frame
            title="The machine did not start"
            text="It is a file of about one megabyte, and it did not arrive. Check your connection. Nothing you have done is lost."
            lang="c"
            focus={false}
            bar={<JobBar mood="bad" job="Without the machine the lesson cannot go on." action="Try again" act={retry} />}
          />
        ) : step ? (
          <OneStep key={at} lesson={lesson} at={at} step={step} shared={shared} done={done} caught={caught} />
        ) : (
          <End lesson={lesson} next={next} tripped={tripped} focus={moved} />
        )}
      </main>
    </>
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

function End({ lesson, next, tripped, focus }: { lesson: Lesson; next: Outline | null; tripped: Idea[]; focus: boolean }) {
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    if (!focus) return
    window.scrollTo(0, 0)
    heading.current?.focus({ preventScroll: true })
  }, [focus])
  return (
    <div className={`page ${css.end}`}>
      <h2 ref={heading} tabIndex={-1}>
        You can now {lesson.can}
      </h2>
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

'use client'

import { Board, Signals, usePicture } from '@/components/Board'
import { Editor } from '@/components/Editor'
import { noted } from '@/components/Findings'
import { Icon } from '@/components/Icon'
import { LiveBoard } from '@/components/LiveBoard'
import { Rich } from '@/components/Rich'
import { Wanted } from '@/components/Screen'
import { Moment, Timeline } from '@/components/Views'
import type { Named, Step } from '@/lib/course'
import { type Check, grade, type Inputs, type Lang, type Report } from '@/lib/engine'
import { save, useSaved } from '@/lib/progress'
import { useRun } from '@/lib/useMachine'
import Link from 'next/link'
import { useEffect, useState } from 'react'
import { Frame } from './Frame'
import { JobBar } from './JobBar'
import css from './Lesson.module.css'
import { useClock } from '@/lib/useClock'
import { usePlay } from '@/lib/usePlay'
import { useWhenReady } from '@/lib/useWhenReady'

interface Props {
  /** Where the code is kept between visits. */
  slot: string
  step: Extract<Step, { kind: 'write' }>
  lang: Lang
  ready: boolean
  focus: boolean
  /** Where to read about it, for a task that has no lesson around it. */
  lesson?: Named
  done: () => void
}

/** A program to change until it passes its checks. */
export function Write({ slot, step: s, lang, ready, focus, lesson, done }: Props) {
  const kept = useSaved().code[slot]
  const source = kept ?? s.start
  const [report, setReport] = useState<Report | null>(null)
  const [tried, setTried] = useState(0)
  const [hints, setHints] = useState(0)
  const [solution, setSolution] = useState(false)
  const [watching, setWatching] = useState<Inputs | null>(null)

  const change = (text: string) => {
    save((old) => ({ code: { ...old.code, [slot]: text } }))
    setReport(null)
    setWatching(null)
  }
  const [check, waiting] = useWhenReady(ready, () => {
    setWatching(null)
    setTried(tried + 1)
    setReport(grade(source, s.exercise))
  })

  const passed = report?.passed === true
  const good = report?.results.filter((r) => r.passed).length ?? 0
  const failed = report?.results.find((r) => !r.passed)
  const more = hints < s.hints.length
  const help = passed
    ? undefined
    : more
      ? { name: hints === 0 ? 'Give me a hint' : 'Another hint', act: () => setHints(hints + 1) }
      : !solution && s.hints.length > 0 && tried > 0
        ? { name: 'Show me a solution', act: () => setSolution(true) }
        : undefined

  const bar = waiting ? (
    <JobBar job="Starting the machine." action="Run the checks" act={check} other={help} waiting />
  ) : passed ? (
    <JobBar mood="good" job="All checks pass." action="Continue" act={done} />
  ) : report?.problem ? (
    <JobBar
      mood="bad"
      job={`Line ${report.problem.line} does not make sense to the compiler yet.`}
      action="Run the checks"
      act={check}
      other={help}
    />
  ) : report && failed ? (
    <JobBar
      mood="bad"
      job={`${good} of ${report.results.length} checks pass. Look at the first one that does not.`}
      action="Run the checks"
      act={check}
      other={help}
    />
  ) : (
    <JobBar job="Change the program until every check passes." action="Run the checks" act={check} other={help} />
  )

  return (
    <Frame
      title={s.title}
      text={s.text}
      given={
        lesson && (
          <p>
            The lesson about this: <Link href={`/learn/${lesson.id}/`}>{lesson.title}</Link>
          </p>
        )
      }
      lang={lang}
      focus={focus}
      bar={bar}
      actFirst
      act={
        <>
          <Editor
            value={source}
            change={change}
            lang={lang}
            label="Your program"
            problem={report?.problem}
            notes={report?.warnings}
            send={check}
          />
          {source !== s.start && (
            <div>
              <button type="button" className="quiet" onClick={() => change(s.start)}>
                Start over with the first version
              </button>
            </div>
          )}
          {passed && /\b(LEDS|SCREEN)\b/.test(source) && (
            <>
              <p>It works. Now try it yourself.</p>
              <LiveBoard source={source} lang={lang} inputs={s.exercise.inputs} />
            </>
          )}
          {watching && <Replay source={source} lang={lang} inputs={watching} millis={s.exercise.millis ?? 0} checks={s.exercise.checks} />}
        </>
      }
      read={
        <>
          <Checks checks={s.exercise.checks} report={report} watch={setWatching} />
          {report?.warnings && <p>{noted(report.warnings)}</p>}
          {passed && s.note && (
            <div className={`${css.passed} prose`}>
              <Rich text={s.note} lang={lang} />
            </div>
          )}
          {hints > 0 && !passed && (
            <ol className={css.hints} aria-label="Hints" aria-live="polite">
              {s.hints.slice(0, hints).map((h) => (
                <li key={h}>
                  <Rich text={h} lang={lang} />
                </li>
              ))}
            </ol>
          )}
          {solution && !passed && (
            <div className="prose">
              <p>One way to do it. Type it in rather than copying it, and stop at the line you would not have written.</p>
              <Rich text={`\`\`\`\n${s.solution}\`\`\``} lang={lang} />
            </div>
          )}
        </>
      }
    />
  )
}

/** What a program has to do, and how far it is. */
export function Checks({ checks, report, watch }: { checks: Check[]; report: Report | null; watch?: (inputs: Inputs) => void }) {
  return (
    <ul className={css.checks} aria-label="Checks">
      {checks.map((c, i) => {
        const r = report?.results[i]
        const run = r?.open
        return (
          <li key={c.name} className={r ? (r.passed ? css.ok : css.no) : undefined}>
            {r ? (
              <Icon name={r.passed ? 'check' : 'cross'} title={r.passed ? 'passes' : 'does not pass'} />
            ) : (
              <span className={css.empty} />
            )}
            <div>
              <span>{c.name}</span>
              {c.rows && <Wanted rows={c.rows} />}
              {r && !r.passed && (
                <>
                  <p>{r.detail}</p>
                  {run && watch && (
                    <button type="button" className="quiet" onClick={() => watch(run)}>
                      Show me this run
                    </button>
                  )}
                </>
              )}
            </div>
          </li>
        )
      })}
    </ul>
  )
}

/** The run in which a check did not pass, to look at. */
function Replay({ source, lang, inputs, millis, checks }: { source: string; lang: Lang; inputs: Inputs; millis: number; checks: Check[] }) {
  const { machine, wire } = useRun(true, source, lang, inputs, millis)
  const total = machine?.overview.micros ?? 0
  const board = machine?.overview.board === true && total > 5000
  const { step, go } = usePlay(0)
  const { at, start, running } = useClock(total)
  const picture = usePicture(machine, at)
  useEffect(() => {
    if (board) start()
  }, [board, start])
  if (!machine) return null
  if (board) {
    const events = inputs.events ?? []
    const moments = checks.flatMap((c) => c.at?.map(([ms]) => ms) ?? c.ms ?? [])
    const signals = machine.overview.pins.length + machine.overview.levels.length + events.length > 0
    return (
      <>
        <Board pins={machine.overview.pins} events={events} at={at} picture={picture} />
        {signals && <Signals overview={machine.overview} events={events} at={at} total={total} checks={moments} />}
        {signals && moments.length > 0 && <p>The dashed lines are the moments at which the checks look.</p>}
        <div>
          <button type="button" className="key small second" onClick={start} disabled={running}>
            Run it again
          </button>
        </div>
      </>
    )
  }
  return (
    <>
      <Timeline machine={machine} step={step} go={go} wire={wire} />
      <Moment machine={machine} step={step} wire={wire} />
    </>
  )
}

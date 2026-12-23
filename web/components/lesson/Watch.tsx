'use client'

import { Board, Signals, usePicture } from '@/components/Board'
import { Code } from '@/components/Code'
import { Rich } from '@/components/Rich'
import { Moment, Timeline } from '@/components/Views'
import type { Step } from '@/lib/course'
import type { Lang } from '@/lib/engine'
import type { Run } from '@/lib/useMachine'
import { useEffect, useState } from 'react'
import css from './Lesson.module.css'
import { Frame } from './Frame'
import { JobBar } from './JobBar'
import { useClock } from '@/lib/useClock'
import { usePlay } from '@/lib/usePlay'

interface Props {
  step: Extract<Step, { kind: 'watch' }>
  source: string
  lang: Lang
  run: Run
  focus: boolean
  done: () => void
}

const where = (line: number) => (line === 0 ? 'to the end' : `to line ${line}`)
const jobOf = ({ eye, until }: Props['step']) =>
  eye === 'lines'
    ? `Run the program ${where(until.line)}. Press Step to do it line by line.`
    : `Run the program and keep an eye on the ${eye}.`

/** A run to look at, from one place to another. Reaching the other place is the job. */
export function Watch(props: Props) {
  const { machine } = props.run
  const [asked, setAsked] = useState(false)
  if (!machine) {
    const { step, source, lang, focus } = props
    return (
      <Frame
        title={step.title}
        text={step.text}
        lang={lang}
        focus={focus}
        read={<Code source={source} lang={lang} label="The program" />}
        act={<div />}
        bar={
          <JobBar
            job={asked ? 'Starting the machine.' : jobOf(step)}
            action={step.eye === 'lines' ? `Run ${where(step.until.line)}` : 'Run it'}
            act={() => setAsked(true)}
            waiting={asked}
          />
        }
      />
    )
  }
  return props.step.eye === 'lines' ? <InSteps {...props} asked={asked} /> : <OnBoard {...props} asked={asked} />
}

/** Somebody pressed the button before the machine was there. */
interface Asked {
  asked: boolean
}

function InSteps({ step: s, source, lang, run, focus, done, asked }: Props & Asked) {
  const machine = run.machine
  const first = machine && s.from ? machine.find(s.from.line, s.from.time) : 0
  const last = machine ? machine.find(s.until.line, s.until.time) : 0
  const { step, go, playTo, running } = usePlay(first)
  const picture = usePicture(machine, machine?.state(step).micros ?? 0)
  const [seen, setSeen] = useState(false)
  useEffect(() => {
    if (step >= last) setSeen(true)
  }, [step, last])
  useEffect(() => {
    if (asked) playTo(last)
    // Once, for the press that came too early.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])
  if (!machine) return null

  return (
    <Frame
      title={s.title}
      text={s.text}
      lang={lang}
      focus={focus}
      notice={seen && <Rich text={s.notice} />}
      read={
        <Code
          source={source}
          lang={lang}
          scopes={machine.overview.scopes}
          wire={run.wire}
          now={machine.state(step).line}
          label="The program"
        />
      }
      act={
        <>
          {machine.overview.board && (
            <Board pins={machine.overview.pins} events={s.inputs.events ?? []} at={machine.state(step).micros} picture={picture} />
          )}
          <div className={css.picture}>
            <Timeline machine={machine} step={step} go={go} wire={run.wire} first={first} last={last} />
          </div>
          <Moment machine={machine} step={step} wire={run.wire} panel={s.panel} />
        </>
      }
      bar={
        seen ? (
          <JobBar job="Read what happened, then go on." action="Continue" act={done} />
        ) : (
          <JobBar
            job={jobOf(s)}
            action={running ? 'Skip ahead' : `Run ${where(s.until.line)}`}
            act={() => (running ? go(last) : playTo(last))}
          />
        )
      }
    />
  )
}

function OnBoard({ step: s, source, lang, run, focus, done, asked }: Props & Asked) {
  const machine = run.machine
  const total = machine?.overview.micros ?? 0
  const { at, start, finish, running } = useClock(total)
  const picture = usePicture(machine, at)
  const [seen, setSeen] = useState(false)
  useEffect(() => {
    if (at >= total) setSeen(true)
  }, [at, total])
  useEffect(() => {
    if (asked) start()
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])
  if (!machine) return null
  const events = s.inputs.events ?? []
  return (
    <Frame
      title={s.title}
      text={s.text}
      lang={lang}
      focus={focus}
      notice={
        seen && (
          <>
            {machine.overview.output && (
              <p>
                It printed <samp className={css.printed}>{machine.overview.output.trim()}</samp>
              </p>
            )}
            <Rich text={s.notice} />
          </>
        )
      }
      read={<Code source={source} lang={lang} scopes={machine.overview.scopes} wire={run.wire} label="The program" />}
      act={
        <>
          <Board pins={machine.overview.pins} events={events} at={at} picture={picture} />
          {machine.overview.pins.length + machine.overview.levels.length + events.length > 0 && (
            <Signals overview={machine.overview} events={events} at={at} total={total} />
          )}
        </>
      }
      bar={
        seen ? (
          <JobBar job="Read what happened, then go on." action="Continue" act={done} other={{ name: 'Run it again', act: start }} />
        ) : (
          <JobBar job={jobOf(s)} action={running ? 'Skip ahead' : 'Run it'} act={running ? finish : start} />
        )
      }
    />
  )
}

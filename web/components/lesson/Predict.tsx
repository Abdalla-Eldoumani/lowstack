'use client'

import { Ask, Explain } from '@/components/Ask'
import { Code } from '@/components/Code'
import { Moment, Timeline } from '@/components/Views'
import { toAnswer } from '@/lib/bring'
import { type Lang, mark, type Question, type Verdict } from '@/lib/engine'
import { score } from '@/lib/progress'
import type { Run } from '@/lib/useMachine'
import { useEffect, useRef, useState } from 'react'
import { Frame } from './Frame'
import { JobBar } from './JobBar'
import css from './Lesson.module.css'
import { still, usePlay } from '@/lib/usePlay'
import { useWhenReady } from '@/lib/useWhenReady'

interface Props {
  title: string
  text?: string
  given?: React.ReactNode
  source: string
  lang: Lang
  run: Run
  ready: boolean
  q: Question
  seed: number
  note?: string
  focus: boolean
  /** What comes after this question. */
  onward: string
  done: (verdict: Verdict) => void
}

const JOBS: Record<Question['form'], string> = {
  text: 'Read the program and write down what it prints.',
  number: 'Work out the number and write it down.',
  choice: 'Pick the answer you believe. A guess is fine, and better than skipping.',
  line: 'Press the line in the program, or type its number.',
}

/** On one line, and a short answer is not torn apart at the end of it. */
const plain = (answer: string) => {
  const line = answer.replaceAll('\n', ' ')
  return line.length < 20 ? line.replaceAll(' ', '\u00a0') : line
}

/** A question whose answer comes from running the program. The run is shown once there is an answer. */
export function Predict({ title, text, given: input, source, lang, run, ready, q, seed, note, focus, onward, done }: Props) {
  const [given, setGiven] = useState('')
  const [verdict, setVerdict] = useState<Verdict | null>(null)
  const [nudge, setNudge] = useState(false)
  const [shown, setShown] = useState(false)
  const { step, go, playTo, running } = usePlay(q.step)
  const picture = useRef<HTMLDivElement>(null)
  const { machine, wire } = run

  const [check, waiting] = useWhenReady(ready || !given.trim(), () => {
    if (!given.trim()) {
      setNudge(true)
      return toAnswer()
    }
    const v = mark(q, given)
    setVerdict(v)
    score(
      v.right,
      v.idea?.id,
      q.wrong.flatMap((w) => (w.idea ? [w.idea] : [])),
    )
  })
  const showWhy = () => {
    setShown(true)
    playTo(q.shows)
  }
  // The picture is below the program, so bring it into view when it is about to move.
  useEffect(() => {
    if (shown) picture.current?.scrollIntoView({ behavior: still() ? 'auto' : 'smooth', block: 'nearest' })
  }, [shown])

  const open = verdict !== null || !q.blind
  const bar = !verdict ? (
    <JobBar
      job={waiting ? 'Starting the machine.' : nudge && !given.trim() ? 'Write or pick an answer first. A guess is fine.' : JOBS[q.form]}
      action="Check my answer"
      act={check}
      waiting={waiting}
    />
  ) : verdict.right ? (
    <JobBar
      mood="good"
      job="Right."
      action={onward}
      act={() => done(verdict)}
      other={shown ? undefined : { name: 'Watch it happen', act: showWhy }}
    />
  ) : (
    <JobBar
      mood="bad"
      job={`Not this time. The machine says ${plain(q.answer)}.`}
      action={running ? 'Skip ahead' : shown ? onward : 'Show me why'}
      act={running ? () => go(q.shows) : shown ? () => done(verdict) : showWhy}
    />
  )

  const pick =
    q.form === 'line'
      ? {
          chosen: Number(/\d+/.exec(given)?.[0] ?? 0) || null,
          choose: (line: number) => !verdict && setGiven(String(line)),
          right: verdict ? Number(/\d+/.exec(q.answer)?.[0] ?? 0) : undefined,
          name: 'answer',
        }
      : undefined

  return (
    <Frame
      title={title}
      text={text}
      given={input}
      lang={lang}
      focus={focus}
      read={
        <Code
          source={source}
          lang={lang}
          scopes={machine?.overview.scopes}
          wire={wire}
          now={open ? machine?.state(step).line : q.line}
          pick={pick}
          label="The program"
        />
      }
      act={
        <>
          <Ask q={q} seed={seed} given={given} give={setGiven} send={check} verdict={verdict} />
          {verdict && <Explain q={q} verdict={verdict} note={note} />}
          {machine && open && (
            <>
              <div ref={picture} className={css.picture}>
                <Timeline machine={machine} step={step} go={go} wire={wire} still={!verdict} />
              </div>
              <Moment machine={machine} step={step} wire={wire} />
            </>
          )}
        </>
      }
      bar={bar}
    />
  )
}

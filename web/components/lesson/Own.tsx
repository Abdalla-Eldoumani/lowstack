'use client'

import { Given } from '@/components/Given'
import type { Step } from '@/lib/course'
import type { Exercise, Idea, Lang } from '@/lib/engine'
import { useSaved } from '@/lib/progress'
import { useRun } from '@/lib/useMachine'
import { useEffect, useMemo, useState } from 'react'
import { Frame } from './Frame'
import { JobBar } from './JobBar'
import { Predict } from './Predict'

interface Props {
  step: Extract<Step, { kind: 'own' }>
  /** The task before this one, and where its code is kept. */
  task: { slot: string; start: string; solution: string; exercise: Exercise }
  lang: Lang
  ready: boolean
  focus: boolean
  /** Go straight on if there is nothing in the program to ask about. */
  skip?: boolean
  caught: (idea: Idea) => void
  done: () => void
}

/** Questions about the program somebody has just written. The same code gets the same questions. */
export function Own({ step: s, task, lang, ready, focus, skip, caught, done }: Props) {
  const source = useSaved().code[task.slot] ?? task.solution
  const [now, setNow] = useState(0)
  const run = useRun(ready, source, lang, task.exercise.inputs, task.exercise.millis ?? 0)
  const seed = useMemo(() => [...source].reduce((h, c) => (h * 31 + c.charCodeAt(0)) >>> 0, 7), [source])
  const questions = useMemo(() => run.machine?.quiz(seed, s.count) ?? [], [run.machine, seed, s.count])
  const q = questions[now]
  const nothing = skip === true && run.machine !== null && questions.length === 0
  useEffect(() => {
    if (nothing) done()
    // Once. What `done` does has nothing to do with it.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [nothing])

  if (nothing) return null
  if (!q) {
    return (
      <Frame
        title={s.title}
        text={ready ? 'There is nothing in this program that is worth asking about. That can happen with very short ones.' : s.text}
        lang={lang}
        focus={focus}
        bar={
          <JobBar
            job={ready ? 'Go on to the next step.' : 'Starting the machine.'}
            action="Continue"
            act={() => ready && done()}
            waiting={!ready}
          />
        }
      />
    )
  }
  const last = now + 1 >= questions.length
  return (
    <Predict
      key={now}
      title={s.title}
      text={now === 0 ? s.text : `Question ${now + 1} of ${questions.length}.`}
      given={<Given call={run.machine?.overview.call} stdin={task.exercise.inputs?.stdin} />}
      source={source}
      lang={lang}
      run={run}
      ready={ready}
      q={q}
      seed={seed + now}
      focus={focus || now > 0}
      onward={last ? 'Continue' : 'Next question'}
      done={({ idea }) => {
        if (idea) caught(idea)
        if (last) done()
        else setNow(now + 1)
      }}
    />
  )
}

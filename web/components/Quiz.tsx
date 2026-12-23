'use client'

import { mark, type Machine, type Verdict } from '@/lib/engine'
import { score } from '@/lib/progress'
import { useEffect, useMemo, useState } from 'react'
import { Ask, Explain } from './Ask'
import css from './Quiz.module.css'

/** Questions about whatever program is on the bench, one after the other. */
export function Quiz({
  machine,
  seed,
  look,
  cover,
}: {
  machine: Machine
  seed: number
  look: (step: number) => void
  /** The pictures give most answers away, so they are covered while a question is open. */
  cover: (on: boolean) => void
}) {
  const questions = useMemo(() => machine.quiz(seed, 3), [machine, seed])
  const [at, setAt] = useState(0)
  const [given, setGiven] = useState('')
  const [verdict, setVerdict] = useState<Verdict | null>(null)
  const q = questions[at]
  const open = q !== undefined && verdict === null
  useEffect(() => {
    cover(open)
    return () => cover(false)
  }, [open, cover])
  if (!q) return <p>{at === 0 ? 'There is nothing in this program that is worth asking about.' : 'That was the last question.'}</p>

  const check = () => {
    if (!given.trim()) return
    const v = mark(q, given)
    setVerdict(v)
    score(
      v.right,
      v.idea?.id,
      q.wrong.flatMap((w) => (w.idea ? [w.idea] : [])),
    )
    look(q.shows)
  }
  const next = () => {
    setAt(at + 1)
    setGiven('')
    setVerdict(null)
  }
  return (
    <div className={css.quiz}>
      <p className={css.count}>
        Question {at + 1} of {questions.length}
      </p>
      <Ask key={at} q={q} seed={seed + at} given={given} give={setGiven} send={check} verdict={verdict} />
      <div role="status">
        {verdict && (
          <>
            <p className={css.said}>{verdict.right ? 'Right.' : `Not this time. The machine says ${q.answer}.`}</p>
            <Explain q={q} verdict={verdict} />
          </>
        )}
      </div>
      <div>
        {verdict ? (
          <button type="button" className="key small" onClick={next}>
            {at + 1 < questions.length ? 'Next question' : 'Done'}
          </button>
        ) : (
          <button type="button" className="key small" onClick={check}>
            Check my answer
          </button>
        )}
      </div>
    </div>
  )
}

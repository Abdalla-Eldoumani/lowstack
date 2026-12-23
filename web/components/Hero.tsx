'use client'

import { toAnswer } from '@/lib/bring'
import { mark, type Verdict } from '@/lib/engine'
import { score } from '@/lib/progress'
import { useEngine, useRun } from '@/lib/useMachine'
import { usePlay } from '@/lib/usePlay'
import { useWhenReady } from '@/lib/useWhenReady'
import Link from 'next/link'
import { useMemo, useState } from 'react'
import { Code } from './Code'
import css from './Hero.module.css'
import { Icon } from './Icon'
import { Inline } from './Rich'
import { Says } from './Says'
import { Wires } from './Wires'

const PROGRAM = `#include <stdio.h>

void swap(int a, int b) {
    int t = a;
    a = b;
    b = t;
}

int main(void) {
    int x = 3;
    int y = 5;
    swap(x, y);
    printf("%d %d\\n", x, y);
    return 0;
}
`
const CALL = 12
const PRINT = 13

/** The whole product in one question: say what happens, then see it happen. */
export function Hero() {
  const { ready, failed } = useEngine()
  const { machine, wire } = useRun(ready, PROGRAM, 'c')
  const start = machine?.find(CALL) ?? 0
  const q = useMemo(() => machine?.ask({ kind: 'prints', line: PRINT }) ?? null, [machine])
  const [given, setGiven] = useState('')
  const [empty, setEmpty] = useState(false)
  const [verdict, setVerdict] = useState<Verdict | null>(null)
  const { step: played, go, playTo } = usePlay(0)
  const step = verdict ? Math.max(played, start) : start

  const [check] = useWhenReady(ready, () => {
    if (!q || !machine) return
    if (!given.trim()) {
      setEmpty(true)
      return toAnswer()
    }
    const v = mark(q, given)
    setVerdict(v)
    score(v.right, v.idea?.id, [])
    go(start)
    playTo(machine.overview.steps)
  })

  return (
    <div className={`page ${css.hero}`}>
      <h1>What does this program print?</h1>
      <div className={css.two}>
        <Code
          source={PROGRAM}
          lang="c"
          scopes={machine?.overview.scopes}
          wire={wire}
          now={verdict ? machine?.state(step).line : PRINT}
          label="The program"
        />
        <div className={css.side}>
          {verdict && q ? (
            <div className={css.said} role="status">
              <p className={verdict.right ? css.right : css.wrong}>
                <Icon name={verdict.right ? 'check' : 'cross'} size={30} />
                {verdict.right ? 'Right, it prints 3 5.' : 'Not this time. It prints 3 5.'}
              </p>
              {verdict.idea ? (
                <>
                  <p>Your answer is what you get if this were true:</p>
                  <Says idea={verdict.idea} />
                  <p>
                    <Inline text={verdict.idea.truth} />
                  </p>
                </>
              ) : (
                <p>
                  Follow the wires. The values cross inside <code>swap</code>, in its own variables. <code>x</code> and <code>y</code> run
                  straight on, and nobody has touched them.
                </p>
              )}
              <p className={css.keys}>
                <Link className="key" href="/learn/">
                  Start with the first lesson
                </Link>
                <Link href="/teach/">I teach a course</Link>
              </p>
            </div>
          ) : (
            <>
              <form
                className={css.form}
                data-ask
                onSubmit={(e) => {
                  e.preventDefault()
                  check()
                }}
              >
                <label htmlFor="hero">Line 13 prints</label>
                <div>
                  <input
                    id="hero"
                    className="field machine"
                    value={given}
                    onChange={(e) => setGiven(e.target.value)}
                    autoComplete="off"
                    autoCapitalize="off"
                    spellCheck={false}
                    placeholder="two numbers"
                    aria-describedby="hero-note"
                  />
                  <button type="submit" className="key" aria-disabled={!ready}>
                    Check
                  </button>
                </div>
                <p id="hero-note" role="status">
                  {failed
                    ? 'The machine did not load. Reload the page to try again.'
                    : empty && !given.trim()
                      ? 'Write something first. A guess is fine.'
                      : ''}
                </p>
              </form>
              <p className={css.what}>
                Lowstack is a place to learn what C and assembly do to a machine. You say what a program will do, then you watch it do it,
                one value at a time. It runs in your browser and costs nothing to try.
              </p>
            </>
          )}
        </div>
      </div>
      <div className={css.wires}>
        {machine && (
          <Wires
            machine={machine}
            step={step}
            go={verdict ? go : undefined}
            wire={wire}
            wait={verdict ? undefined : 'swap is about to be called. The rest of the run is drawn when you have answered.'}
          />
        )}
      </div>
    </div>
  )
}

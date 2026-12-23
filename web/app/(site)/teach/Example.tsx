'use client'

import { Code } from '@/components/Code'
import { Inline } from '@/components/Rich'
import { useEngine, useRun } from '@/lib/useMachine'
import { useMemo, useState } from 'react'
import css from './teach.module.css'

const PROGRAM = `#include <stdio.h>
#include <stdlib.h>

int *squares(int n) {
    int *a = malloc(n * sizeof(int));
    for (int i = 0; i < n; i++) {
        a[i] = i * i;
    }
    return a;
}

int main(void) {
    int n = 4;
    int *s = squares(n);
    int *last = s + n - 1;
    int sum = 0;
    while (s <= last) {
        sum += *s;
        s++;
    }
    printf("%d\\n", sum);
    free(last - n + 1);
    return 0;
}
`

/** A student's program and three questions that were made from it a moment ago. */
export function Example() {
  const { ready } = useEngine()
  const { machine, wire } = useRun(ready, PROGRAM, 'c')
  const [seed, setSeed] = useState(3)
  const questions = useMemo(() => machine?.quiz(seed, 3) ?? [], [machine, seed])
  return (
    <div className={css.example}>
      <Code source={PROGRAM} lang="c" scopes={machine?.overview.scopes} wire={wire} label="A program somebody handed in" />
      <div className={css.questions} aria-live="polite">
        <p>Three questions, made just now from this program:</p>
        <ol>
          {questions.map((q) => (
            <li key={`${seed}${q.prompt}`}>
              <p>
                <Inline text={q.prompt} />
              </p>
              <details>
                <summary>Show the answer</summary>
                <p>
                  <samp>{q.answer}</samp>
                </p>
                <p>
                  <Inline text={q.why} />
                </p>
              </details>
            </li>
          ))}
        </ol>
        <div>
          <button type="button" className="key second small" onClick={() => setSeed(seed + 1)} disabled={!machine}>
            Ask three others
          </button>
        </div>
      </div>
    </div>
  )
}

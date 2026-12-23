'use client'

import type { Question, Verdict } from '@/lib/engine'
import { options } from '@/lib/engine'
import { useId, useMemo } from 'react'
import css from './Ask.module.css'
import { Icon } from './Icon'
import { Inline } from './Rich'

interface Props {
  q: Pick<Question, 'form' | 'prompt'> & Partial<Question>
  seed: number
  /** The choices, when a server holds the answers. */
  choices?: string[]
  given: string
  give: (answer: string) => void
  /** Enter in a field does the same as the button at the bottom. */
  send: () => void
  verdict: Verdict | null
}

/** One question. The code it is about stands next to it, and the button that checks it is at the bottom. */
export function Ask({ q, seed, choices: offered, given, give, send, verdict }: Props) {
  const id = useId()
  const choices = useMemo(() => offered ?? (q.form === 'choice' ? options(q as Question, seed) : []), [offered, q, seed])
  const over = verdict !== null

  return (
    <form
      className={css.ask}
      onSubmit={(e) => {
        e.preventDefault()
        if (!over && given.trim()) send()
      }}
    >
      {q.form === 'choice' ? (
        <fieldset disabled={over}>
          <legend>
            <Inline text={q.prompt} />
          </legend>
          {choices.map((c) => {
            const right = over && c === q.answer
            const wrong = over && !right && c === given
            return (
              <label key={c} className={`${css.choice} ${right ? css.right : ''} ${wrong ? css.wrong : ''}`}>
                <input type="radio" name={id} value={c} checked={given === c} onChange={() => give(c)} />
                <samp>{c}</samp>
                {right && <Icon name="check" title="the machine's answer" />}
                {wrong && <Icon name="cross" title="your answer" />}
              </label>
            )
          })}
        </fieldset>
      ) : (
        <>
          <label htmlFor={id} className={css.prompt}>
            <Inline text={q.prompt} />
          </label>
          <span className={css.entry}>
            <input
              id={id}
              className={`field ${css.field} ${q.form === 'text' ? css.long : ''} machine`}
              value={given}
              onChange={(e) => give(e.target.value)}
              readOnly={over}
              autoComplete="off"
              autoCapitalize="off"
              autoCorrect="off"
              spellCheck={false}
              inputMode={q.form === 'text' ? 'text' : 'numeric'}
              aria-describedby={`${id}-how`}
            />
            {over && <Icon name={verdict.right ? 'check' : 'cross'} title={verdict.right ? 'right' : 'not right'} size={28} />}
          </span>
          <span id={`${id}-how`} className={css.how}>
            {HOW[q.form]}
          </span>
        </>
      )}
    </form>
  )
}

const HOW = {
  choice: '',
  number: 'A number.',
  text: 'Exactly what appears on the screen. Where a new line starts, a space will do.',
  line: 'The number of a line. You can also press the line in the program.',
}

/** What the machine says about an answer, and what the answer says about the reader's idea of C. */
export function Explain({ q, verdict, note }: { q: Question; verdict: Verdict; note?: string }) {
  return (
    <div className={`${css.explain} prose`}>
      {!verdict.right && verdict.idea && (
        <>
          <p>Your answer is what you get if this were true:</p>
          <blockquote>
            <Inline text={verdict.idea.says} />
          </blockquote>
          <p>
            <Inline text={verdict.idea.truth} />
          </p>
        </>
      )}
      <p>
        <Inline text={q.why} />
      </p>
      {note && (
        <p>
          <Inline text={note} />
        </p>
      )}
    </div>
  )
}

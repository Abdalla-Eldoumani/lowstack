'use client'

import css from '@/components/class/class.module.css'
import { Gate } from '@/components/class/Gate'
import { Editor } from '@/components/Editor'
import { Checks } from '@/components/lesson/Write'
import { api, said } from '@/lib/api'
import { changeable, readCall, readValue } from '@/lib/calls'
import { type Call, type Check, type Exercise, grade, type Lang, type Report } from '@/lib/engine'
import { useEngine } from '@/lib/useMachine'
import { useSearchParams } from 'next/navigation'
import { useId, useState } from 'react'

export interface Task {
  /** Where it stands in the list. */
  group: string
  name: string
  title: string
  text: string
  start: string
  solution: string
  exercise: Exercise
}

type Kind = 'prints' | 'returns' | 'leaves'

interface Test {
  kind: Kind
  /** What it is given: the input, or a call. */
  given: string
  /** What should come out. */
  want: string
  hidden: boolean
}

const EMPTY: Test = { kind: 'prints', given: '', want: '', hidden: false }

const KINDS: Record<Kind, { about: string; given: string; like?: string; want: string; wanted?: string }> = {
  prints: { about: 'runs the program and reads what it prints', given: 'Input', want: 'What it should print' },
  returns: {
    about: 'calls a function and looks at what it gives back',
    given: 'The call',
    like: 'largest({3, 9, 2}, 3)',
    want: 'What it should give back',
    wanted: '9',
  },
  leaves: {
    about: 'calls a function and looks at what it did to an array or a text',
    given: 'The call',
    like: 'reverse({1, 2, 3}, 3)',
    want: 'What should be in it afterwards',
    wanted: '{3, 2, 1}',
  },
}

/** What is wrong with a test, in the words of somebody who wants to repair it. */
function slip({ kind, given, want }: Test): string | null {
  if (kind === 'prints') return null
  const call = readCall(given)
  if (!call) return `Write the call as in C, with the values in it, for example ${KINDS[kind].like}.`
  const value = readValue(want)
  if (kind === 'returns') return typeof value === 'number' ? null : 'A function gives back one number here. A letter goes in single quotes.'
  if (changeable(call) < 0) return 'There is no array and no text in this call that the function could change.'
  return value === null || typeof value === 'number' ? 'Write the whole array, for example {3, 2, 1}, or a text in double quotes.' : null
}

type Made = Check & { stdin?: string; text?: string; call?: Call; arg?: number; value?: number; want?: Call['args'][number] }

function check({ kind, given, want }: Test, i: number): Made {
  const call = readCall(given)
  if (kind === 'prints' || !call) {
    const name = given.trim() ? `Given ${given.trim().split(/\s+/).join(' ')}` : `Test ${i + 1}`
    return { name, kind: 'prints', stdin: given, text: want }
  }
  const name = `${given.trim().replace(/;$/, '')} ${kind === 'returns' ? 'gives' : 'leaves'} ${want.trim()}`
  const value = readValue(want) ?? 0
  if (kind === 'returns') return { name, kind, call, value: Number(value) }
  return { name, kind, call, arg: changeable(call), want: value }
}

export function NewAssignment({ tasks }: { tasks: Task[] }) {
  return <Gate why="Assignments belong to a class that you teach.">{() => <Form tasks={tasks} />}</Gate>
}

function Form({ tasks }: { tasks: Task[] }) {
  const of = useSearchParams().get('class') ?? ''
  const { ready } = useEngine()
  const id = useId()
  const [picked, setPicked] = useState(-1)
  const [title, setTitle] = useState('')
  const [text, setText] = useState('')
  const [lang, setLang] = useState<Lang>('c')
  const [start, setStart] = useState('')
  const [solution, setSolution] = useState('')
  const [tests, setTests] = useState<Test[]>([EMPTY])
  const [clean, setClean] = useState(true)
  const [due, setDue] = useState('')
  const [report, setReport] = useState<Report | null>(null)
  const [error, setError] = useState('')
  /** Nobody is told about a half-written test before they are done with it. */
  const [shown, setShown] = useState(false)

  const task = tasks[picked]
  const exercise = (): Exercise => {
    if (task) return task.exercise
    const checks = tests.map(check)
    if (clean) checks.push({ name: 'Nothing goes wrong in memory', kind: 'clean' })
    // The questions in the lab check are about a run with the first input, or about the first call
    // when the program has no main.
    const stdin = checks.find((c) => c.kind === 'prints')?.stdin ?? ''
    return { lang, checks, inputs: { stdin, trial: checks.find((c) => c.call)?.call ?? null } }
  }
  const slips = task ? [] : tests.map(slip)

  const pick = (n: number) => {
    setPicked(n)
    setReport(null)
    const t = tasks[n]
    if (!t) return
    setTitle(t.title)
    setText(t.text)
    setStart(t.start)
    setSolution(t.solution)
    setLang(t.exercise.lang)
  }
  const send = async (e: React.FormEvent) => {
    e.preventDefault()
    setError('')
    setShown(true)
    if (slips.some(Boolean)) return setError('One of the tests cannot be read yet. What is missing stands under it.')
    try {
      const made = await api<{ id: string }>('POST', `/classes/${of}/assignments`, {
        title,
        text,
        start,
        exercise: exercise(),
        hidden: task ? [] : tests.flatMap((t, i) => (t.hidden ? [i] : [])),
        due: due ? Math.floor(new Date(due).getTime() / 1000) : null,
      })
      window.location.assign(`${process.env.BASE_PATH}/assignment/?id=${made.id}`)
    } catch (err) {
      setError(said(err))
    }
  }
  const set = (i: number, change: Partial<Test>) => {
    setReport(null)
    setTests(tests.map((t, k) => (k === i ? { ...t, ...change } : t)))
  }

  return (
    <main id="main" className={`page ${css.main}`}>
      <h1>New assignment</h1>
      <form className={css.form} onSubmit={send}>
        <div>
          <label htmlFor={`${id}k`}>Begin with</label>
          <select id={`${id}k`} className="field" value={picked} onChange={(e) => pick(Number(e.target.value))}>
            <option value={-1}>my own task</option>
            {[...new Set(tasks.map((t) => t.group))].map((group) => (
              <optgroup key={group} label={group}>
                {tasks.map(
                  (t, i) =>
                    t.group === group && (
                      <option key={i} value={i}>
                        {t.name}
                      </option>
                    ),
                )}
              </optgroup>
            ))}
          </select>
          <small>
            {tasks.length} tasks come with a description and checks, and you can change the text. Our solutions to them are on this site, so
            give marks for the questions about the code rather than for the code.
          </small>
        </div>
        <div>
          <label htmlFor={`${id}t`}>Title</label>
          <input id={`${id}t`} className="field" value={title} onChange={(e) => setTitle(e.target.value)} maxLength={160} required />
        </div>
        <div>
          <label htmlFor={`${id}d`}>What students have to do</label>
          <textarea id={`${id}d`} className="field" rows={6} value={text} onChange={(e) => setText(e.target.value)} required />
          <small>Put code between `backticks`. An empty line starts a new paragraph.</small>
        </div>
        {!task && (
          <fieldset>
            <legend>Language</legend>
            <div className={css.row}>
              {(['c', 'asm'] as const).map((l) => (
                <label key={l} className={css.tick}>
                  <input type="radio" name="lang" checked={lang === l} onChange={() => setLang(l)} />
                  {l === 'c' ? 'C' : 'RISC-V assembly'}
                </label>
              ))}
            </div>
          </fieldset>
        )}
        <div>
          <label id={`${id}s`}>The program they start from (may be empty)</label>
          <Editor key={`start ${lang}`} value={start} change={setStart} lang={lang} label="The program they start from" />
        </div>

        {!task && (
          <fieldset>
            <legend>Tests</legend>
            <small>A test compares what comes out with what you want. Spaces at the end of a line do not count.</small>
            {tests.map((t, i) => (
              <div key={i} className={css.test}>
                <div className={css.kind}>
                  <label htmlFor={`${id}q${i}`}>Test {i + 1}</label>
                  <select
                    id={`${id}q${i}`}
                    className="field"
                    value={t.kind}
                    onChange={(e) => set(i, { kind: e.target.value as Kind, given: '', want: '' })}
                  >
                    {Object.entries(KINDS).map(([kind, k]) => (
                      <option key={kind} value={kind}>
                        {k.about}
                      </option>
                    ))}
                  </select>
                </div>
                <div>
                  <label htmlFor={`${id}i${i}`}>{KINDS[t.kind].given}</label>
                  <textarea
                    id={`${id}i${i}`}
                    className="field"
                    placeholder={KINDS[t.kind].like}
                    value={t.given}
                    onChange={(e) => set(i, { given: e.target.value })}
                    aria-describedby={shown && slips[i] ? `${id}w${i}` : undefined}
                  />
                </div>
                <div>
                  <label htmlFor={`${id}o${i}`}>{KINDS[t.kind].want}</label>
                  <textarea
                    id={`${id}o${i}`}
                    className="field"
                    placeholder={KINDS[t.kind].wanted}
                    value={t.want}
                    onChange={(e) => set(i, { want: e.target.value })}
                    required
                  />
                </div>
                <div>
                  <label className={css.tick}>
                    <input type="checkbox" checked={t.hidden} onChange={(e) => set(i, { hidden: e.target.checked })} />
                    Hidden
                  </label>
                  {tests.length > 1 && (
                    <button type="button" className="quiet" onClick={() => setTests(tests.filter((_, k) => k !== i))}>
                      Remove
                    </button>
                  )}
                </div>
                {shown && slips[i] && (
                  <p id={`${id}w${i}`} className={`${css.error} ${css.kind}`}>
                    {slips[i]}
                  </p>
                )}
              </div>
            ))}
            <div>
              <button type="button" className="key second small" onClick={() => setTests([...tests, EMPTY])}>
                Add a test
              </button>
            </div>
            <label className={css.tick}>
              <input type="checkbox" checked={clean} onChange={(e) => setClean(e.target.checked)} />
              Also fail programs that touch memory they do not own, even when the output is right
            </label>
          </fieldset>
        )}

        <div>
          <label>Try the checks on your own solution</label>
          <small>It is only used here, and never shown to students or sent anywhere.</small>
          <Editor
            key={`solution ${lang}`}
            value={solution}
            change={(t) => {
              setSolution(t)
              setReport(null)
            }}
            lang={lang}
            label="Your solution"
            problem={report?.problem}
            notes={report?.warnings}
          />
          <div className={css.row}>
            <button
              type="button"
              className="key second small"
              onClick={() => {
                setShown(true)
                if (ready && !slips.some(Boolean)) setReport(grade(solution, exercise()))
              }}
              aria-disabled={!ready}
            >
              Run the checks on it
            </button>
            <span role="status">
              {report
                ? report.passed
                  ? 'All of them pass.'
                  : report.problem
                    ? 'It does not build yet.'
                    : 'Not all of them pass. See below.'
                : shown && slips.some(Boolean) && 'One of the tests cannot be read yet.'}
            </span>
          </div>
          {report && !report.problem && <Checks checks={exercise().checks} report={report} />}
        </div>

        <div>
          <label htmlFor={`${id}u`}>Due (may be empty)</label>
          <input
            id={`${id}u`}
            type="datetime-local"
            className="field"
            style={{ width: 'fit-content' }}
            value={due}
            onChange={(e) => setDue(e.target.value)}
          />
          <small>Programs that come later are still accepted, and marked as late.</small>
        </div>
        <p role="alert" className={css.error}>
          {error}
        </p>
        <div className={css.row}>
          <button type="submit" className="key">
            Give it to the class
          </button>
        </div>
      </form>
    </main>
  )
}

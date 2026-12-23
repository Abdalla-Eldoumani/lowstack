'use client'

import css from '@/components/class/class.module.css'
import { Gate } from '@/components/class/Gate'
import { Editor } from '@/components/Editor'
import { Checks } from '@/components/lesson/Write'
import { api, said, useParam } from '@/lib/api'
import { type Check, type Exercise, grade, type Lang, type Report } from '@/lib/engine'
import { useEngine } from '@/lib/useMachine'
import { useId, useState } from 'react'

export interface Task {
  from: string
  title: string
  text: string
  start: string
  solution: string
  exercise: Exercise
}

interface Test {
  name: string
  stdin: string
  text: string
  hidden: boolean
}

const EMPTY: Test = { name: '', stdin: '', text: '', hidden: false }

export function NewAssignment({ tasks }: { tasks: Task[] }) {
  const id = useParam('class')
  if (id === undefined) return <main id="main" className={`page ${css.main}`} />
  return <Gate why="Assignments belong to a class that you teach.">{() => <Form tasks={tasks} of={id ?? ''} />}</Gate>
}

function Form({ tasks, of }: { tasks: Task[]; of: string }) {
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

  const task = tasks[picked]
  const exercise = (): Exercise => {
    if (task) return task.exercise
    const checks: (Check & { stdin?: string; text?: string })[] = tests.map((t, i) => ({
      name: t.name.trim() || (t.stdin ? `Given ${t.stdin.trim().split(/\s+/).join(' ')}` : `Test ${i + 1}`),
      kind: 'prints',
      stdin: t.stdin,
      text: t.text,
    }))
    if (clean) checks.push({ name: 'Nothing goes wrong in memory', kind: 'clean' })
    // The questions in the lab check are about the run with the first input.
    return { lang, checks, inputs: { stdin: tests[0]?.stdin ?? '' } }
  }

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
            {tasks.map((t, i) => (
              <option key={i} value={i}>
                {t.from}: {t.title}
              </option>
            ))}
          </select>
          <small>A task from the lessons comes with its description and its checks. You can change the text.</small>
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
            <small>
              Each one runs the program once, types the input, and compares what it prints. Spaces at the end of a line do not count.
            </small>
            {tests.map((t, i) => (
              <div key={i} className={css.test}>
                <div>
                  <label htmlFor={`${id}i${i}`}>Input</label>
                  <textarea id={`${id}i${i}`} className="field" value={t.stdin} onChange={(e) => set(i, { stdin: e.target.value })} />
                </div>
                <div>
                  <label htmlFor={`${id}o${i}`}>What it should print</label>
                  <textarea
                    id={`${id}o${i}`}
                    className="field"
                    value={t.text}
                    onChange={(e) => set(i, { text: e.target.value })}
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
          />
          <div className={css.row}>
            <button
              type="button"
              className="key second small"
              onClick={() => ready && setReport(grade(solution, exercise()))}
              aria-disabled={!ready}
            >
              Run the checks on it
            </button>
            <span role="status">{report && (report.passed ? 'All of them pass.' : 'Not all of them pass. See below.')}</span>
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

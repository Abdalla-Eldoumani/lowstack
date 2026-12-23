'use client'

import css from '@/components/class/class.module.css'
import { Checks } from '@/components/lesson/Write'
import { Editor } from '@/components/Editor'
import { noted } from '@/components/Findings'
import { Rich } from '@/components/Rich'
import { api, type AssignmentView, said, when } from '@/lib/api'
import { type Check, grade, type Report } from '@/lib/engine'
import { save, useSaved } from '@/lib/progress'
import { useEngine } from '@/lib/useMachine'
import { many } from '@/lib/words'
import Link from 'next/link'
import { useState } from 'react'
import own from './assignment.module.css'

/** What can be said about checks that are not shown. */
function unseen(all: number, passed: number | null) {
  if (passed === null) return all === 1 ? 'It runs when you hand in.' : 'They run when you hand in.'
  if (all === 1) return passed ? 'It passed.' : 'It did not pass.'
  return passed === all ? 'All of them passed.' : `${passed} of them passed.`
}

/** How the checks went just now. The list of them may be out of sight. */
function told({ problem, results }: Report, checks: Check[]) {
  if (problem) return `Line ${problem.line} does not make sense to the compiler yet.`
  const all = checks.length
  const failed = results.findIndex((r) => !r.passed)
  if (all === 1) return failed < 0 ? 'The check passes.' : 'The check does not pass yet.'
  if (failed < 0) return `All ${all} checks in the list pass.`
  const good = results.filter((r) => r.passed).length
  return `${good} of ${all} checks in the list pass. The first one that does not is “${checks[failed]?.name}”.`
}

/** What a student sees: the task, the editor, and where they stand. */
export function ForStudent({ a, again }: { a: AssignmentView; again: () => void }) {
  const { ready } = useEngine()
  const slot = `assignment/${a.id}`
  const source = useSaved().code[slot] ?? a.mine?.source ?? a.start
  const [report, setReport] = useState<Report | null>(null)
  const [sending, setSending] = useState(false)
  const [error, setError] = useState('')
  const lang = a.exercise.lang

  const change = (text: string) => {
    save((s) => ({ code: { ...s.code, [slot]: text } }))
    setReport(null)
  }
  const try_ = () => ready && setReport(grade(source, a.exercise))
  const send = async () => {
    setSending(true)
    setError('')
    try {
      const r = await api<{ report: Report }>('POST', `/assignments/${a.id}/submissions`, { source })
      setReport(r.report.problem ? r.report : null)
      again()
    } catch (e) {
      setError(said(e))
    }
    setSending(false)
  }

  const mine = a.mine
  const same = mine?.source === source
  const hidden = a.hiddenChecks
  const passed = mine ? mine.report.results.filter((r) => r.passed).length + mine.report.hiddenPassed : 0
  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <div>
          <p>
            <Link href={`/class/?id=${a.class.id}`}>{a.class.name}</Link>
          </p>
          <h1>{a.title}</h1>
          <p>{a.due ? `Due ${when(a.due)}.` : 'No due date.'}</p>
        </div>
      </header>

      {a.sitting?.done ? (
        <p className={own.call}>
          You have done the lab check. <Link href={`/check/?id=${a.id}`}>See how it went</Link>
        </p>
      ) : a.check?.open ? (
        <div className={own.call}>
          <p>
            The lab check is open: {many(a.check.questions, 'question')} about the program you handed in, {many(a.check.minutes, 'minute')}.
          </p>
          <Link className="key" href={`/check/?id=${a.id}`}>
            {a.sitting ? 'Go on with the check' : 'Take the check'}
          </Link>
        </div>
      ) : null}

      <div className={own.desk}>
        <div className={own.task}>
          <div className="prose">
            <Rich text={a.text} lang={lang} />
          </div>
          <Checks checks={a.exercise.checks} report={report ?? (same && !mine.report.problem ? mine.report : null)} />
          {report?.warnings && <p>{noted(report.warnings)}</p>}
          {hidden > 0 && (
            <p className={css.soft}>
              {hidden === 1 ? 'One more check is' : `${hidden} more checks are`} not shown.{' '}
              {unseen(hidden, same ? mine.report.hiddenPassed : null)}
            </p>
          )}
        </div>
        <div className={own.work}>
          <Editor
            value={source}
            change={change}
            lang={lang}
            label="Your program"
            problem={report?.problem}
            notes={report?.warnings}
            send={try_}
          />
          <div className={css.row}>
            <button type="button" className="key second" onClick={try_} aria-disabled={!ready}>
              Try the checks
            </button>
            <button type="button" className="key" onClick={send} disabled={sending}>
              {sending ? 'Handing in' : mine ? 'Hand in again' : 'Hand in'}
            </button>
          </div>
          <p role="status">
            {report && `${told(report, a.exercise.checks)} `}
            {same
              ? `Handed in on ${when(mine.made)}, and ${passed} of ${a.exercise.checks.length + hidden} checks pass.`
              : mine
                ? `This is not the version you handed in on ${when(mine.made)}.`
                : 'Nothing handed in yet. The last version you hand in is the one that counts.'}
          </p>
          <p role="alert" className={css.error}>
            {error}
          </p>
        </div>
      </div>
    </main>
  )
}

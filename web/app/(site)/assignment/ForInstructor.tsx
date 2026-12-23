'use client'

import css from '@/components/class/class.module.css'
import { Beliefs } from '@/components/class/Beliefs'
import { Review } from '@/components/class/Review'
import { Code } from '@/components/Code'
import { Given } from '@/components/Given'
import { Checks } from '@/components/lesson/Write'
import { Rich } from '@/components/Rich'
import {
  api,
  type AssignmentView,
  fromField,
  type GivenView,
  type Reviewed,
  said,
  type Student,
  toField,
  useFetched,
  when,
} from '@/lib/api'
import type { Taught } from '@/lib/course'
import type { Report } from '@/lib/engine'
import { many } from '@/lib/words'
import { Wide } from '@/components/Wide'
import Link from 'next/link'
import { useEffect, useId, useRef, useState } from 'react'
import own from './assignment.module.css'

/** What an instructor sees: who has handed in, what the class believes, and the switch for the lab check. */
export function ForInstructor({ a, again, taught }: { a: AssignmentView; again: () => void; taught: Taught[] }) {
  const [error, setError] = useState('')
  const [sure, setSure] = useState(false)
  const [editing, setEditing] = useState(false)
  const [who, setWho] = useState<Student | null>(null)
  const students = a.students ?? []
  const handed = students.filter((s) => s.handedIn).length
  const checked = students.filter((s) => s.check?.done).length
  // The tests alone would have said that these students are fine.
  const unsure = students.filter((s) => s.check?.done && s.passed === s.total && s.check.right * 2 < s.check.asked)

  // While a check is open the numbers change every few seconds.
  useEffect(() => {
    if (!a.check?.open) return
    const every = setInterval(again, 8000)
    return () => clearInterval(every)
  }, [a.check?.open, again])

  const act = (p: Promise<unknown>, then = again) =>
    p.then(
      () => {
        setError('')
        then()
      },
      (e: unknown) => setError(said(e)),
    )

  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <div>
          <p>
            <Link href={`/class/?id=${a.class.id}`}>{a.class.name}</Link>
          </p>
          <h1>{a.title}</h1>
          <p>
            {a.due ? `Due ${when(a.due)}. ` : ''}
            {students.length > 0 && `${handed} of ${students.length} handed in, ${checked} did the lab check.`}
          </p>
        </div>
      </header>
      <p role="alert" className={css.error}>
        {error}
      </p>

      <CheckSwitch a={a} act={act} />

      {(a.ideas?.length ?? 0) > 0 && (
        <section className={css.part}>
          <h2>What the class believes</h2>
          <p className="prose">
            Every answer in the lab check that a known wrong idea would give is counted here, once for each student. For one student it is
            only a guess. When many share the same idea, talk about it next time.
          </p>
          <Beliefs ideas={a.ideas ?? []} of={checked} taught={taught} />
        </section>
      )}

      {unsure.length > 0 && (
        <section className={css.part}>
          <h2>Worth a conversation</h2>
          <p className="prose">
            Their program passes every check, and they could answer fewer than half of the questions about it. That can be a bad day, or it
            can be a program that they do not understand yet. The tests alone would not have shown it.
          </p>
          <ul className={css.names}>
            {unsure.map((s) => (
              <li key={s.id}>
                <button type="button" className="quiet" onClick={() => setWho(s)}>
                  {s.name}
                </button>
                , {s.check?.right} of {s.check?.asked}
              </li>
            ))}
          </ul>
        </section>
      )}

      <section className={css.part}>
        <div className={css.head}>
          <h2>Students</h2>
          <p className={css.row}>
            Download grades:
            <a href={`${process.env.API}/assignments/${a.id}/grades.csv`}>as a table</a>
            <a href={`${process.env.API}/assignments/${a.id}/grades.csv?for=brightspace`}>for Brightspace</a>
            <a href={`${process.env.API}/assignments/${a.id}/grades.csv?for=canvas`}>for Canvas</a>
          </p>
        </div>
        {students.length === 0 ? (
          <p>
            Nobody has joined yet. The code for that is on <Link href={`/class/?id=${a.class.id}`}>the page of the class</Link>.
          </p>
        ) : (
          <Wide label="Students">
            <table className={css.table}>
              <thead>
                <tr>
                  <th scope="col">Name</th>
                  <th scope="col">Handed in</th>
                  <th scope="col">Checks passed</th>
                  <th scope="col">Lab check</th>
                </tr>
              </thead>
              <tbody>
                {students.map((s) => (
                  <tr key={s.id}>
                    <th scope="row">
                      {s.handedIn ? (
                        <button type="button" className="quiet" onClick={() => setWho(s)}>
                          {s.name}
                        </button>
                      ) : (
                        s.name
                      )}
                    </th>
                    <td>
                      {s.handedIn ? when(s.handedIn) : 'not yet'}
                      {s.handedIn && a.due && s.handedIn > a.due ? ', late' : ''}
                    </td>
                    <td>{s.handedIn ? `${s.passed} of ${s.total}` : ''}</td>
                    <td>{s.check ? (s.check.done ? `${s.check.right} of ${s.check.asked}` : 'in the middle of it') : ''}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Wide>
        )}
      </section>

      {who && <OneStudent key={who.id} a={a} s={who} act={act} />}

      <section className={css.part}>
        <h2>The task</h2>
        {editing ? (
          <ChangeTask
            a={a}
            close={() => setEditing(false)}
            save={(to) =>
              act(api('PUT', `/assignments/${a.id}`, to), () => {
                setEditing(false)
                again()
              })
            }
          />
        ) : (
          <>
            <div className="prose">
              <Rich text={a.text} lang={a.exercise.lang} />
            </div>
            <div>
              <button type="button" className="key second small" onClick={() => setEditing(true)}>
                Change the text or the date
              </button>
            </div>
          </>
        )}
        <ul>
          {a.exercise.checks.map((c, i) => (
            <li key={i}>
              {c.name}
              {a.hidden?.includes(i) && <span className={css.soft}>, hidden from students</span>}
            </li>
          ))}
        </ul>
        <div className={css.row}>
          {sure ? (
            <>
              <button
                type="button"
                className="key small"
                onClick={() =>
                  act(api('DELETE', `/assignments/${a.id}`), () =>
                    window.location.assign(`${process.env.BASE_PATH}/class/?id=${a.class.id}`),
                  )
                }
              >
                Yes, delete it with everything handed in
              </button>
              <button type="button" className="quiet" onClick={() => setSure(false)}>
                Keep it
              </button>
            </>
          ) : (
            <button type="button" className="quiet" onClick={() => setSure(true)}>
              Delete this assignment
            </button>
          )}
        </div>
      </section>
    </main>
  )
}

type Words = Pick<AssignmentView, 'title' | 'text' | 'due'>

/** The checks cannot be changed any more, because programs have been graded with them. */
function ChangeTask({ a, close, save }: { a: AssignmentView; close: () => void; save: (to: Words) => void }) {
  const id = useId()
  const [title, setTitle] = useState(a.title)
  const [text, setText] = useState(a.text)
  const [due, setDue] = useState(toField(a.due))
  return (
    <form
      className={css.form}
      onSubmit={(e) => {
        e.preventDefault()
        save({ title, text, due: fromField(due) })
      }}
    >
      <div>
        <label htmlFor={`${id}t`}>Title</label>
        <input id={`${id}t`} className="field" value={title} onChange={(e) => setTitle(e.target.value)} maxLength={160} required />
      </div>
      <div>
        <label htmlFor={`${id}d`}>What students have to do</label>
        <textarea id={`${id}d`} className="field" rows={6} value={text} onChange={(e) => setText(e.target.value)} required />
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
      </div>
      <div className={css.row}>
        <button type="submit" className="key small">
          Save
        </button>
        <button type="button" className="quiet" onClick={close}>
          Leave it as it was
        </button>
      </div>
    </form>
  )
}

function CheckSwitch({ a, act }: { a: AssignmentView; act: (p: Promise<unknown>) => void }) {
  const id = useId()
  const open = a.check?.open
  return (
    <section className={`${own.panel} ${open ? own.open : ''}`} aria-label="Lab check">
      {open ? (
        <div className={css.head}>
          <div style={{ maxWidth: '34rem' }}>
            <h2>The lab check is open</h2>
            <p style={{ color: 'inherit' }}>
              Write this code on the board. {many(a.check?.questions ?? 0, 'question')}, {many(a.check?.minutes ?? 0, 'minute')} for each
              student from when they begin.
              {a.check?.longer ? ` More for ${a.check.longer} of them.` : ''}
            </p>
          </div>
          <p className={css.code}>{a.check?.code}</p>
          <button type="button" className="key" onClick={() => act(api('DELETE', `/assignments/${a.id}/check`))}>
            Close it
          </button>
        </div>
      ) : (
        <form
          className={css.head}
          onSubmit={(e) => {
            e.preventDefault()
            const f = new FormData(e.currentTarget)
            act(api('POST', `/assignments/${a.id}/check`, { minutes: Number(f.get('minutes')), questions: Number(f.get('questions')) }))
          }}
        >
          <div style={{ maxWidth: '34rem' }}>
            <h2>Lab check</h2>
            <p style={{ color: 'inherit' }}>
              Every student gets a few questions about the program they handed in themselves. Open it when you are in the room with them,
              and close it when the last one is done. They see the answers after that. Who needs more time gets it in{' '}
              <Link href={`/class/?id=${a.class.id}`}>the list of the class</Link>.
            </p>
          </div>
          <div className={css.inline}>
            <div>
              <label htmlFor={`${id}q`}>Questions</label>
              <input
                id={`${id}q`}
                name="questions"
                type="number"
                className="field"
                min={1}
                max={8}
                defaultValue={a.check?.questions ?? 3}
                required
              />
            </div>
            <div>
              <label htmlFor={`${id}m`}>Minutes</label>
              <input
                id={`${id}m`}
                name="minutes"
                type="number"
                className="field"
                min={1}
                max={90}
                defaultValue={a.check?.minutes ?? 8}
                required
              />
            </div>
            <button type="submit" className={`key ${a.check ? 'second' : ''}`}>
              {a.check ? 'Open it again' : 'Open it'}
            </button>
          </div>
        </form>
      )}
    </section>
  )
}

function OneStudent({ a, s, act }: { a: AssignmentView; s: Student; act: (p: Promise<unknown>) => void }) {
  const { data: work } = useFetched<{ source: string; report: Report; made: number }>(`/assignments/${a.id}/submissions/${s.id}`)
  const { data: sat } = useFetched<{ source: string; given: GivenView; review: Reviewed[] }>(
    s.check ? `/assignments/${a.id}/sittings/${s.id}` : null,
  )
  const heading = useRef<HTMLHeadingElement>(null)
  // It opens below the table, so take the reader there once it has its size.
  const here = work !== null && (sat !== null || !s.check)
  useEffect(() => {
    if (here) heading.current?.focus()
  }, [here])
  if (!here) return null
  const later = sat && sat.source !== work.source
  return (
    <section className={css.part}>
      <h2 ref={heading} tabIndex={-1}>
        {s.name}
      </h2>
      <div className={own.desk}>
        <div className={own.task}>
          <Code source={work.source} lang={a.exercise.lang} label={`The program of ${s.name}`} />
        </div>
        <div className={own.task}>
          {work.report.problem ? (
            <p>
              It does not build. Line {work.report.problem.line}: {work.report.problem.message}
            </p>
          ) : (
            <Checks checks={a.exercise.checks} report={work.report} />
          )}
        </div>
      </div>
      {sat && (
        <>
          <h3>Lab check</h3>
          {later && <p>These questions were about an earlier version, the last one before the check began.</p>}
          <Given {...sat.given} />
          <Review items={sat.review} />
          <div>
            <button type="button" className="quiet" onClick={() => act(api('DELETE', `/assignments/${a.id}/sittings/${s.id}`))}>
              Let {s.name} take the check again
            </button>
          </div>
        </>
      )}
    </section>
  )
}

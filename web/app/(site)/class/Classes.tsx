'use client'

import css from '@/components/class/class.module.css'
import { Gate } from '@/components/class/Gate'
import { api, type ClassView, type Me, said, useFetched, when } from '@/lib/api'
import { Wide } from '@/components/Wide'
import { many } from '@/lib/words'
import Link from 'next/link'
import { useSearchParams } from 'next/navigation'
import { useId, useState } from 'react'

export function Classes() {
  return (
    <Gate why="Classes are where you hand in programs and take lab checks. Everything else on Lowstack works without an account.">
      {(me, again) => <OneOrAll me={me} again={again} />}
    </Gate>
  )
}

function OneOrAll({ me, again }: { me: Me; again: () => void }) {
  const id = useSearchParams().get('id')
  return id ? <OneClass key={id} id={id} me={me} /> : <AllClasses me={me} again={again} />
}

/** What letters from an accessibility office usually ask for. */
const TIMES = [
  [0, 'like everybody'],
  [25, '25 % more'],
  [50, '50 % more'],
  [100, 'twice as long'],
  [200, 'three times as long'],
] as const

const go = (id: string) => window.location.assign(`${process.env.BASE_PATH}/class/?id=${id}`)

function AllClasses({ me, again }: { me: Me; again: () => void }) {
  // Whoever comes from the page for instructors sees the form they came for first.
  const teaches = useSearchParams().has('teach')
  const [error, setError] = useState('')
  const id = useId()
  const send = (path: string) => async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    setError('')
    try {
      const made = await api<{ id: string }>('POST', path, Object.fromEntries(new FormData(e.currentTarget)))
      go(made.id)
    } catch (err) {
      setError(said(err))
    }
  }
  const join = (
    <form key="join" className={`${css.part} ${css.form}`} onSubmit={send('/classes/join')}>
      <h2>Join a class</h2>
      <div>
        <label htmlFor={`${id}c`}>The code from your instructor</label>
        <input
          id={`${id}c`}
          name="code"
          className="field machine"
          autoComplete="off"
          autoCapitalize="characters"
          spellCheck={false}
          maxLength={12}
          required
        />
      </div>
      <div className={css.row}>
        <button type="submit" className={`key ${teaches ? 'second' : ''}`}>
          Join
        </button>
      </div>
    </form>
  )
  const teach = (
    <form key="teach" className={`${css.part} ${css.form}`} onSubmit={send('/classes')}>
      <h2>Teach a class</h2>
      <div>
        <label htmlFor={`${id}n`}>Name of the course</label>
        <input id={`${id}n`} name="name" className="field" placeholder="Computer Organization, section 2" maxLength={120} required />
      </div>
      <div>
        <label htmlFor={`${id}t`}>Term</label>
        <input id={`${id}t`} name="term" className="field" placeholder="Winter 2027" maxLength={40} required />
      </div>
      <div className={css.row}>
        <button type="submit" className={`key ${teaches ? '' : 'second'}`}>
          Make the class
        </button>
      </div>
    </form>
  )
  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <div>
          <h1>Your classes</h1>
          <p>
            Signed in as {me.user.name}, {me.user.email}.
          </p>
        </div>
        <button type="button" className="quiet" onClick={() => api('POST', '/logout', {}).then(again, again)}>
          Sign out
        </button>
      </header>

      {me.classes.length > 0 && (
        <ul className={css.list}>
          {me.classes.map((c) => (
            <li key={c.id}>
              <Link href={`/class/?id=${c.id}`}>{c.name}</Link>
              <span>
                {c.term}
                {c.teaches ? `, you teach it, ${c.students} ${c.students === 1 ? 'student' : 'students'}` : ''}
              </span>
            </li>
          ))}
        </ul>
      )}
      <p role="alert" className={css.error}>
        {error}
      </p>
      <div className={css.parts}>{teaches ? [teach, join] : [join, teach]}</div>
      <Account me={me} again={again} />
    </main>
  )
}

/** A new password, a copy of everything, and the way out. */
function Account({ me, again }: { me: Me; again: () => void }) {
  const [open, setOpen] = useState<'password' | 'leave' | null>(null)
  const [error, setError] = useState('')
  const [done, setDone] = useState('')
  const id = useId()
  const show = (what: typeof open) => {
    setOpen(what)
    setError('')
    setDone('')
  }
  const change = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    try {
      await api('POST', '/password', Object.fromEntries(new FormData(e.currentTarget)))
      show(null)
      setDone('You have a new password. Every other device has to sign in again.')
    } catch (err) {
      setError(said(err))
    }
  }
  return (
    <section className={css.part}>
      <h2>Your account</h2>
      <p className="prose">
        The server keeps your name, your email, the programs you handed in and your answers in lab checks. You can take a copy, and you can
        delete all of it.
      </p>
      <div className={css.row}>
        <a href={`${process.env.API}/me/export`} download="lowstack.json">
          Download everything about me
        </a>
        <button type="button" className="quiet" onClick={() => show('password')}>
          Change my password
        </button>
        {open === 'leave' ? (
          <>
            <button type="button" className="key small" onClick={() => api('DELETE', '/me').then(again, (e: unknown) => setError(said(e)))}>
              Yes, delete {me.user.email} and all of it
            </button>
            <button type="button" className="quiet" onClick={() => show(null)}>
              Keep it
            </button>
          </>
        ) : (
          <button type="button" className="quiet" onClick={() => show('leave')}>
            Delete my account
          </button>
        )}
      </div>
      {open === 'password' && (
        <form className={css.sign} onSubmit={change}>
          <input type="hidden" autoComplete="username" value={me.user.email} readOnly />
          <div>
            <label htmlFor={`${id}o`}>The password you have now</label>
            <input id={`${id}o`} name="old" type="password" className="field" autoComplete="current-password" autoFocus required />
          </div>
          <div>
            <label htmlFor={`${id}w`}>A new one</label>
            <input
              id={`${id}w`}
              name="new"
              type="password"
              className="field"
              autoComplete="new-password"
              aria-describedby={`${id}h`}
              minLength={10}
              required
            />
            <small id={`${id}h`}>At least 10 characters. A few words in a row are easy to remember.</small>
          </div>
          <div className={css.row}>
            <button type="submit" className="key">
              Change it
            </button>
            <button type="button" className="quiet" onClick={() => show(null)}>
              Keep the old one
            </button>
          </div>
        </form>
      )}
      <p role="status">{done}</p>
      <p role="alert" className={css.error}>
        {error}
      </p>
    </section>
  )
}

/** A new term starts with the assignments of the last one. */
function TakeOver({ from, take }: { from: Me['classes']; take: (id: string) => void }) {
  const id = useId()
  const [picked, setPicked] = useState(from[0]?.id ?? '')
  if (from.length === 0) return null
  return (
    <form
      className={css.row}
      onSubmit={(e) => {
        e.preventDefault()
        take(picked)
      }}
    >
      <label htmlFor={id}>Or take over those of</label>
      <select id={id} className="field" value={picked} onChange={(e) => setPicked(e.target.value)}>
        {from.map((x) => (
          <option key={x.id} value={x.id}>
            {x.name}, {x.term}
          </option>
        ))}
      </select>
      <button type="submit" className="key second small">
        Take them over
      </button>
    </form>
  )
}

function OneClass({ id, me }: { id: string; me: Me }) {
  const { data: c, error, again } = useFetched<ClassView>(`/classes/${encodeURIComponent(id)}`)
  const [failed, setFailed] = useState('')
  const [asked, setAsked] = useState<string | null>(null)
  if (error) {
    return (
      <main id="main" className={`page ${css.main}`}>
        <h1>This class is not yours</h1>
        <p>{error.message}</p>
        <p>
          <Link href="/class/">Your classes</Link>
        </p>
      </main>
    )
  }
  if (!c) return <main id="main" className={`page ${css.main}`} aria-busy="true" />
  const students = c.people?.filter((p) => !p.teaches) ?? []
  const act = (p: Promise<unknown>, then: () => void = again) =>
    p.then(
      () => {
        setFailed('')
        setAsked(null)
        then()
      },
      (e: unknown) => setFailed(said(e)),
    )
  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <div>
          <p>
            <Link href="/class/">Your classes</Link>
          </p>
          <h1>{c.name}</h1>
          <p>{c.term}</p>
        </div>
        {c.code && (
          <div>
            <p>Students join with this code</p>
            <p className={css.code}>{c.code}</p>
          </div>
        )}
      </header>
      <p role="alert" className={css.error}>
        {failed}
      </p>

      <section className={css.part}>
        <div className={css.head}>
          <h2>Assignments</h2>
          {c.teaches && (
            <Link className="key small" href={`/assignment/new/?class=${c.id}`}>
              New assignment
            </Link>
          )}
        </div>
        {c.assignments.length === 0 ? (
          c.teaches ? (
            <>
              <p>None yet. Make the first one: it can be a task from our lessons, or your own.</p>
              <TakeOver
                from={me.classes.filter((x) => x.teaches && x.id !== c.id)}
                take={(from) => act(api('POST', `/classes/${c.id}/assignments/copy`, { from }))}
              />
            </>
          ) : (
            <p>Your instructor has not set any yet.</p>
          )
        ) : (
          <ul className={css.list}>
            {c.assignments.map((a) => (
              <li key={a.id}>
                <Link href={`/assignment/?id=${a.id}`}>{a.title}</Link>
                <span>
                  {[
                    a.due ? `due ${when(a.due)}` : 'no due date',
                    c.teaches
                      ? `${a.handedIn} of ${students.length} handed in`
                      : a.mine
                        ? `you pass ${a.mine.replace('/', ' of ')} checks`
                        : 'not handed in yet',
                    c.teaches ? (a.checked ? `${many(a.checked, 'lab check')} done` : null) : a.sat ? 'lab check done' : null,
                    a.open ? 'lab check open now' : null,
                  ]
                    .filter(Boolean)
                    .join(', ')}
                </span>
              </li>
            ))}
          </ul>
        )}
      </section>

      {c.people && (
        <section className={css.part}>
          <h2>People</h2>
          <Wide label="People in this class">
            <table className={css.table}>
              <thead>
                <tr>
                  <th scope="col">Name</th>
                  <th scope="col">Email</th>
                  <th scope="col">Role</th>
                  <th scope="col">Time in lab checks</th>
                  <th scope="col">
                    <span className="unseen">Change</span>
                  </th>
                </tr>
              </thead>
              <tbody>
                {c.people.map((p) => (
                  <tr key={p.id}>
                    <th scope="row">{p.name}</th>
                    <td>{p.email}</td>
                    <td>{p.teaches ? 'instructor' : 'student'}</td>
                    <td>
                      {!p.teaches && (
                        <select
                          className={`${css.time} ${p.extra ? css.more : ''}`}
                          aria-label={`Time in lab checks for ${p.name}`}
                          defaultValue={p.extra}
                          onChange={(e) => {
                            const box = e.currentTarget
                            const saved = api('PUT', `/classes/${c.id}/people/${p.id}`, { extra: Number(box.value) })
                            act(
                              saved.catch((e: unknown) => {
                                box.value = String(p.extra)
                                throw e
                              }),
                            )
                          }}
                        >
                          {TIMES.map(([percent, name]) => (
                            <option key={percent} value={percent}>
                              {name}
                            </option>
                          ))}
                        </select>
                      )}
                    </td>
                    <td>
                      {p.id !== me.user.id &&
                        (asked === `out ${p.id}` ? (
                          <span className={css.row}>
                            <button
                              type="button"
                              className="key small"
                              onClick={() => act(api('DELETE', `/classes/${c.id}/people/${p.id}`))}
                            >
                              Yes, remove {p.name} and their work
                            </button>
                            <button type="button" className="quiet" onClick={() => setAsked(null)}>
                              Keep
                            </button>
                          </span>
                        ) : (
                          <span className={css.row}>
                            <button
                              type="button"
                              className="quiet"
                              onClick={() => act(api('PUT', `/classes/${c.id}/people/${p.id}`, { teaches: !p.teaches }))}
                            >
                              {p.teaches ? 'Make a student' : 'Make an instructor'}
                            </button>
                            <button type="button" className="quiet" onClick={() => setAsked(`out ${p.id}`)}>
                              Remove
                            </button>
                          </span>
                        ))}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </Wide>
          {students.length > 0 && <p>A change of time is saved at once. Students see their own minutes, and nobody else’s.</p>}
          <div>
            {asked === 'class' ? (
              <span className={css.row}>
                <button type="button" className="key small" onClick={() => act(api('DELETE', `/classes/${c.id}`), () => go(''))}>
                  Yes, delete the class and everybody’s work in it
                </button>
                <button type="button" className="quiet" onClick={() => setAsked(null)}>
                  Keep it
                </button>
              </span>
            ) : (
              <button type="button" className="quiet" onClick={() => setAsked('class')}>
                Delete this class
              </button>
            )}
          </div>
        </section>
      )}
    </main>
  )
}

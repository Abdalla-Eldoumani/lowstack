'use client'

import { Ask } from '@/components/Ask'
import { Gate } from '@/components/class/Gate'
import { Review } from '@/components/class/Review'
import { Code } from '@/components/Code'
import { Footer } from '@/components/Footer'
import { Given } from '@/components/Given'
import { Frame } from '@/components/lesson/Frame'
import { JobBar } from '@/components/lesson/JobBar'
import { Strip } from '@/components/lesson/Strip'
import { Nav } from '@/components/Nav'
import { Moment, Timeline } from '@/components/Views'
import { api, type AssignmentView, said, type SittingView, useFetched } from '@/lib/api'
import { toAnswer } from '@/lib/bring'
import type { Look } from '@/lib/engine'
import { wires } from '@/lib/wires'
import { many } from '@/lib/words'
import Link from 'next/link'
import { useSearchParams } from 'next/navigation'
import { useEffect, useMemo, useRef, useState } from 'react'
import css from './LabCheck.module.css'

export function LabCheck() {
  const [asking, setAsking] = useState(false)
  // Before and after the questions this is a page like any other. During them there is nothing else.
  return (
    <>
      {!asking && <Nav />}
      <Gate why="A lab check is about the program you handed in, so the server has to know who you are.">
        {() => <Sitting asks={setAsking} />}
      </Gate>
      {!asking && <Footer />}
    </>
  )
}

function Sitting({ asks }: { asks: (on: boolean) => void }) {
  const id = useSearchParams().get('id') ?? ''
  const { data: a, error } = useFetched<AssignmentView>(`/assignments/${encodeURIComponent(id)}`)
  const { data: old } = useFetched<SittingView>(a?.sitting ? `/sittings/${a.sitting.id}` : null)
  const [now, setNow] = useState<SittingView | null>(null)
  const s = now ?? old
  const asking = s !== null && !s.done
  useEffect(() => asks(asking), [asks, asking])
  if (error) return <Plain title="This check is not for you" text={error.message} />
  if (!a || (a.sitting && !s)) return <main id="main" aria-busy="true" />
  if (!s) return <Door a={a} begin={setNow} />
  if (s.done) return <Result s={s} a={a} />
  return <OneQuestion key={s.n} s={s} next={setNow} />
}

function Plain({ title, text }: { title: string; text: string }) {
  return (
    <main id="main" className={`page ${css.plain}`}>
      <h1>{title}</h1>
      <p>{text}</p>
      <p>
        <Link href="/class/">Your classes</Link>
      </p>
    </main>
  )
}

/** Before it begins: what will happen, and the code that says the instructor is in the room. */
function Door({ a, begin }: { a: AssignmentView; begin: (s: SittingView) => void }) {
  const [error, setError] = useState('')
  const send = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    setError('')
    try {
      begin(await api<SittingView>('POST', `/assignments/${a.id}/sitting`, { code: new FormData(e.currentTarget).get('code') }))
    } catch (err) {
      setError(said(err))
    }
  }
  if (!a.check?.open) return <Plain title="This check is not open" text="Your instructor opens it when everybody is in the room." />
  return (
    <main id="main" className={`page ${css.plain}`}>
      <h1>Lab check: {a.title}</h1>
      <div className="prose">
        <p>
          {many(a.check.questions, 'question')} about the program you handed in, one after the other. You have{' '}
          {many(a.check.minutes, 'minute')} from the moment you begin.
        </p>
        <p>An answer cannot be changed once you have sent it. If you do not know, guess: a wrong answer costs no more than an empty one.</p>
      </div>
      <form onSubmit={send} className={css.door}>
        <label htmlFor="code">The code your instructor has given you</label>
        <div>
          <input
            id="code"
            name="code"
            className="field machine"
            autoComplete="off"
            autoCapitalize="characters"
            spellCheck={false}
            maxLength={10}
            required
          />
          <button type="submit" className="key">
            Begin
          </button>
        </div>
        <p role="alert">{error}</p>
      </form>
    </main>
  )
}

const clock = (seconds: number) => `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`

/** Seconds that are left, by the server's clock and not by this computer's. */
function useLeft(until: number, serverNow: number): number {
  const ahead = useRef(serverNow - Date.now() / 1000)
  const [left, setLeft] = useState(until - serverNow)
  useEffect(() => {
    const every = setInterval(() => setLeft(Math.max(0, Math.round(until - (Date.now() / 1000 + ahead.current)))), 500)
    return () => clearInterval(every)
  }, [until])
  return left
}

function OneQuestion({ s, next }: { s: SittingView; next: (s: SittingView) => void }) {
  const [given, setGiven] = useState('')
  const [busy, setBusy] = useState(false)
  const [note, setNote] = useState('')
  const left = useLeft(s.until ?? 0, s.now ?? 0)
  const q = s.question
  const p = s.picture

  const look = useMemo((): Look | null => {
    if (!p) return null
    return {
      lang: s.lang,
      overview: { steps: p.step + 1, output: '', scopes: p.scopes },
      lines: p.lines,
      state: () => p.state,
      lanes: () => p.lanes,
    }
  }, [p, s.lang])
  const wire = useMemo(() => wires(p?.scopes ?? [], s.source, s.lang), [p, s.source, s.lang])

  const send = async (text = given) => {
    if (busy) return
    setBusy(true)
    try {
      next(await api<SittingView>('POST', `/sittings/${s.id}`, { n: s.n, given: text }))
    } catch (e) {
      setNote(said(e))
      setBusy(false)
    }
  }
  const check = () => {
    if (given.trim()) return send()
    setNote('Write or pick an answer first. A guess is fine.')
    toAnswer()
  }
  // When the time is up, what is there is what counts.
  const over = left <= 0
  useEffect(() => {
    if (over) void send(given)
    // Once, at the moment the clock reaches zero.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [over])

  if (!q) return null
  const n = s.n ?? 0
  return (
    <>
      <Strip
        back={{ href: `/assignment/?id=${s.assignment}`, name: 'Leave' }}
        title={s.title}
        label="Questions of this check"
        segments={Array.from({ length: s.total }, (_, i) => ({
          name: `Question ${i + 1}`,
          state: i < n ? 'past' : i === n ? 'now' : 'next',
        }))}
      />
      <main id="main">
        <Frame
          title={`Question ${n + 1} of ${s.total}`}
          given={<Given {...s.given} />}
          lang={s.lang}
          focus
          read={
            <Code
              source={s.source}
              lang={s.lang}
              scopes={p?.scopes}
              wire={p ? wire : undefined}
              now={q.line}
              label="Your program"
              pick={
                q.form === 'line'
                  ? { chosen: Number(/\d+/.exec(given)?.[0] ?? 0) || null, choose: (l) => setGiven(String(l)), name: 'answer' }
                  : undefined
              }
            />
          }
          act={
            <>
              <Ask q={q} seed={0} choices={s.options} given={given} give={setGiven} send={check} verdict={null} />
              {look && p && (
                <>
                  <Timeline machine={look} step={p.step} go={() => undefined} wire={wire} still />
                  <Moment machine={look} step={p.step} wire={wire} />
                </>
              )}
            </>
          }
          bar={
            <JobBar
              job={
                <>
                  <span className={left < 60 ? css.soon : undefined}>{clock(left)} left.</span>{' '}
                  {note || 'This is your own program. Say what it does.'}
                </>
              }
              action={n + 1 === s.total ? 'Send my last answer' : 'Send my answer'}
              act={check}
              waiting={busy}
              quiet
            />
          }
        />
      </main>
    </>
  )
}

function Result({ s, a }: { s: SittingView; a: AssignmentView }) {
  return (
    <main id="main" className={`page ${css.plain}`}>
      <p>
        <Link href={`/assignment/?id=${a.id}`}>{a.title}</Link>
      </p>
      <h1>
        {s.right} of {s.total} right
      </h1>
      {s.review ? (
        <>
          <Given {...s.given} />
          <Review items={s.review} />
        </>
      ) : (
        <p>You can see the questions with their answers as soon as your instructor closes the check.</p>
      )}
    </main>
  )
}

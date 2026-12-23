'use client'

import { api, said } from '@/lib/api'
import { useSearchParams } from 'next/navigation'
import { Contact } from '../Contact'
import { useId, useState } from 'react'
import css from './class.module.css'

/** Sign in, or make an account. Both end in the same place. */
export function SignIn({ done, why }: { done: () => void; why: string }) {
  // Whoever comes from the page for instructors wants to teach, and has no account yet.
  const teaches = useSearchParams().has('teach')
  const [isNew, setNew] = useState(teaches)
  const [error, setError] = useState('')
  const [busy, setBusy] = useState(false)
  const id = useId()

  const send = async (e: React.FormEvent<HTMLFormElement>) => {
    e.preventDefault()
    const f = new FormData(e.currentTarget)
    setBusy(true)
    setError('')
    try {
      await api('POST', isNew ? '/register' : '/login', Object.fromEntries(f))
      done()
    } catch (err) {
      setError(said(err))
      setBusy(false)
    }
  }

  return (
    <form className={css.sign} onSubmit={send}>
      <h1>{isNew ? 'Make an account' : 'Sign in'}</h1>
      <p>
        {teaches ? 'You need an account to teach a class. Your students make their own, and join with a code that you give them.' : why}
      </p>
      {isNew && (
        <div>
          <label htmlFor={`${id}n`}>Your name, as your {teaches ? 'students know' : 'instructor knows'} it</label>
          <input id={`${id}n`} name="name" className="field" autoComplete="name" required />
        </div>
      )}
      <div>
        <label htmlFor={`${id}e`}>Your university email</label>
        <input id={`${id}e`} name="email" type="email" className="field" autoComplete="email" required />
      </div>
      <div>
        <label htmlFor={`${id}p`}>Password</label>
        <input
          id={`${id}p`}
          name="password"
          type="password"
          className="field"
          autoComplete={isNew ? 'new-password' : 'current-password'}
          aria-describedby={isNew ? `${id}h` : undefined}
          minLength={isNew ? 10 : undefined}
          required
        />
        {isNew ? (
          <small id={`${id}h`}>At least 10 characters. A few words in a row are easy to remember.</small>
        ) : (
          <small>
            If you have forgotten it, {process.env.CONTACT ? <Contact /> : 'ask whoever runs this server'}, and you will get a new one.
          </small>
        )}
      </div>
      <p role="alert" className={css.error}>
        {error}
      </p>
      <div className={css.row}>
        <button type="submit" className="key" disabled={busy}>
          {isNew ? 'Make my account' : 'Sign in'}
        </button>
        <button
          type="button"
          className="quiet"
          onClick={() => {
            setNew(!isNew)
            setError('')
          }}
        >
          {isNew ? 'I have an account' : 'I am new here'}
        </button>
      </div>
    </form>
  )
}

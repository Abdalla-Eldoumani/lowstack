'use client'

import { useEffect, useState } from 'react'
import css from './Theme.module.css'

const CHOICES = [
  ['', 'As your device'],
  ['light', 'Light'],
  ['dark', 'Dark'],
] as const

export function Theme() {
  const [theme, setTheme] = useState('')
  useEffect(() => setTheme(document.documentElement.dataset.theme ?? ''), [])

  const choose = (to: string) => {
    setTheme(to)
    if (to) document.documentElement.dataset.theme = to
    else delete document.documentElement.dataset.theme
    try {
      localStorage.setItem('lowstack-theme', to)
    } catch {
      // A browser that keeps nothing still gets the theme for this visit.
    }
  }

  return (
    <fieldset className={css.theme}>
      <legend>Colours</legend>
      {CHOICES.map(([value, name]) => (
        <label key={value}>
          <input type="radio" name="theme" value={value} checked={theme === value} onChange={() => choose(value)} />
          {name}
        </label>
      ))}
    </fieldset>
  )
}

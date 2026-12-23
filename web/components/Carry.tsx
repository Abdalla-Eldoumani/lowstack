'use client'

import { put, take } from '@/lib/progress'
import { useState } from 'react'
import css from './Carry.module.css'

/** Moves what this browser remembers to another one, as a file. Lab computers often forget everything overnight. */
export function Carry() {
  const [said, setSaid] = useState('')
  const save = () => {
    const link = document.createElement('a')
    link.href = URL.createObjectURL(new Blob([take()], { type: 'application/json' }))
    link.download = 'lowstack-progress.json'
    link.click()
    setTimeout(() => URL.revokeObjectURL(link.href), 10_000)
    setSaid('')
  }
  const load = async (file: File | undefined) => {
    if (!file) return
    setSaid(put(await file.text()) ? 'Done. You can go on where you were.' : 'That file is not one of ours, so nothing has changed.')
  }
  return (
    <div className="flow">
      <p className={css.keys}>
        <button type="button" className="key second small" onClick={save}>
          Save my progress as a file
        </button>
        <label className={`key second small ${css.file}`}>
          <input
            type="file"
            accept="application/json,.json"
            onChange={(e) => {
              void load(e.target.files?.[0])
              e.target.value = ''
            }}
          />
          Go on from a file
        </label>
      </p>
      <p role="status">{said}</p>
    </div>
  )
}

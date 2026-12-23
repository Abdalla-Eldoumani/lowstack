'use client'

import { forget } from '@/lib/progress'
import { useState } from 'react'

/** Empties what this browser remembers, after asking once. */
export function Forget() {
  const [state, setState] = useState<'' | 'asked' | 'done'>('')
  if (state === 'done') return <p role="status">Done. This browser remembers nothing about your lessons any more.</p>
  return (
    <p>
      {state === 'asked' ? (
        <>
          <button
            type="button"
            className="key small"
            onClick={() => {
              forget()
              setState('done')
            }}
          >
            Yes, forget my progress and my programs
          </button>{' '}
          <button type="button" className="quiet" onClick={() => setState('')}>
            Keep them
          </button>
        </>
      ) : (
        <button type="button" className="key second small" onClick={() => setState('asked')}>
          Forget everything on this device
        </button>
      )}
    </p>
  )
}

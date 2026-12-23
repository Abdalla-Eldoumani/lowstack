'use client'

import { useScrolls } from '@/lib/useScrolls'
import { useRef } from 'react'

/** A table that may be wider than a phone. It scrolls in its own box, and the page does not. */
export function Wide({ label, children }: { label: string; children: React.ReactNode }) {
  const box = useRef<HTMLDivElement>(null)
  const keys = useScrolls(box)
  return (
    <div ref={box} style={{ overflowX: 'auto' }} role="group" aria-label={label} {...keys}>
      {children}
    </div>
  )
}

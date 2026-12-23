'use client'

import { ANY, colour, described, drawn, type Picture, SIDE } from '@/lib/screen'
import { useEffect, useMemo, useRef, useState } from 'react'
import css from './Screen.module.css'

/** How many pixels a dot gets in the canvas, the gap included. */
const DOT = 12

function useDrawing(picture: Picture) {
  const canvas = useRef<HTMLCanvasElement>(null)
  useEffect(() => {
    const c = canvas.current?.getContext('2d')
    if (!c) return
    c.fillStyle = '#000000'
    c.fillRect(0, 0, SIDE * DOT, SIDE * DOT)
    picture.forEach((v, i) => {
      if (v === ANY) return
      c.fillStyle = colour(v)[1]
      c.beginPath()
      c.roundRect((i % SIDE) * DOT + 1, Math.floor(i / SIDE) * DOT + 1, DOT - 2, DOT - 2, 3)
      c.fill()
    })
  }, [picture])
  return canvas
}

/** What the screen should show. Dots that do not matter are left out. */
export function Wanted({ rows }: { rows: string[] }) {
  const picture = useMemo(() => drawn(rows), [rows])
  const canvas = useDrawing(picture)
  return (
    <canvas
      ref={canvas}
      className={css.wanted}
      width={SIDE * DOT}
      height={SIDE * DOT}
      role="img"
      aria-label={`The picture that is wanted. ${described(picture).join('. ')}`}
    />
  )
}

/** The board's screen. */
export function Screen({ picture }: { picture: Picture }) {
  const canvas = useDrawing(picture)
  const [over, setOver] = useState<[number, number] | null>(null)
  const under = over ? (picture[over[0] * SIDE + over[1]] ?? 0) : 0
  const lit = picture.reduce((n, v) => n + (v & 15 ? 1 : 0), 0)
  const label = `A screen of ${SIDE} by ${SIDE} dots. ${lit === 0 ? 'All of them are black.' : `${lit} of them are lit.`}`
  return (
    <div className={css.screen}>
      <canvas
        ref={canvas}
        width={SIDE * DOT}
        height={SIDE * DOT}
        role="img"
        aria-label={label}
        onPointerMove={(e) => {
          const box = e.currentTarget.getBoundingClientRect()
          const at = (v: number, size: number) => Math.min(SIDE - 1, Math.max(0, Math.floor((v / size) * SIDE)))
          setOver([at(e.clientY - box.top, box.height), at(e.clientX - box.left, box.width)])
        }}
        onPointerLeave={() => setOver(null)}
      />
      <p aria-hidden="true">
        {over ? `SCREEN[${over[0]}][${over[1]}] is ${under}, ${colour(under)[0]}` : 'Point at a dot to see its number.'}
      </p>
      <Words picture={picture} />
    </div>
  )
}

/** The same picture for somebody who listens to the page. */
function Words({ picture }: { picture: Picture }) {
  const [open, setOpen] = useState(false)
  return (
    <details className="unseen" onToggle={(e) => setOpen(e.currentTarget.open)}>
      <summary>The picture in words</summary>
      {open && (
        <ul>
          {described(picture).map((l) => (
            <li key={l}>{l}</li>
          ))}
        </ul>
      )}
    </details>
  )
}

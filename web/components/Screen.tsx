'use client'

import { colour, described, type Picture, SIDE } from '@/lib/screen'
import { useEffect, useRef, useState } from 'react'
import css from './Screen.module.css'

/** How many pixels a dot gets in the canvas, the gap included. */
const DOT = 12

/** The board's screen, or a picture of what it should show. */
export function Screen({ picture, small }: { picture: Picture; small?: boolean }) {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [over, setOver] = useState<[number, number] | null>(null)
  useEffect(() => {
    const c = canvas.current?.getContext('2d')
    if (!c) return
    c.fillStyle = '#000000'
    c.fillRect(0, 0, SIDE * DOT, SIDE * DOT)
    picture.forEach((v, i) => {
      c.fillStyle = colour(v)[1]
      c.beginPath()
      c.roundRect((i % SIDE) * DOT + 1, Math.floor(i / SIDE) * DOT + 1, DOT - 2, DOT - 2, 3)
      c.fill()
    })
  }, [picture])

  const under = over ? (picture[over[0] * SIDE + over[1]] ?? 0) : 0
  const lit = picture.reduce((n, v) => n + (v & 15 ? 1 : 0), 0)
  const label = `A screen of ${SIDE} by ${SIDE} dots. ${lit === 0 ? 'All of them are black.' : `${lit} of them are lit.`}`
  if (small) return <canvas ref={canvas} className={css.small} width={SIDE * DOT} height={SIDE * DOT} role="img" aria-label={label} />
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

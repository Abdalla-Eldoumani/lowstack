'use client'

import { Rich } from '@/components/Rich'
import { barTop, bring } from '@/lib/bring'
import type { Lang } from '@/lib/engine'
import { useEffect, useRef } from 'react'
import css from './Frame.module.css'

interface Props {
  title: string
  text?: string
  /** The input of the run in question. */
  given?: React.ReactNode
  lang: Lang
  /** What there was to see, once it has been seen. */
  notice?: React.ReactNode
  /** What belongs to the text: the program it talks about, or the list of checks. */
  read?: React.ReactNode
  /** Where the reader does something: the question, the machine, the editor. */
  act?: React.ReactNode
  bar: React.ReactNode
  /** Move the reader here. Not on the first screen, which nobody asked to be moved to. */
  focus: boolean
  /** On a narrow screen the editor comes before its checks. */
  actFirst?: boolean
}

/** One screen of a lesson. What you read is on the left, what you do is on the right, and the job is at the bottom. */
export function Frame({ title, text, given, lang, notice, read, act, bar, focus, actFirst }: Props) {
  const heading = useRef<HTMLHeadingElement>(null)
  useEffect(() => {
    if (!focus) return
    window.scrollTo(0, 0)
    heading.current?.focus({ preventScroll: true })
  }, [focus])
  const note = useRef<HTMLDivElement>(null)
  const told = Boolean(notice)
  useEffect(() => {
    if (told && note.current) bring(note.current.closest('[data-scrolls]'), note.current, barTop())
  }, [told])

  const intro = (
    <div className={`${css.text} prose`}>
      <h2 ref={heading} tabIndex={-1}>
        {title}
      </h2>
      {text && <Rich text={text} lang={lang} />}
      {given}
      {notice && (
        <div ref={note} className={`${css.notice} prose`} role="status">
          {notice}
        </div>
      )}
    </div>
  )
  const side = read && <div className={css.read}>{read}</div>
  const work = act && <div className={css.act}>{act}</div>
  return (
    <>
      {actFirst ? (
        <div className={`${css.frame} ${css.desk}`}>
          {intro}
          {work}
          {side}
        </div>
      ) : (
        <div className={`${css.frame} ${act ? '' : css.alone}`}>
          <div className={css.left} data-scrolls>
            {intro}
            {side}
          </div>
          {work}
        </div>
      )}
      {bar}
    </>
  )
}

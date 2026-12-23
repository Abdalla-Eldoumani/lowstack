'use client'

import type { Outline } from '@/lib/course'
import { useSaved } from '@/lib/progress'
import { many } from '@/lib/words'
import Link from 'next/link'
import css from './sector.module.css'

/** The lessons of one stage, with a filled box in front of those that are done. */
export function StageLessons({ lessons }: { lessons: Outline[] }) {
  const saved = useSaved().lessons
  const left = lessons.filter((l) => !saved[l.id]?.done)
  return (
    <div className={css.lessons}>
      <h4>
        {left.length === lessons.length
          ? many(lessons.length, 'lesson')
          : left.length === 0
            ? 'You have done all of these lessons'
            : `${left.length} of ${many(lessons.length, 'lesson')} left`}
      </h4>
      <ul>
        {lessons.map((l) => (
          <li key={l.id} data-done={saved[l.id]?.done || undefined}>
            <Link href={`/learn/${l.id}/`}>
              {l.title}
              {saved[l.id]?.done && <span className="unseen"> (done)</span>}
            </Link>
          </li>
        ))}
      </ul>
    </div>
  )
}

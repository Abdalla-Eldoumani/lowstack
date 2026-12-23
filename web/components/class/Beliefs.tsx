import { Inline } from '@/components/Rich'
import { Says } from '@/components/Says'
import type { Taught } from '@/lib/course'
import type { Idea } from '@/lib/engine'
import Link from 'next/link'
import css from './Beliefs.module.css'

interface Props {
  ideas: { idea: Idea; students: number }[]
  of: number
  taught: Taught[]
}

/** The wrong ideas behind the answers of a class. One box for each student, and those who gave such an answer are filled. */
export function Beliefs({ ideas, of, taught }: Props) {
  const lesson = (id: string) => taught.find((t) => t.id === id)?.lesson
  return (
    <ul className={css.ideas}>
      {ideas.map(({ idea, students: n }) => {
        const about = lesson(idea.id)
        return (
          <li key={idea.id}>
            <Says idea={idea} />
            <span className={`${css.boxes} ${of > 60 ? css.many : ''}`} role="img" aria-label={`${n} of ${of} students`}>
              {Array.from({ length: of }, (_, i) => (
                <i key={i} className={i < n ? css.on : undefined} />
              ))}
            </span>
            <span>
              {n} of {of}. <Inline text={idea.truth} />
              {about && (
                <>
                  {' '}
                  The lesson about it: <Link href={`/learn/${about.id}/`}>{about.title}</Link>
                </>
              )}
            </span>
          </li>
        )
      })}
    </ul>
  )
}

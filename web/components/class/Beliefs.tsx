import { Inline } from '@/components/Rich'
import { Says } from '@/components/Says'
import type { Idea } from '@/lib/engine'
import css from './Beliefs.module.css'

/** The wrong ideas behind the answers of a class. One box for each student, and those who gave such an answer are filled. */
export function Beliefs({ ideas, of }: { ideas: { idea: Idea; students: number }[]; of: number }) {
  return (
    <ul className={css.ideas}>
      {ideas.map(({ idea, students: n }) => (
        <li key={idea.id}>
          <Says idea={idea} />
          <span className={`${css.boxes} ${of > 60 ? css.many : ''}`} role="img" aria-label={`${n} of ${of} students`}>
            {Array.from({ length: of }, (_, i) => (
              <i key={i} className={i < n ? css.on : undefined} />
            ))}
          </span>
          <span>
            {n} of {of}. <Inline text={idea.truth} />
          </span>
        </li>
      ))}
    </ul>
  )
}

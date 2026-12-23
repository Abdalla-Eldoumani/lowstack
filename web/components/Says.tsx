import { Inline } from '@/components/Rich'
import type { Idea } from '@/lib/engine'
import css from './Says.module.css'

/** A wrong idea, the way somebody would say it. */
export function Says({ idea }: { idea: Pick<Idea, 'says'> }) {
  return (
    <blockquote className={css.says}>
      <Inline text={idea.says} />
      <svg width="20" height="15" aria-hidden="true">
        <path d="M2 0v12L17 0" />
      </svg>
    </blockquote>
  )
}

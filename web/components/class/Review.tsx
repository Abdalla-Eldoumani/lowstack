import { Icon } from '@/components/Icon'
import { Inline, Said } from '@/components/Rich'
import type { Reviewed } from '@/lib/api'
import css from './Review.module.css'

/** Questions with what was answered and what the machine says. */
export function Review({ items }: { items: Reviewed[] }) {
  return (
    <ol className={css.review}>
      {items.map((r, i) => (
        <li key={i} className={r.right ? css.right : css.wrong}>
          <Icon name={r.right ? 'check' : 'cross'} title={r.right ? 'right' : 'not right'} size={26} />
          <div>
            <p className={css.prompt}>
              <Said text={r.question.prompt} />
            </p>
            <p>
              {r.given === null ? 'No answer. ' : r.right ? '' : `Answered ${r.given}. `}
              {r.right ? `Right: ${r.question.answer}.` : `The machine says ${r.question.answer}.`}
            </p>
            {r.idea && (
              <p>
                <q>
                  <Inline text={r.idea.says} />
                </q>{' '}
                <Inline text={r.idea.truth} />
              </p>
            )}
            <p>
              <Said text={r.question.why} />
            </p>
          </div>
        </li>
      ))}
    </ol>
  )
}

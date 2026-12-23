import type { Overview } from '@/lib/engine'
import css from './Cost.module.css'

const count = (n: number) => n.toLocaleString('en-CA')

/** How much work a run was, by the machine's own count. */
export function Cost({ work }: { work: Overview['work'] }) {
  return (
    <dl className={css.cost}>
      <div>
        <dt>Instructions</dt>
        <dd>{count(work.instructions)}</dd>
      </div>
      <div>
        <dt>Reads and writes</dt>
        <dd>{count(work.reads + work.writes)}</dd>
      </div>
      <div>
        <dt>Trips to memory</dt>
        <dd>{count(work.misses)}</dd>
      </div>
    </dl>
  )
}

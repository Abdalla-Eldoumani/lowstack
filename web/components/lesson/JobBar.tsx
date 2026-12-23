import { Icon, type IconName } from '@/components/Icon'
import css from './JobBar.module.css'

interface Props {
  /** What to do now, or how it went. */
  job: React.ReactNode
  mood?: 'good' | 'bad'
  /** The one button that moves things forward. */
  action: string
  act: () => void
  waiting?: boolean
  other?: { name: string; act: () => void }
  /** Do not read every change aloud. For a bar with a clock in it. */
  quiet?: boolean
}

const ICONS: Record<'good' | 'bad', IconName> = { good: 'check', bad: 'cross' }

/** Always at the bottom, always in the same shape: the task in words, and the button that does it. */
export function JobBar({ job, mood, action, act, waiting, other, quiet }: Props) {
  return (
    <div className={`${css.bar} ${mood ? css[mood] : ''}`} role="region" aria-label="What to do now" data-bar>
      <div className={css.row}>
        <div className={css.job} role={quiet ? undefined : 'status'}>
          {mood && <Icon name={ICONS[mood]} size={28} />}
          <p>{job}</p>
        </div>
        <div className={css.keys}>
          {other && (
            <button type="button" className={css.other} onClick={other.act}>
              {other.name}
            </button>
          )}
          <button type="button" className={css.main} onClick={act} aria-disabled={waiting}>
            {action}
          </button>
        </div>
      </div>
    </div>
  )
}

import type { End, Finding, Lang, Problem } from '@/lib/engine'
import css from './Findings.module.css'
import { Icon } from './Icon'

/** How a run ended, for the endings that need a word. */
export const ending = (end: End, lang: Lang): string | null => {
  switch (end.kind) {
    case 'exit':
      if (lang === 'asm') return `It ended with ${end.code} in a0.`
      return end.code === 0 ? null : `main returned ${end.code}. By custom, anything but 0 means that something went wrong.`
    case 'loop':
      return 'It was stopped, because it is going round the same loop for ever. Nothing in memory changes any more.'
    case 'steps':
      return 'It was stopped after 100,000 lines. That is as far as the picture goes.'
    case 'time':
      return 'It was stopped because its time was up.'
    case 'output':
      return 'It was stopped because it printed too much.'
    case 'input':
      return 'It waits for input. Type some in the field for input and run it again.'
    case 'fault':
    case 'idle':
      return null
  }
}

/** Where to look for what the compiler wrote into the program. */
export function noted(notes: Problem[]): string {
  const lines = [...new Set(notes.map((n) => n.line))]
  const last = lines.pop()
  if (lines.length === 0) return `The compiler has left a note under line ${last}.`
  return `The compiler has left notes under lines ${lines.join(', ')} and ${last}.`
}

/** What the machine noticed. An ordinary computer would have kept quiet about most of it. */
export function Findings({ findings, open }: { findings: Finding[]; open: (f: Finding) => void }) {
  if (findings.length === 0) return null
  return (
    <ul className={css.findings}>
      {findings.map((f, i) => (
        <li key={i} className={f.level === 'note' ? css.note : css.error}>
          <Icon name={f.level === 'note' ? 'link' : 'cross'} title={f.level === 'note' ? 'worth knowing' : 'mistake'} />
          <div>
            <p className={css.what}>
              {f.message}
              {f.times > 1 && ` This happened ${f.times} times.`}
            </p>
            <p>{f.detail}</p>
            {f.line > 0 && (
              <button type="button" className="quiet" onClick={() => open(f)}>
                Show me line {f.line} when it happens
              </button>
            )}
          </div>
        </li>
      ))}
    </ul>
  )
}

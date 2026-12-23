import css from './Given.module.css'

/** What a run was given: the call it began with, or what somebody types. Without it, nobody can say what the program does. */
export function Given({ call, stdin }: { call?: string | null; stdin?: string }) {
  if (!call && !stdin) return null
  const [, what, values] = /^(.*\))( with x = .*)$/s.exec(call ?? '') ?? [null, call, '']
  return (
    <div className={css.given}>
      {call && (
        <p>
          In this run, <code>{what}</code> is called{values}.
        </p>
      )}
      {stdin && (
        <>
          <p>In this run, somebody types:</p>
          <pre>{stdin.trimEnd()}</pre>
        </>
      )}
    </div>
  )
}

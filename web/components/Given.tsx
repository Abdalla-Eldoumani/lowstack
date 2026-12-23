import css from './Given.module.css'

/** What a run was given: the call it began with, or what somebody types. Without it, nobody can say what the program does. */
export function Given({ call, stdin }: { call?: string | null; stdin?: string }) {
  if (!call && !stdin) return null
  return (
    <div className={css.given}>
      {call && (
        <p>
          In this run, <code>{call}</code> is called.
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

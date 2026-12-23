import css from './Panel.module.css'

/** A part of the machine with its name on it. */
export function Panel({ name, aside, children, flush }: {
  name: string
  aside?: React.ReactNode
  children: React.ReactNode
  flush?: boolean
}) {
  return (
    <section className={css.panel} aria-label={name}>
      <header className={css.head}>
        <h3>{name}</h3>
        {aside && <div className={css.aside}>{aside}</div>}
      </header>
      <div className={flush ? css.flush : css.body}>{children}</div>
    </section>
  )
}

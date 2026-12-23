import { Dots } from '@/components/Dots'
import { Inline } from '@/components/Rich'
import { course, outline } from '@/lib/content'
import type { Metadata } from 'next'
import Link from 'next/link'
import { notFound } from 'next/navigation'
import css from './sector.module.css'
import { StageLessons } from './StageLessons'

type Props = { params: Promise<{ sector: string }> }

export const dynamicParams = false
export const generateStaticParams = () => course.sectors.map((s) => ({ sector: s.id }))

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { sector: id } = await params
  const s = course.sectors.find((x) => x.id === id)
  return { title: s?.title, description: s && `${s.short} What to learn in which order, what to build, and what employers ask for.` }
}

const date = (iso: string) => new Date(`${iso}T12:00:00Z`).toLocaleDateString('en-CA', { day: 'numeric', month: 'long', year: 'numeric' })

export default async function Page({ params }: Props) {
  const { sector: id } = await params
  const s = course.sectors.find((x) => x.id === id)
  if (!s) notFound()
  const { asked } = s
  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <div>
          <p className={css.back}>
            <Link href="/roadmaps/">All roadmaps</Link>
          </p>
          <div className={css.name}>
            <Dots rows={s.picture} />
            <h1>{s.title}</h1>
          </div>
          <p className={css.what}>
            <Inline text={s.what} />
          </p>
        </div>
        <div className={css.day}>
          <h2>On an ordinary day</h2>
          <ul>
            {s.day.map((d) => (
              <li key={d}>
                <Inline text={d} />
              </li>
            ))}
          </ul>
        </div>
      </header>

      <section className={css.asked} aria-labelledby="asked">
        <h2 id="asked">What {asked.postings} job postings ask for</h2>
        <dl>
          {asked.skills.map(([name, n]) => (
            <div key={name}>
              <dt>{name}</dt>
              <dd style={{ '--share': n / asked.postings } as React.CSSProperties}>
                <span>{n}</span>
              </dd>
            </div>
          ))}
        </dl>
        <div className="prose">
          <p>
            <Inline text={asked.reading} />
          </p>
          <p className={css.soft}>
            Counted on {date(asked.counted)}, on the public job boards of {asked.companies} companies. Only {asked.canada} of the{' '}
            {asked.postings} postings were in Canada, so this shows what the field asks for, and not how many jobs there are near you.
          </p>
        </div>
      </section>

      <section aria-labelledby="stages">
        <h2 id="stages">In this order</h2>
        <ol className={css.stages}>
          {s.stages.map((stage, i) => (
            <li key={stage.title}>
              <span className={css.number} aria-hidden="true">
                {i + 1}
              </span>
              <div className={css.stage}>
                <h3>{stage.title}</h3>
                <p>
                  <Inline text={stage.why} />
                </p>
                {stage.lessons.length > 0 && (
                  <StageLessons lessons={stage.lessons.flatMap((id) => outline.find((l) => l.id === id) ?? [])} />
                )}
                {stage.elsewhere.length > 0 && (
                  <ul className={css.elsewhere}>
                    {stage.elsewhere.map((e) => (
                      <li key={e.url}>
                        {e.topic}: <a href={e.url}>{e.source}</a>
                      </li>
                    ))}
                  </ul>
                )}
                <div className={css.build}>
                  <h4>Build this</h4>
                  <p>
                    <Inline text={stage.build} />
                  </p>
                </div>
              </div>
            </li>
          ))}
        </ol>
      </section>

      <section className={css.honest} aria-labelledby="honest">
        <h2 id="honest">What we cannot teach you</h2>
        <p>
          <Inline text={s.honest} />
        </p>
      </section>

      {asked.seen.length > 0 && (
        <section className={css.seen} aria-labelledby="seen">
          <h2 id="seen">Openings for beginners we saw while counting</h2>
          <ul>
            {asked.seen.map((p) => (
              <li key={p.url}>
                <a href={p.url}>{p.title}</a>, {p.company}, {p.place}
              </li>
            ))}
          </ul>
          <p className={css.soft}>Postings disappear when somebody is hired, so a link may lead nowhere by now.</p>
        </section>
      )}

      <nav className={css.others} aria-labelledby="others">
        <h2 id="others">The other roadmaps</h2>
        <ul>
          {course.sectors
            .filter((o) => o.id !== s.id)
            .map((o) => (
              <li key={o.id}>
                <Dots rows={o.picture} />
                <Link href={`/roadmaps/${o.id}/`}>{o.title}</Link>
              </li>
            ))}
        </ul>
      </nav>
    </main>
  )
}

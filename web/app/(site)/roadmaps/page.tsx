import { course } from '@/lib/content'
import { Wide } from '@/components/Wide'
import Link from 'next/link'
import css from './roadmaps.module.css'

export const metadata = {
  title: 'Roadmaps',
  description: 'Four kinds of work that need C, memory and assembly: what they ask for, in which order to learn it, and what to build.',
}

/** Names of skills stand in the middle of a sentence here, so only real names keep their capital. */
const inText = (name: string) => (/^(Linux|Python|Rust|Go|C|C\+\+)$/.test(name) ? name : name.charAt(0).toLowerCase() + name.slice(1))

export default function Page() {
  const { sectors } = course
  const first = sectors[0]
  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <h1>Where this leads</h1>
        <div className="prose">
          <p>
            Four kinds of work start from what is taught here, and they part ways soon after. Each roadmap says what the work is like, what
            to learn in which order, and what to build so that you have something to show. Where our lessons end, it names the books and
            courses we would use ourselves.
          </p>
        </div>
      </header>

      <ul className={css.list}>
        {sectors.map((s) => (
          <li key={s.id}>
            <h2>
              <Link href={`/roadmaps/${s.id}/`}>{s.title}</Link>
            </h2>
            <p>{s.short}</p>
            <p className={css.soft}>
              {s.stages.length} stages. Asked for most:{' '}
              {s.asked.skills
                .slice(0, 3)
                .map(([name]) => inText(name))
                .join(', ')}
              .
            </p>
          </li>
        ))}
      </ul>

      <section className={css.compare} aria-labelledby="compare">
        <div className="prose">
          <h2 id="compare">What the four ask for</h2>
          <p>
            We counted words in the job postings of 75 companies, taken from public job boards on 22 December 2026. The numbers are the
            share of postings in each field that name the skill. A few postings belong to two fields and count in both.
          </p>
        </div>
        <Wide label="What each sector asks for">
          <table>
            <thead>
              <tr>
                <th scope="col">
                  <span className="unseen">Skill</span>
                </th>
                {sectors.map((s) => (
                  <th key={s.id} scope="col">
                    {s.title}
                    <small>{s.asked.postings} postings</small>
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {first?.asked.common.map(([name], row) => (
                <tr key={name}>
                  <th scope="row">{name}</th>
                  {sectors.map((s) => {
                    const share = Math.round((100 * (s.asked.common[row]?.[1] ?? 0)) / s.asked.postings)
                    return (
                      <td key={s.id} style={{ '--share': `${share}%` } as React.CSSProperties}>
                        <span>{share}%</span>
                      </td>
                    )
                  })}
                </tr>
              ))}
            </tbody>
          </table>
        </Wide>
        <div className="prose">
          <p>
            Look at the last row. Almost nobody asks for assembly by name. It is in our lessons anyway, because it is what you see when a
            program crashes, and what you read when you want to know what the compiler really did.
          </p>
        </div>
      </section>
    </main>
  )
}

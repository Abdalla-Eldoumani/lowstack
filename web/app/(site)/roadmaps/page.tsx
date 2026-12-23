import { Dots } from '@/components/Dots'
import { Wide } from '@/components/Wide'
import { course } from '@/lib/content'
import Link from 'next/link'
import css from './roadmaps.module.css'

const { sectors } = course

export const metadata = {
  title: 'Roadmaps',
  description: `${sectors.length} kinds of work that start from C, memory and assembly: what they ask for, in which order to learn it, and what to build.`,
}

/** All fields together. A posting that belongs to two of them is counted once here. */
const COUNTED = { seen: 20_580, boards: 185, kept: 883, companies: 120, canada: 59, on: '23 December 2026' }

/** Names of skills stand in the middle of a sentence here, so only real names keep their capital. */
const inText = (name: string) =>
  /^(Linux|Python|Rust|Go|C|C\+\+|Verilog|TCP|Kubernetes|Unreal|Unity)\b/.test(name) ? name : name.charAt(0).toLowerCase() + name.slice(1)

const words = ['no', 'one', 'two', 'three', 'four', 'five', 'six', 'seven', 'eight', 'nine', 'ten', 'eleven', 'twelve']
const count = (n: number) => words[n] ?? String(n)

export default function Page() {
  const amount = count(sectors.length)
  return (
    <main id="main" className={`page ${css.main}`}>
      <header className={css.head}>
        <h1>Where this leads</h1>
        <div className="prose">
          <p>
            {amount.charAt(0).toUpperCase() + amount.slice(1)} kinds of work start from what is taught here. Each roadmap says what the work
            is like, what to learn in which order, and what to build so that you have something to show. Where our lessons end, it names the
            books and courses we would use ourselves.
          </p>
        </div>
      </header>

      <ul className={css.list}>
        {sectors.map((s) => (
          <li key={s.id}>
            <Dots rows={s.picture} />
            <div>
              <h2>
                <Link href={`/roadmaps/${s.id}/`}>{s.title}</Link>
              </h2>
              <p>{s.short}</p>
              <p className={css.soft}>
                Asked for most:{' '}
                {s.asked.skills
                  .filter(([name]) => !name.startsWith('US persons'))
                  .slice(0, 3)
                  .map(([name]) => inText(name))
                  .join(', ')}
              </p>
            </div>
          </li>
        ))}
      </ul>

      <section className={css.compare} aria-labelledby="compare">
        <div className="prose">
          <h2 id="compare">What they ask for</h2>
          <p>
            On {COUNTED.on} we went through {COUNTED.seen.toLocaleString('en-CA')} job postings on the public boards of {COUNTED.boards}{' '}
            companies and kept the {COUNTED.kept} that belong to one of these fields. They come from {COUNTED.companies} companies. We left
            out trading firms and makers of weapons. The numbers are the share of postings in a field that name the language, and a posting
            that belongs to two fields counts in both.
          </p>
        </div>
        <Wide label="What each field asks for">
          <table>
            <thead>
              <tr>
                <th scope="col">Field</th>
                {sectors[0]?.asked.common.map(([name]) => (
                  <th key={name} scope="col">
                    {name}
                  </th>
                ))}
              </tr>
            </thead>
            <tbody>
              {sectors.map((s) => (
                <tr key={s.id}>
                  <th scope="row">
                    {s.title}
                    <small>{s.asked.postings} postings</small>
                  </th>
                  {s.asked.common.map(([name, n]) => {
                    const share = Math.round((100 * n) / s.asked.postings)
                    return (
                      <td key={name} style={{ '--share': `${share}%` } as React.CSSProperties}>
                        {share}%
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
            Look at the last column. Almost nobody asks for assembly by name. It is in our lessons anyway, because it is what you see when a
            program crashes, and what you read when you want to know what the compiler really did.
          </p>
          <p>
            Only {COUNTED.canada} of the {COUNTED.kept} postings were in Canada, so this shows what the fields ask for, and not how many
            jobs there are near you.
          </p>
        </div>
      </section>
    </main>
  )
}

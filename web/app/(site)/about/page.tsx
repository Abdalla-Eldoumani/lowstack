import { CODE } from '@/components/Contact'
import css from '@/components/Prose.module.css'
import { inOrder } from '@/lib/content'
import Link from 'next/link'

export const metadata = {
  title: 'How it works',
  description: 'What the machine in Lowstack is, how it differs from your own computer, and where the facts in the lessons come from.',
}

export default function Page() {
  const facts = inOrder.flatMap((l) => l.source.map((s) => ({ ...s, lesson: l })))
  return (
    <main id="main" className={`page ${css.text}`}>
      <h1>How it works</h1>
      <p>
        There is a small computer inside this page. It has 64 kilobytes of memory and understands RISC-V, an instruction set that anybody
        may use, and that several Canadian universities teach. A compiler turns your C into its instructions, and then it runs them and
        writes down every change it makes. That is why you can go backwards, and why it can say where a value came from.
      </p>
      <p>
        All of it is written in Rust and runs in your browser as WebAssembly. Nothing you type is sent anywhere, unless you hand it in to a
        class. It is checked against GCC: the same programs are compiled with both and have to print the same thing. You can{' '}
        <a href={CODE}>read the code</a>.
      </p>

      <h2>How it knows which idea a wrong answer comes from</h2>
      <p>
        For many wrong ideas we have written down what a program would do if they were true. A function that can change what is passed to
        it. An array that ends where it says. When a question is asked, the program is run once the way C works and once for each idea that
        could matter. If an idea is only about one line, such as what <code>p + 1</code> means, only that line is worked out again. When
        your answer is one of the results, you are shown the idea it belongs to.
      </p>

      <h2>Where it differs from your computer</h2>
      <ul>
        <li>
          An <code>int</code>, a <code>long</code> and every pointer have 32 bits. Addresses have four hex digits, because there is no more
          memory than that.
        </li>
        <li>
          <code>char</code> is signed, as it is with GCC on a PC. GCC for RISC-V makes it unsigned.
        </li>
        <li>
          The arguments of a call are worked out from left to right. GCC on a PC often starts at the right end. C allows both, so there is a
          note on every line where it makes a difference.
        </li>
        <li>Memory that nobody has set holds leftovers, as it does on a real machine, but always the same ones.</li>
        <li>
          A mistake in memory is reported when it happens. Your computer keeps quiet about most of them, and lets you find out on the day
          before the deadline.
        </li>
        <li>One instruction takes one microsecond on the board, and reading a button takes fifty.</li>
        <li>There is no 64-bit integer, and there are no files or threads. The size of an array has to be a constant.</li>
      </ul>

      <h2>Where the facts come from</h2>
      <p>Whenever a lesson tells a story from the real world, we looked for the original source and kept the link.</p>
      <ul>
        {facts.map((f) => (
          <li key={`${f.lesson.id}${f.url}${f.fact}`}>
            {f.fact} <a href={f.url}>{f.from}</a>, in <Link href={`/learn/${f.lesson.id}/`}>{f.lesson.title}</Link>
          </li>
        ))}
      </ul>

      <h2>Made with</h2>
      <p>
        The typeface is <a href="https://www.recursive.design/">Recursive</a> by Stephen Nixon and Arrow Type, under the SIL Open Font
        Licence. It can be both the voice of a machine and the voice of a person, and here it is both. The colours of the wires are those of
        a ribbon cable, which follow the colour code of resistors: brown, red, orange, yellow, green, blue, violet, grey, white, black.
      </p>
    </main>
  )
}

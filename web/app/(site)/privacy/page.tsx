import { Carry } from '@/components/Carry'
import { Forget } from '@/components/Forget'
import css from '@/components/Prose.module.css'
import Link from 'next/link'

export const metadata = {
  title: 'Privacy',
  description: 'What stays in your browser, what the server keeps when you join a class, and how to get rid of both.',
}

export default function Page() {
  return (
    <main id="main" className={`page ${css.text}`}>
      <h1>Privacy</h1>
      <p>
        You can use the lessons, the practice and your own code without telling us who you are. Programs run in your browser. There are no
        advertisements, no trackers and no statistics about visitors, and no page loads anything from another company.
      </p>

      <h2 id="device">What your browser keeps</h2>
      <p>
        The lessons you have done, the ideas that have caught you, and the programs you have written. It is stored on this device and never
        sent. If you clear the data of this site, it is gone, and nobody can bring it back.
      </p>
      <p>
        Many computers in labs forget everything when you sign out. You can take your progress with you as a file, and go on from it
        somewhere else.
      </p>
      <Carry />
      <Forget />

      <h2>What the server keeps, if you join a class</h2>
      <table>
        <tbody>
          <tr>
            <th scope="row">Your name and email</th>
            <td>so that your instructor knows whose work it is</td>
          </tr>
          <tr>
            <th scope="row">A scrambled form of your password</th>
            <td>from which nobody can work out the password, ourselves included</td>
          </tr>
          <tr>
            <th scope="row">The programs you hand in</th>
            <td>with the results of the tests</td>
          </tr>
          <tr>
            <th scope="row">Your answers in lab checks</th>
            <td>with the time, and the idea behind a wrong one if there is one</td>
          </tr>
          <tr>
            <th scope="row">More time in lab checks</th>
            <td>if your instructor gives it to you: how much, and never why</td>
          </tr>
          <tr>
            <th scope="row">One cookie</th>
            <td>that keeps you signed in for 30 days</td>
          </tr>
        </tbody>
      </table>
      <p>
        Your instructor sees all of this except the password. Other students see none of it. No program and no answer is given to an AI
        model, ours or anybody else’s.
      </p>
      <p>
        On <Link href="/class/">your classes</Link> you can download everything the server knows about you, and you can delete your account.
        Everything goes with it, straight away. Backups are kept for a while longer, and are overwritten in turn.
      </p>
    </main>
  )
}

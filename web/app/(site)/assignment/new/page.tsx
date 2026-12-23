import { inOrder } from '@/lib/content'
import { NewAssignment, type Task } from './NewAssignment'

export const metadata = { title: 'New assignment', robots: { index: false } }

/** Every task in the lessons can be set as an assignment. */
const tasks = inOrder.flatMap((l) =>
  l.step.flatMap((s): Task[] =>
    s.kind === 'write' && !s.open
      ? [{ from: l.title, title: s.title, text: s.text, start: s.start, solution: s.solution, exercise: s.exercise }]
      : [],
  ),
)

export default function Page() {
  return <NewAssignment tasks={tasks} />
}

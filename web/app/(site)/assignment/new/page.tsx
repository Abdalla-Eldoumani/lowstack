import { course, inOrder } from '@/lib/content'
import { TOPICS } from '@/lib/practice'
import { NewAssignment, type Task } from './NewAssignment'

export const metadata = { title: 'New assignment', robots: { index: false } }

/** Everything there is to write on this site can be set as an assignment. */
const tasks: Task[] = [
  ...inOrder.flatMap((l) => {
    const group = course.units.find((u) => u.lessons.includes(l.id))?.title ?? ''
    return l.step.flatMap((s): Task[] =>
      s.kind === 'write' && !s.open
        ? [
            {
              group,
              name: `${l.title}: ${s.title}`,
              title: s.title,
              text: s.text,
              start: s.start,
              solution: s.solution,
              exercise: s.exercise,
            },
          ]
        : [],
    )
  }),
  ...course.problems.map((p) => ({
    group: `Small problems: ${TOPICS[p.topic]?.name}`,
    name: p.title,
    title: p.title,
    text: p.text,
    start: p.start,
    solution: p.solution,
    exercise: p.exercise,
  })),
]

export default function Page() {
  return <NewAssignment tasks={tasks} />
}

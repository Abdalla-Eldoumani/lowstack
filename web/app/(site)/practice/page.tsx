import { course, ideas } from '@/lib/content'
import { Practice } from './Practice'

export const metadata = {
  title: 'Practice',
  description: 'Short questions about small programs. What you got wrong comes back first, with other names and numbers.',
}

export default function Page() {
  const count = Object.fromEntries(
    [...new Set(course.drills.map((d) => d.topic))].map((t) => [t, course.drills.filter((d) => d.topic === t).length]),
  )
  return <Practice count={count} ideas={ideas} />
}

import { course, ideas, listed } from '@/lib/content'
import { Practice } from './Practice'

export const metadata = {
  title: 'Practice',
  description:
    'Questions about small programs, and small programs to write. What you got wrong comes back first, with other names and numbers.',
}

export default function Page() {
  const kinds: Record<string, number> = {}
  for (const d of course.drills) kinds[d.topic] = (kinds[d.topic] ?? 0) + 1
  return <Practice kinds={kinds} problems={listed} ideas={ideas} />
}

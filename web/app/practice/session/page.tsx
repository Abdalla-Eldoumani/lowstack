import { course, ideas } from '@/lib/content'
import { Session } from './Session'

export const metadata = { title: 'Practice session', robots: { index: false } }

export default function Page() {
  return <Session drills={course.drills} ideas={ideas} />
}

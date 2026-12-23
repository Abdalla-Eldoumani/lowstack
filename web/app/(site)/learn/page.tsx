import { course, outline } from '@/lib/content'
import { Lessons } from './Lessons'

export const metadata = {
  title: 'Lessons',
  description: 'Thirty-one short lessons, from your first pointer to a program that is hard to break into.',
}

export default function Page() {
  return <Lessons units={course.units} outline={outline} />
}

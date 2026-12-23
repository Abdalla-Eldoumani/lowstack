import { course, outline } from '@/lib/content'
import { Lessons } from './Lessons'

export const metadata = {
  title: 'Lessons',
  description: `${outline.length} short lessons, from your first pointer to games, networks, robots and the inside of a processor.`,
}

export default function Page() {
  return <Lessons units={course.units} outline={outline} />
}

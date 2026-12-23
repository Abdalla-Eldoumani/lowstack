import { ideas } from '@/lib/content'
import { Assignment } from './Assignment'

export const metadata = { title: 'Assignment', robots: { index: false } }

export default function Page() {
  return <Assignment taught={ideas} />
}

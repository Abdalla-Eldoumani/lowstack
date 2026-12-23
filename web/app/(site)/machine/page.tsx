import { course } from '@/lib/content'
import { Workshop } from './Workshop'

export const metadata = {
  title: 'Your own code',
  description: 'Paste a C or RISC-V program, run it, and look at every value it ever held. Nothing leaves your browser.',
}

export default function Page() {
  return <Workshop examples={course.examples} />
}

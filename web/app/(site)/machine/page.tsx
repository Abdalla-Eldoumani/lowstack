import { course } from '@/lib/content'
import { type Example, Workshop } from './Workshop'

export const metadata = {
  title: 'Your own code',
  description: 'Paste a C or RISC-V program, run it, and look at every value it ever held. Nothing leaves your browser.',
}

/** Programs from the lessons that are worth a second look on their own. */
const WORTH: [lesson: string, program: string, name: string][] = [
  ['lists', 'three', 'A linked list'],
  ['recursion', 'sum', 'A function that calls itself'],
  ['past-the-end', 'ledger', 'A loop that goes one too far'],
  ['heap', 'grow', 'realloc moves a block'],
  ['dangling', 'taken', 'A pointer to memory that was given back'],
  ['strings', 'letters', 'A string with its last byte'],
  ['small-numbers', 'mixed', 'Signed meets unsigned'],
  ['fractions', 'mean', 'A mean that loses its half'],
  ['walk-array', 'total', 'Assembly: a loop over an array'],
  ['keep-promises', 'kept', 'Assembly: a call that keeps its promises'],
  ['two-things', 'sleepy', 'The board: a light and a button'],
]

const examples = WORTH.flatMap(([lesson, program, name]): Example[] => {
  const l = course.lessons.find((x) => x.id === lesson)
  const source = l?.programs[program]
  if (!l || !source) throw new Error(`there is no program ${program} in ${lesson}`)
  return [{ name, lang: l.lang, source }]
})

export default function Page() {
  return <Workshop examples={examples} />
}

// Only for pages that are built ahead of time. Importing this in the browser would send everybody
// the whole course.

import data from '@/generated/course.json'
import ideaList from '@/generated/ideas.json'
import type { Course, Lesson, Outline } from './course'
import type { Idea } from './engine'

export const course = data as unknown as Course
export const ideas = ideaList as Idea[]

/** Every lesson in the order in which the units teach them. */
export const inOrder: Lesson[] = course.units.flatMap((u) =>
  u.lessons.map((id) => {
    const lesson = course.lessons.find((l) => l.id === id)
    if (!lesson) throw new Error(`there is no lesson ${id}`)
    return lesson
  }),
)

export const outline: Outline[] = inOrder.map((l) => ({
  id: l.id,
  title: l.title,
  minutes: l.minutes,
  can: l.can,
  steps: l.step.length,
  lang: l.lang,
  unit: course.units.find((u) => u.lessons.includes(l.id))?.id ?? '',
}))

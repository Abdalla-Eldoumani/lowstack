// Only for pages that are built ahead of time. Importing this in the browser would send everybody
// the whole course.

import data from '@/generated/course.json'
import ideaList from '@/generated/ideas.json'
import type { Course, Lesson, Listed, Named, Outline, Taught } from './course'
import type { Idea } from './engine'

export const course = data as unknown as Course
export const ideas: Taught[] = (ideaList as Idea[]).map((idea) => {
  const lesson = course.lessons.find((l) => l.ideas.includes(idea.id))
  return lesson ? { ...idea, lesson: { id: lesson.id, title: lesson.title } } : idea
})

export const named = (ids: string[]): Named[] =>
  ids.flatMap((id) => course.lessons.find((l) => l.id === id) ?? []).map(({ id, title }) => ({ id, title }))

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
  terms: l.terms,
  after: l.after,
}))

/** The small problems without their code, the easy ones of every topic first. */
export const listed: Listed[] = course.problems
  .map(({ id, after, topic, level, title }) => ({ id, after, topic, level, title }))
  .sort((a, b) => a.level - b.level)

// The course as the checker in course/ wrote it. Every question in it was answered by the machine
// and every solution passed its own checks, or there would be no file to read.

import type { Ask, Exercise, Idea, Inputs, Lang, Question } from './engine'

export interface Stop {
  line: number
  time: number
}

export type Panel = 'none' | 'assembly' | 'bits' | 'bytes' | 'work'

export type Step =
  | { kind: 'read'; title: string; text: string; program?: string; at?: Stop; panel: Panel }
  | { kind: 'predict'; title: string; text: string; program: string; ask: Ask; note: string; question: Question }
  | {
      kind: 'watch'
      title: string
      text: string
      program: string
      from?: Stop
      until: Stop
      notice: string
      inputs: Inputs
      millis: number
      panel: Panel
    }
  | {
      kind: 'write'
      title: string
      text: string
      start: string
      solution: string
      exercise: Exercise
      hints: string[]
      note: string
      open: boolean
    }
  | { kind: 'own'; title: string; text: string; count: number }

export interface Lesson {
  id: string
  title: string
  minutes: number
  can: string
  ideas: string[]
  after: string[]
  lang: Lang
  programs: Record<string, string>
  step: Step[]
  source: { fact: string; from: string; url: string }[]
}

/** A wrong idea, and the lesson that takes it apart, if there is one. */
export interface Taught extends Idea {
  lesson?: { id: string; title: string }
}

export interface Unit {
  id: string
  title: string
  intro: string
  lessons: string[]
}

export interface Drill {
  id: string
  topic: string
  idea: string
  lang: Lang
  ask: Ask
  code: string
  fill: Record<string, string[]>
}

export interface Sector {
  id: string
  title: string
  short: string
  what: string
  day: string[]
  stages: {
    title: string
    why: string
    lessons: string[]
    elsewhere: { topic: string; source: string; url: string }[]
    build: string
  }[]
  asked: {
    postings: number
    companies: number
    canada: number
    counted: string
    reading: string
    skills: [string, number][]
    /** The same few for every field, in the same order. */
    common: [string, number][]
    seen: { title: string; company: string; place: string; url: string }[]
  }
  honest: string
}

export interface Course {
  units: Unit[]
  lessons: Lesson[]
  drills: Drill[]
  sectors: Sector[]
}

/** What a list of lessons needs to know, without their contents. */
export interface Outline {
  id: string
  title: string
  minutes: number
  can: string
  steps: number
  lang: Lang
  unit: string
}

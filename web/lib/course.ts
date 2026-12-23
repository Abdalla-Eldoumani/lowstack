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
      /** Where to look while it runs: at the lines, or by the clock at the lights or the screen. */
      eye: 'lines' | 'lights' | 'screen'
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
  /** What the same things are called in textbooks and course outlines. */
  terms: string[]
  ideas: string[]
  after: string[]
  lang: Lang
  programs: Record<string, string>
  step: Step[]
  source: { fact: string; from: string; url: string }[]
}

/** A wrong idea, and the lesson that takes it apart, if there is one. */
export interface Taught extends Idea {
  lesson?: Named
}

export interface Unit {
  id: string
  title: string
  intro: string
  /** Everything else stands on it, so it comes first. */
  ground: boolean
  lessons: string[]
}

/** A small program to write, without a lesson around it. */
export interface Problem {
  id: string
  /** The lesson after which you know everything that it takes. */
  after: string
  topic: string
  /** 1 is a few lines, 2 takes some thought, 3 needs an idea. */
  level: 1 | 2 | 3
  title: string
  text: string
  start: string
  solution: string
  exercise: Exercise
  hints: string[]
}
export type Listed = Pick<Problem, 'id' | 'after' | 'topic' | 'level' | 'title'>

/** Enough of a lesson to link to it. */
export type Named = Pick<Lesson, 'id' | 'title'>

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
  /** 16 rows of 16 dots in the colours of the board's screen. */
  picture: string[]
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

/** A program to load on the page for people's own code. */
export interface Example {
  name: string
  group: string
  lang: Lang
  code: string
}

export interface Course {
  units: Unit[]
  lessons: Lesson[]
  drills: Drill[]
  problems: Problem[]
  sectors: Sector[]
  examples: Example[]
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
  terms: string[]
  /** The lessons it takes for granted. */
  after: string[]
}

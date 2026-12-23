// The engine, typed. It is Rust compiled to WebAssembly, loaded the first time a page needs it.
// Everything crosses the border as JSON; the shapes here mirror the structs in engine/src.

import init, * as wasm from '@/generated/engine.js'

export type Lang = 'c' | 'asm'

export interface Problem {
  line: number
  col: number
  len: number
  message: string
  hint?: string
}

export interface Call {
  name: string
  args: (number | number[] | string)[]
}

export interface Inputs {
  stdin?: string
  /** The words after the name of the program on a command line. */
  args?: string[]
  wait?: boolean
  events?: { ms: number; buttons?: number; sensor?: number }[]
  /** Something outside the board that the lights act on and the sensor measures. */
  world?: { kind: 'room' | 'cart' } & Record<string, unknown>
  call?: Call | null
  trial?: Call | null
}

export type End = { kind: 'exit'; code: number } | { kind: 'fault' | 'loop' | 'idle' | 'steps' | 'time' | 'output' | 'input' }

export interface Finding {
  kind: string
  level: 'stop' | 'error' | 'note'
  step: number
  line: number
  col: number
  len: number
  message: string
  detail: string
  at?: [number, number]
  times: number
}

export interface Scope {
  func: string
  from: number
  to: number
  names: string[]
}

export interface Overview {
  steps: number
  end: End
  findings: Finding[]
  output: string
  /** Microseconds and what the LEDs show from then on. */
  pins: [number, number][]
  /** What there was to measure, where a program can change it: milliseconds and the value from then on. */
  levels: [number, number][]
  micros: number
  board: boolean
  /** Whether the program draws. */
  screen: boolean
  /** What it cost. Misses are the reads and writes that had to go all the way to memory. */
  work: { instructions: number; reads: number; writes: number; misses: number }
  scopes: Scope[]
  /** How the run began, such as `largest({3, 9}, 2)`, when it did not begin at main. */
  call: string | null
}

export interface Points {
  addr: number
  state: 'ok' | 'null' | 'end' | 'dead' | 'wild'
  to: string
}

export interface Cell {
  path: string
  addr: number
  size: number
  value: string
  set: boolean
  changed: boolean
  points?: Points
}

export interface Variable {
  id: string
  name: string
  ty: string
  addr: number
  size: number
  cells: Cell[]
  /** How many more elements there are than cells. */
  more: number
  text?: string
  /** A word next to the box. */
  note?: string
  param: boolean
  /** The line of the malloc that made it. Without one, it was there before the program began. */
  line?: number
}

export interface Frame {
  id: number
  name: string
  vars: Variable[]
  line: number
}

export interface Register {
  name: string
  value: number
  /** The number with a fraction that a floating-point register holds. */
  real?: string
  /** False for what was left in it before the program began. */
  set: boolean
  /** For ra: the line that `ret` goes back to. */
  note?: string
  changed: boolean
  points?: Points
}

export interface State {
  step: number
  line: number
  col: number
  len: number
  func: string
  frames: Frame[]
  globals: Variable[]
  heap: Variable[]
  regs: Register[]
  stack: Cell[]
  pc: number
  printed: number
  micros: number
  leds: number
  /** What the step before this one did, in words. */
  story: string
  findings: number[]
  done: boolean
}

/** Step, text, whether it holds a value, the lanes it was made from, the lane it points to. */
export type Change = [number, string, boolean, string[], string | null]

export interface Lane {
  id: string
  name: string
  func: string
  from: number
  to: number
  changes: Change[]
}

export interface StackBytes {
  addr: number
  func: string
  owner: string
  bytes: (number | null)[]
}

export type AskKind =
  | 'value'
  | 'target'
  | 'changes'
  | 'caller'
  | 'next'
  | 'times'
  | 'prints'
  | 'address'
  | 'byte'
  | 'size'
  | 'depth'
  | 'culprit'
  | 'returns'

export interface Ask {
  kind?: AskKind
  line: number
  time?: number
  name?: string
}

export interface Question {
  kind: AskKind
  form: 'choice' | 'number' | 'text' | 'line'
  /** Only the code may be shown while it is asked. */
  blind: boolean
  prompt: string
  line: number
  step: number
  shows: number
  answer: string
  wrong: { text: string; idea?: string }[]
  why: string
}

export interface Idea {
  id: string
  says: string
  truth: string
}

export interface Verdict {
  right: boolean
  idea?: Idea
}

export interface Check {
  name: string
  kind: string
  /** For lights: the moments a check looks at, and what it expects. */
  at?: [number, number][]
  /** For the screen: the moment, and the picture, with a digit for every dot. */
  ms?: number
  rows?: string[]
  /** What it runs, if it needs a run of its own. */
  call?: Call
  stdin?: string
}

export interface Exercise {
  lang: Lang
  checks: Check[]
  inputs?: Inputs
  millis?: number
}

export interface Outcome {
  name: string
  passed: boolean
  detail: string
  open?: Inputs
}

export interface Report {
  passed: boolean
  problem?: Problem
  /** What the compiler finds odd. None of it costs a mark. */
  warnings?: Problem[]
  results: Outcome[]
}

/** Address, text, source line, and whether it is a label. */
export type Listing = [number, string, number, boolean][]

export const ENGINE = new URL('../generated/engine.wasm', import.meta.url)
let ready: Promise<void> | null = null

/** Fetches and starts the engine. Safe to call from everywhere, it happens once. */
export function loadEngine(): Promise<void> {
  ready ??= init({ module_or_path: ENGINE }).then(
    () => undefined,
    (e: unknown) => {
      // A failed download may work the next time somebody presses the button.
      ready = null
      throw e
    },
  )
  return ready
}

/** What the pictures need. A run in the browser has it, and so has one moment sent by the server. */
export interface Look {
  readonly lang: Lang
  readonly overview: Pick<Overview, 'steps' | 'output' | 'scopes'>
  readonly lines: ArrayLike<number>
  state(step: number): State
  lanes(from: number, to: number): Lane[]
}

/** A program that has been run from beginning to end and can be looked at in any order. */
export class Machine implements Look {
  private m: wasm.Machine
  readonly lang: Lang
  readonly overview: Overview
  readonly lines: Uint32Array
  readonly depths: Uint32Array
  private states = new Map<number, State>()

  private constructor(m: wasm.Machine, lang: Lang) {
    this.m = m
    this.lang = lang
    this.overview = JSON.parse(m.overview())
    this.lines = m.lines()
    this.depths = m.depths()
  }

  /** Runs a program. If it does not build, you get the problem instead. */
  static run(source: string, lang: Lang, inputs: Inputs = {}, millis = 0): Machine | Problem {
    try {
      return new Machine(new wasm.Machine(source, lang, JSON.stringify(inputs), millis), lang)
    } catch (e) {
      if (typeof e === 'string') return JSON.parse(e) as Problem
      throw e
    }
  }

  state(step: number): State {
    let s = this.states.get(step)
    if (!s) {
      s = JSON.parse(this.m.state(step)) as State
      this.states.set(step, s)
    }
    return s
  }

  lanes(from: number, to: number): Lane[] {
    return JSON.parse(this.m.lanes(from, to))
  }
  /** Every change on the screen: microseconds, dot, colour, and so on. */
  dots(): Uint32Array {
    return this.m.dots()
  }
  stackBytes(step: number): StackBytes[] {
    return JSON.parse(this.m.stack_bytes(step))
  }
  /** The moment `micros` after the start, as a step. */
  stepAt(micros: number): number {
    let [low, high] = [0, this.overview.steps]
    while (low < high) {
      const mid = (low + high + 1) >> 1
      if (this.state(mid).micros <= micros) low = mid
      else high = mid - 1
    }
    return low
  }
  listing(): Listing {
    return JSON.parse(this.m.listing())
  }
  warnings(): Problem[] {
    return JSON.parse(this.m.warnings())
  }
  ask(ask: Ask): Question | null {
    const q = this.m.ask(JSON.stringify(ask))
    return q ? JSON.parse(q) : null
  }
  quiz(seed: number, count: number): Question[] {
    return JSON.parse(this.m.quiz(seed, count))
  }

  /** The step at which `line` is about to run for the `time`th time. Line 0 is the end. */
  find(line: number, time = 1): number {
    if (line === 0) return this.overview.steps
    let left = time
    for (let k = 0; k < this.overview.steps; k++) {
      if (this.lines[k] === line && --left === 0) return k
    }
    return this.overview.steps
  }

  free() {
    this.m.free()
  }
}

export const isProblem = (m: Machine | Problem): m is Problem => !(m instanceof Machine)

export const grade = (source: string, exercise: Exercise): Report => JSON.parse(wasm.grade(source, JSON.stringify(exercise)))

/** The instructions that the longest of the checks takes. A program for the board has no such number, it runs until it is switched off. */
export function longest(source: string, ex: Exercise): number | null {
  if (ex.millis) return null
  let most = 0
  for (const { call, stdin } of ex.checks) {
    if (!call && stdin === undefined) continue
    const m = Machine.run(source, ex.lang, { ...ex.inputs, trial: null, call: call ?? null, stdin: stdin ?? ex.inputs?.stdin })
    if (isProblem(m)) return null
    most = Math.max(most, m.overview.work.instructions)
    m.free()
  }
  return most || null
}

export const mark = (q: Question, given: string): Verdict => JSON.parse(wasm.mark(JSON.stringify(q), given))
export const options = (q: Question, seed: number): string[] => JSON.parse(wasm.options(JSON.stringify(q), seed))

/** A board that is switched on. It keeps nothing, so it can stay on. */
export class Live {
  private l: wasm.Live
  constructor(source: string, lang: Lang, inputs: Inputs) {
    this.l = new wasm.Live(source, lang, JSON.stringify(inputs))
  }
  /** Goes on until `micros` after the start, with these buttons down. False once the program has stopped. */
  advance(micros: number, buttons: number): boolean {
    return this.l.advance(micros, buttons)
  }
  /** How the lights changed since the last time: microseconds, lights, and so on. */
  pins(): Float64Array {
    return this.l.pins()
  }
  /** The dots that changed since the last time: dot, colour, and so on. */
  dots(): Uint32Array {
    return this.l.dots()
  }
  /** What there is to measure right now, if the program can change it. */
  level(): number | undefined {
    return this.l.level()
  }
  printed(): string {
    return this.l.printed()
  }
  free() {
    this.l.free()
  }
}

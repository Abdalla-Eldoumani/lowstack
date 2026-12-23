'use client'

import type { Panel as PanelKind } from '@/lib/course'
import { type Look, Machine } from '@/lib/engine'
import type { WireOf } from '@/lib/wires'
import { Bytes } from './Bytes'
import { Listing } from './Listing'
import { Memory } from './Memory'
import { Panel } from './Panel'
import { Stepper } from './Stepper'
import css from './Views.module.css'
import { Wires } from './Wires'

interface Props {
  machine: Look
  step: number
  go: (step: number) => void
  wire: WireOf
  /** Where a step of a lesson begins and ends. The run goes on, but not here. */
  first?: number
  last?: number
}

/** A program for a board can do its work without a single variable. Then there is nothing to draw. */
const empty = (machine: Look) => machine.lang === 'c' && machine.overview.scopes.every((s) => s.names.length === 0)

/** The run as a whole, with the controls to move through it. */
export function Timeline({ machine, step, go, wire, first, last, still }: Props & { still?: boolean }) {
  return (
    <>
      {!still && <Stepper machine={machine} step={step} go={go} first={first} last={last} />}
      {!empty(machine) && (
        <Panel
          name="Every value, over time"
          flush
          aside={
            <Help>
              Every row is a variable, and time runs to the right. The numbers on top are the lines that ran, one after the other. A curve
              from one row to another means that the value on the second was made from the first. Dots are a variable that nobody has set
              yet.
            </Help>
          }
        >
          <Wires machine={machine} step={step} go={still ? undefined : go} wire={wire} />
        </Panel>
      )}
    </>
  )
}

/** One moment: what every variable holds, and what has been printed until then. */
export function Moment({ machine, step, wire, panel = 'none' }: Omit<Props, 'go'> & { panel?: PanelKind }) {
  const state = machine.state(step)
  const output = machine.overview.output.slice(0, state.printed)
  return (
    <>
      {!empty(machine) && (
        <Panel
          name={machine.lang === 'asm' ? 'Registers and memory, right now' : 'Memory, right now'}
          aside={
            <Help>
              Every box is a piece of memory that belongs to a variable. The number on its left is its address. A line leads from a pointer
              to what it points to. The box that changed last is marked.
            </Help>
          }
        >
          <Memory machine={machine} step={step} wire={wire} bits={panel === 'bits'} />
        </Panel>
      )}
      {panel === 'bytes' && machine instanceof Machine && (
        <Panel name="The same memory, byte by byte">
          <Bytes machine={machine} step={step} />
        </Panel>
      )}
      {panel === 'assembly' && machine instanceof Machine && (
        <Panel name="What the processor runs">
          <Listing machine={machine} step={step} />
        </Panel>
      )}
      {machine.overview.output !== '' && (
        <Panel name="On the screen">
          <output className={css.output}>{output || <span className={css.none}>nothing yet</span>}</output>
        </Panel>
      )}
    </>
  )
}

function Help({ children }: { children: React.ReactNode }) {
  return (
    <details className={css.help}>
      <summary>How to read this</summary>
      <p>{children}</p>
    </details>
  )
}

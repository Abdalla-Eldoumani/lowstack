'use client'

import type { Lang, Problem, Scope } from '@/lib/engine'
import { tokenize } from '@/lib/tokens'
import { line as under, scopeAt, type WireOf } from '@/lib/wires'
import { defaultKeymap, history, historyKeymap, indentWithTab } from '@codemirror/commands'
import { cpp } from '@codemirror/lang-cpp'
import { bracketMatching, indentOnInput, indentUnit } from '@codemirror/language'
import { EditorState, type Extension, RangeSetBuilder, StateEffect, StateField } from '@codemirror/state'
import { Decoration, type DecorationSet, EditorView, keymap, lineNumbers, WidgetType } from '@codemirror/view'
import { Fragment, useEffect, useLayoutEffect, useRef, useState } from 'react'
import code from './Code.module.css'
import css from './Editor.module.css'

interface Shown {
  lang: Lang
  scopes: Scope[]
  wire: WireOf
  now: number
  problem: Problem | null
  notes: Problem[]
}

interface Props {
  value: string
  change: (text: string) => void
  lang: Lang
  label: string
  scopes?: Scope[]
  wire?: WireOf
  /** The line that is about to run, while the program is being stepped through. */
  now?: number
  problem?: Problem | null
  /** What the compiler finds odd in a program that runs. */
  notes?: Problem[]
  /** Ctrl and Enter do the same as the button at the bottom. */
  send?: () => void
}

/** Says what is wrong right under the line, where the eyes already are. */
class Complaint extends WidgetType {
  constructor(
    readonly problem: Problem,
    readonly mild: boolean,
  ) {
    super()
  }
  override eq(other: Complaint) {
    return other.problem.message === this.problem.message && other.problem.col === this.problem.col && other.mild === this.mild
  }
  toDOM() {
    // The editor measures the outer one, and it does not see margins.
    const line = document.createElement('div')
    line.className = css.hangs ?? ''
    line.style.setProperty('--col', String(Math.max(0, this.problem.col - 1)))
    const box = line.appendChild(document.createElement('div'))
    box.className = `${css.complaint} ${this.mild ? css.mild : ''}`
    box.append(this.problem.message)
    if (this.problem.hint) {
      const hint = document.createElement('p')
      hint.append(this.problem.hint)
      box.append(hint)
    }
    return line
  }
}

const show = StateEffect.define<Shown>()

const shown = StateField.define<{ what: Shown | null; marks: DecorationSet }>({
  create: () => ({ what: null, marks: Decoration.none }),
  update(old, tr) {
    const effect = tr.effects.find((e) => e.is(show))
    const what = (effect?.value as Shown | undefined) ?? old.what
    if (!what || (!effect && !tr.docChanged)) return old
    // While somebody types, the old complaint points at a place that has moved.
    const fresh = tr.docChanged && !effect ? { ...what, problem: null, notes: [], now: 0 } : what
    return { what: fresh, marks: decorate(tr.state, fresh) }
  },
  provide: (field) => EditorView.decorations.from(field, (s) => s.marks),
})

/** Nothing outside the editor should make it draw again. */
const NONE: Problem[] = []

function decorate(state: EditorState, { lang, scopes, wire, now, problem, notes }: Shown): DecorationSet {
  const out = new RangeSetBuilder<Decoration>()
  for (let n = 1; n <= state.doc.lines; n++) {
    const line = state.doc.line(n)
    if (n === now) out.add(line.from, line.from, Decoration.line({ class: css.now }))
    const inner = scopeAt(scopes, n)
    const bad = problem?.line === n ? problem : null
    const here = notes.filter((p) => p.line === n)
    for (const t of tokenize(line.text, lang)) {
      const from = line.from + t.col - 1
      const w = t.kind === 'name' || t.kind === 'label' ? wire(inner?.func ?? '', t.text.replace(':', '')) : undefined
      const meant = (p: Problem) => t.col < p.col + Math.max(1, p.len) && t.col + t.text.length > p.col
      const names = [code[t.kind], w && code.wired, bad && meant(bad) && code.wrong, here.some(meant) && code.odd].filter(Boolean).join(' ')
      if (names) {
        out.add(from, from + t.text.length, Decoration.mark({ class: names, attributes: w ? { style: `--wire: ${under(w)}` } : {} }))
      }
    }
    for (const p of bad ? [bad] : here) {
      out.add(line.to, line.to, Decoration.widget({ widget: new Complaint(p, !bad), block: true, side: 1 }))
    }
  }
  return out.finish()
}

export function Editor({ value, change, lang, label, scopes, wire, now = 0, problem = null, notes = NONE, send }: Props) {
  const box = useRef<HTMLDivElement>(null)
  const view = useRef<EditorView | null>(null)
  const [alive, setAlive] = useState(false)
  const calls = useRef({ change, send })
  useEffect(() => {
    calls.current = { change, send }
  }, [change, send])

  useLayoutEffect(() => {
    if (!box.current) return
    const extensions: Extension[] = [
      lineNumbers(),
      history(),
      indentUnit.of('    '),
      EditorState.tabSize.of(4),
      indentOnInput(),
      bracketMatching(),
      shown,
      keymap.of([
        {
          key: 'Mod-Enter',
          run: () => {
            calls.current.send?.()
            return true
          },
        },
        indentWithTab,
        ...defaultKeymap,
        ...historyKeymap,
      ]),
      EditorView.contentAttributes.of({
        'aria-label': label,
        tabindex: '0',
        'aria-description': 'Press Escape, then Tab, to leave the editor.',
        autocapitalize: 'off',
        autocorrect: 'off',
        spellcheck: 'false',
      }),
      EditorView.updateListener.of((u) => u.docChanged && calls.current.change(u.state.doc.toString())),
    ]
    if (lang === 'c') extensions.push(cpp())
    const v = new EditorView({ parent: box.current, state: EditorState.create({ doc: value, extensions }) })
    view.current = v
    setAlive(true)
    return () => {
      v.destroy()
      view.current = null
    }
    // The text is handed over once. After that the editor owns it, and changes from outside come
    // through the effect below.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [lang, label])

  useEffect(() => {
    const v = view.current
    if (v && v.state.doc.toString() !== value) {
      v.dispatch({ changes: { from: 0, to: v.state.doc.length, insert: value } })
    }
  }, [value])

  useEffect(() => {
    view.current?.dispatch({ effects: show.of({ lang, scopes: scopes ?? [], wire: wire ?? (() => undefined), now, problem, notes }) })
  }, [lang, label, scopes, wire, now, problem, notes])

  // The line that runs stays in view inside the editor, and the page around it is not moved.
  useEffect(() => {
    const v = view.current
    if (!v || now < 1 || now > v.state.doc.lines) return
    const line = v.lineBlockAt(v.state.doc.line(now).from)
    const [top, tall] = [v.scrollDOM.scrollTop, v.scrollDOM.clientHeight]
    if (line.top < top + 20 || line.bottom > top + tall - 40) v.scrollDOM.scrollTop = line.top - tall / 2
  }, [now, scopes])

  return (
    <div className={css.editor}>
      {!alive && <Still text={value} lang={lang} />}
      <div ref={box} />
    </div>
  )
}

/** The same text in the same place, until the editor has arrived. Then nothing on the page moves. */
function Still({ text, lang }: { text: string; lang: Lang }) {
  return (
    <pre className={css.still} aria-hidden="true">
      {text.split('\n').map((line, i) => (
        <div key={i}>
          <span>{i + 1}</span>
          <span>
            {tokenize(line, lang).map((t) => (
              <Fragment key={t.col}>{code[t.kind] ? <span className={code[t.kind]}>{t.text}</span> : t.text}</Fragment>
            ))}
          </span>
        </div>
      ))}
    </pre>
  )
}

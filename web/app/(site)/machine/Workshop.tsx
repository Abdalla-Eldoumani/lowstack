'use client'

import { Editor } from '@/components/Editor'
import { ending, Findings, noted } from '@/components/Findings'
import { LiveBoard } from '@/components/LiveBoard'
import { Options } from '@/components/Options'
import { Quiz } from '@/components/Quiz'
import { Moment, Timeline } from '@/components/Views'
import type { Example } from '@/lib/course'
import type { Lang } from '@/lib/engine'
import { save, useSaved } from '@/lib/progress'
import { pack, type Shared, unpack } from '@/lib/share'
import { useEngine, useRun } from '@/lib/useMachine'
import { still, usePlay } from '@/lib/usePlay'
import { useWhenReady } from '@/lib/useWhenReady'
import { useEffect, useId, useMemo, useRef, useState } from 'react'
import css from './Workshop.module.css'

const FIRST = `#include <stdio.h>

int main(void) {
    int a[4] = {5, 2, 8, 1};
    int *best = &a[0];
    for (int i = 1; i < 4; i++) {
        if (a[i] > *best) {
            best = &a[i];
        }
    }
    printf("%d\\n", *best);
    return 0;
}
`

/** What a program is written in, going by how it looks. */
const looks = (source: string): Lang | null =>
  /^\s*#include|\bint\s+main\s*\(/m.test(source)
    ? 'c'
    : /^\s*(\.(text|data|globa?l)|li|la|mv|addi|lw|sw|ecall)\b/m.test(source)
      ? 'asm'
      : null

/** The words of a command line. Quotes keep several of them together. */
const split = (line: string) => [...line.matchAll(/"([^"]*)"?|\S+/g)].map((m) => m[1] ?? m[0])

/** Any program, on the machine. */
export function Workshop({ examples }: { examples: Example[] }) {
  const { ready, failed, retry } = useEngine()
  const kept = useSaved().code
  const lang: Lang = kept['own/lang'] === 'asm' ? 'asm' : 'c'
  const source = kept[`own/${lang}`] ?? (lang === 'c' ? FIRST : (examples.find((x) => x.lang === lang)?.code ?? ''))
  const [input, setInput] = useState('')
  const [words, setWords] = useState('')
  const [ran, setRan] = useState<(Shared & { asked: number }) | null>(null)
  const [quiz, setQuiz] = useState(0)
  const [covered, setCovered] = useState(false)
  const [copied, setCopied] = useState(false)
  const id = useId()
  const see = useRef<HTMLDivElement>(null)

  const inputs = { stdin: ran?.input ?? '', args: split(ran?.words ?? '') }
  const { machine, problem, wire } = useRun(ready && ran !== null, ran?.source ?? '', ran?.lang ?? 'c', inputs)
  const { step, go } = usePlay(0)
  const fresh = ran?.source === source && ran.lang === lang && ran.input === input && ran.words === words
  const change = (text: string, to = lang) => save((s) => ({ code: { ...s.code, [`own/${to}`]: text, 'own/lang': to } }))

  useEffect(() => {
    unpack(window.location.hash).then((shared) => {
      if (!shared) return
      change(shared.source, shared.lang)
      setInput(shared.input)
      setWords(shared.words)
      setRan({ ...shared, asked: 0 })
      window.history.replaceState(null, '', window.location.pathname)
    })
    // Only when the page opens with a program in its address.
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [])

  // What it did may be further down than anybody can see, or further up next to a long program.
  const asked = ran?.asked
  useEffect(() => {
    const top = see.current?.getBoundingClientRect().top ?? 0
    if (asked && (top < 0 || top > window.innerHeight / 3)) see.current?.scrollIntoView({ behavior: still() ? 'auto' : 'smooth' })
  }, [asked])

  const start = (as: Lang) => {
    setQuiz(0)
    go(0)
    setRan({ source, lang: as, input, words, asked: Date.now() })
  }
  const [run, waiting] = useWhenReady(ready, () => start(lang))
  const copy = async () => {
    const hash = await pack({ lang, source, input, words })
    const link = `${window.location.origin}${window.location.pathname}#${hash}`
    try {
      await navigator.clipboard.writeText(link)
      setCopied(true)
      setTimeout(() => setCopied(false), 2500)
    } catch {
      window.history.replaceState(null, '', `#${hash}`)
    }
  }

  const o = machine?.overview
  const end = o && ran && ending(o.end, ran.lang)
  // A program on the board goes on for ever, and that is as it should be. Only the recording has an end.
  const stopped =
    o?.board && (o.end.kind === 'time' || o.end.kind === 'steps') ? (o.end.kind === 'time' ? 'a minute' : '100,000 lines') : null
  // Where the run itself went wrong, the machine has more to say than the compiler.
  const notes = useMemo(() => machine?.warnings().filter((w) => !machine.overview.findings.some((f) => f.line === w.line)), [machine])
  const other = fresh && problem ? looks(source) : null
  return (
    <main id="main" className={css.main}>
      <div className={css.write}>
        <h1>Your own code</h1>
        <p>Paste a program and look at every value it ever held. It is run here in the page, so it is never sent anywhere.</p>
        <div className={css.tools}>
          <fieldset className={css.lang}>
            <legend className="unseen">Language</legend>
            {(['c', 'asm'] as const).map((l) => (
              <label key={l}>
                <input
                  type="radio"
                  name="lang"
                  checked={lang === l}
                  onChange={() => save((s) => ({ code: { ...s.code, 'own/lang': l } }))}
                />
                {l === 'c' ? 'C' : 'RISC-V assembly'}
              </label>
            ))}
          </fieldset>
          <label className={css.pick}>
            <span className="unseen">Load an example</span>
            <select
              className="field"
              value=""
              onChange={(e) => {
                const x = examples[Number(e.target.value)]
                if (x) change(x.code, x.lang)
              }}
            >
              <option value="" disabled>
                Load an example
              </option>
              <Options of={examples} />
            </select>
          </label>
        </div>
        <Editor
          key={lang}
          value={source}
          change={(t) => change(t)}
          lang={lang}
          label="Your program"
          problem={fresh ? problem : null}
          notes={fresh ? notes : undefined}
          scopes={fresh ? o?.scopes : undefined}
          wire={fresh ? wire : undefined}
          now={fresh && machine ? machine.state(step).line : 0}
          send={run}
        />
        {/scanf|getchar|fgets|ecall/.test(source) && (
          <div className={css.input}>
            <label htmlFor={id}>What it gets when it asks for input</label>
            <textarea id={id} className="field machine" rows={2} value={input} onChange={(e) => setInput(e.target.value)} />
          </div>
        )}
        {lang === 'c' && /\bmain\s*\(\s*int\b/.test(source) && (
          <div className={css.input}>
            <label htmlFor={`${id}w`}>What stands after its name on the command line</label>
            <input
              id={`${id}w`}
              className="field machine"
              value={words}
              onChange={(e) => setWords(e.target.value)}
              autoComplete="off"
              autoCapitalize="off"
              spellCheck={false}
            />
          </div>
        )}
        <div className={css.keys}>
          <button type="button" className="key" onClick={run} aria-disabled={waiting}>
            {waiting ? 'Starting the machine' : 'Run it'}
          </button>
          {fresh && machine && (
            <button type="button" className="key second" onClick={() => setQuiz(((ran?.asked ?? 0) % 100_000) + 1)}>
              Ask me about it
            </button>
          )}
          <button type="button" className="quiet" onClick={copy}>
            Copy a link to this program
          </button>
          <span role="status">{copied && 'Copied. The program is inside the link.'}</span>
        </div>
      </div>

      <div className={css.see} ref={see}>
        {failed ? (
          <div className="flow">
            <p>The machine did not load. Check your connection.</p>
            <button type="button" className="key second small" onClick={retry}>
              Try again
            </button>
          </div>
        ) : problem && ran ? (
          <div className={css.problem} role="alert">
            <h2>
              Line {problem.line} is not {ran.lang === 'c' ? 'C' : 'an instruction'} yet
            </h2>
            <p>{problem.message}</p>
            {problem.hint && <p>{problem.hint}</p>}
            {other && other !== lang && (
              <button
                type="button"
                className="key second small"
                onClick={() => {
                  change(source, other)
                  start(other)
                }}
              >
                Run it as {other === 'c' ? 'C' : 'RISC-V assembly'}
              </button>
            )}
          </div>
        ) : machine && o ? (
          <>
            <h2 className="unseen">What it did</h2>
            {!fresh && <p className={css.old}>You have changed the program since this run.</p>}
            <Findings findings={o.findings} open={(f) => go(f.step)} />
            {end && !stopped && <p>{end}</p>}
            {fresh && notes && notes.length > 0 && <p>{noted(notes)}</p>}
            {o.board && ran && <LiveBoard key={ran.asked} source={ran.source} lang={ran.lang} begin={ran.asked > 0} />}
            {o.board && stopped && ran && (
              <p>
                Here it is once more, one line at a time{/\bBUTTONS\b/.test(ran.source) && ', with nobody at the buttons'}. The recording
                ends after {stopped}.
              </p>
            )}
            {quiz > 0 && <Quiz key={quiz} machine={machine} seed={quiz} look={go} cover={setCovered} />}
            {covered ? (
              <p className={css.empty}>The pictures are back as soon as you have answered.</p>
            ) : (
              <>
                <Timeline machine={machine} step={step} go={go} wire={wire} />
                <Moment machine={machine} step={step} wire={wire} />
              </>
            )}
          </>
        ) : (
          <p className={css.empty} role="status">
            {ran && !ran.source.trim()
              ? 'There is no program yet. Write one, or load an example.'
              : 'Run the program, and this is where you see what it did.'}
          </p>
        )}
      </div>
    </main>
  )
}

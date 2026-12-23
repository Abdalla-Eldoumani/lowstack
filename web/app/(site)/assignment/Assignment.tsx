'use client'

import css from '@/components/class/class.module.css'
import { Gate } from '@/components/class/Gate'
import { type AssignmentView, useFetched, useParam } from '@/lib/api'
import type { Taught } from '@/lib/course'
import Link from 'next/link'
import { ForInstructor } from './ForInstructor'
import { ForStudent } from './ForStudent'

export function Assignment({ taught }: { taught: Taught[] }) {
  const id = useParam('id')
  if (id === undefined) return <main id="main" className={`page ${css.main}`} />
  return <Gate why="This assignment belongs to a class.">{() => <Load id={id ?? ''} taught={taught} />}</Gate>
}

function Load({ id, taught }: { id: string; taught: Taught[] }) {
  const { data: a, error, again } = useFetched<AssignmentView>(`/assignments/${encodeURIComponent(id)}`)
  if (error) {
    return (
      <main id="main" className={`page ${css.main}`}>
        <h1>There is no such assignment</h1>
        <p>{error.message}</p>
        <p>
          <Link href="/class/">Your classes</Link>
        </p>
      </main>
    )
  }
  if (!a) return <main id="main" className={`page ${css.main}`} aria-busy="true" />
  return a.teaches ? <ForInstructor a={a} again={again} taught={taught} /> : <ForStudent a={a} again={again} />
}

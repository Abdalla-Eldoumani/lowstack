import { course, listed, named } from '@/lib/content'
import { TOPICS } from '@/lib/practice'
import type { Metadata } from 'next'
import { notFound } from 'next/navigation'
import { Solve } from './Solve'

type Props = { params: Promise<{ problem: string }> }

export const dynamicParams = false
export const generateStaticParams = () => course.problems.map((p) => ({ problem: p.id }))

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { problem: id } = await params
  const p = course.problems.find((x) => x.id === id)
  return { title: p?.title, description: p && `A small program to write: ${p.title}. Topic: ${TOPICS[p.topic]?.name}.` }
}

export default async function Page({ params }: Props) {
  const { problem: id } = await params
  const problem = course.problems.find((x) => x.id === id)
  if (!problem) notFound()
  return <Solve key={id} problem={problem} lesson={named([problem.after])[0]} others={listed.filter((p) => p.topic === problem.topic)} />
}

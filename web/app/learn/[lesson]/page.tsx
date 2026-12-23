import { Player } from '@/components/lesson/Player'
import { course, inOrder, listed, named, outline } from '@/lib/content'
import type { Metadata } from 'next'
import { notFound } from 'next/navigation'

type Props = { params: Promise<{ lesson: string }> }

export const dynamicParams = false
export const generateStaticParams = () => course.lessons.map((l) => ({ lesson: l.id }))

export async function generateMetadata({ params }: Props): Promise<Metadata> {
  const { lesson: id } = await params
  const lesson = course.lessons.find((l) => l.id === id)
  return { title: lesson?.title, description: lesson && `After this lesson you can ${lesson.can}` }
}

export default async function Page({ params }: Props) {
  const { lesson: id } = await params
  const at = inOrder.findIndex((l) => l.id === id)
  const lesson = inOrder[at]
  if (!lesson) notFound()
  return (
    <Player
      key={id}
      lesson={lesson}
      next={outline[at + 1] ?? null}
      before={named(lesson.after)}
      problems={listed.filter((p) => p.after === id)}
    />
  )
}

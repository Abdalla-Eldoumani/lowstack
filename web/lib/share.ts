// A program inside a link. It is packed into the part after the #, which browsers do not send to any
// server, so a shared program is known only to whoever has the link.

import type { Lang } from './engine'

export interface Shared {
  lang: Lang
  source: string
  /** What somebody types while it runs. */
  input: string
  /** What stands after its name on the command line. */
  words: string
}

const pipe = async (bytes: Uint8Array<ArrayBuffer>, through: CompressionStream | DecompressionStream) =>
  new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(through)).arrayBuffer())

async function squeeze(text: string): Promise<string> {
  const bytes = await pipe(new TextEncoder().encode(text), new CompressionStream('deflate-raw'))
  return btoa(String.fromCharCode(...bytes))
    .replaceAll('+', '-')
    .replaceAll('/', '_')
    .replaceAll('=', '')
}

async function unsqueeze(text: string): Promise<string> {
  const raw = atob(text.replaceAll('-', '+').replaceAll('_', '/'))
  const bytes = await pipe(
    Uint8Array.from(raw, (c) => c.charCodeAt(0)),
    new DecompressionStream('deflate-raw'),
  )
  return new TextDecoder().decode(bytes)
}

export async function pack({ lang, source, input, words }: Shared): Promise<string> {
  const more = input || words ? `.${await squeeze(JSON.stringify([input, words]))}` : ''
  return `${lang}=${await squeeze(source)}${more}`
}

export async function unpack(hash: string): Promise<Shared | null> {
  const [, lang, text, more] = /^#?(c|asm)=([\w-]+)(?:\.([\w-]+))?$/.exec(hash) ?? []
  if (!lang || !text) return null
  try {
    const [input, words] = more ? (JSON.parse(await unsqueeze(more)) as unknown[]) : []
    return { lang: lang as Lang, source: await unsqueeze(text), input: String(input ?? ''), words: String(words ?? '') }
  } catch {
    return null
  }
}

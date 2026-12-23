// A program inside a link. It is packed into the part after the #, which browsers do not send to any
// server, so a shared program is known only to whoever has the link.

import type { Lang } from './engine'

export interface Shared {
  lang: Lang
  source: string
}

const pipe = async (bytes: Uint8Array<ArrayBuffer>, through: CompressionStream | DecompressionStream) =>
  new Uint8Array(await new Response(new Blob([bytes]).stream().pipeThrough(through)).arrayBuffer())

export async function pack({ lang, source }: Shared): Promise<string> {
  const bytes = await pipe(new TextEncoder().encode(source), new CompressionStream('deflate-raw'))
  const text = btoa(String.fromCharCode(...bytes))
  return `${lang}=${text.replaceAll('+', '-').replaceAll('/', '_').replaceAll('=', '')}`
}

export async function unpack(hash: string): Promise<Shared | null> {
  const [, lang, text] = /^#?(c|asm)=([\w-]+)$/.exec(hash) ?? []
  if (!lang || !text) return null
  try {
    const raw = atob(text.replaceAll('-', '+').replaceAll('_', '/'))
    const bytes = await pipe(
      Uint8Array.from(raw, (c) => c.charCodeAt(0)),
      new DecompressionStream('deflate-raw'),
    )
    return { lang: lang as Lang, source: new TextDecoder().decode(bytes) }
  } catch {
    return null
  }
}

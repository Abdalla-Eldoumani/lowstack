// The board's screen: 32 rows of 32 dots, a byte for each.

export const SIDE = 32

/** Four bits make a colour: 1 for blue, 2 for green, 4 for red, 8 for bright. */
const COLOURS = [
  ['black', '#12161b'],
  ['blue', '#2f55d9'],
  ['green', '#1f9d4d'],
  ['cyan', '#179cae'],
  ['red', '#d23a33'],
  ['purple', '#a647b5'],
  ['brown', '#b57a2b'],
  ['light gray', '#b4bcc3'],
  ['dark gray', '#5f6a74'],
  ['bright blue', '#7c9bff'],
  ['bright green', '#5ee585'],
  ['bright cyan', '#63e6f2'],
  ['bright red', '#ff7a6c'],
  ['pink', '#f58af0'],
  ['yellow', '#ffe257'],
  ['white', '#ffffff'],
] as const

/** The name of a colour and how it looks. Only the lowest four bits count. */
export const colour = (v: number) => COLOURS[v & 15] ?? COLOURS[0]

export type Picture = Uint8Array

export const blank = (): Picture => new Uint8Array(SIDE * SIDE)

/** The picture at any moment of a run. Going forwards is cheap, and going back starts over. */
export class Reel {
  private picture = blank()
  private next = 0
  private at = 0
  constructor(private dots: ArrayLike<number>) {}

  show(micros: number): Picture {
    if (micros < this.at) {
      this.picture = blank()
      this.next = 0
    }
    this.at = micros
    const due = () => (this.dots[this.next] ?? Infinity) <= micros
    // Whoever draws the picture looks only at whether it is a new one.
    if (due()) this.picture = this.picture.slice()
    for (; due(); this.next += 3) this.picture[this.dots[this.next + 1] ?? 0] = this.dots[this.next + 2] ?? 0
    return this.picture
  }
}

/** Marks a dot of a wanted picture that may have any colour. */
export const ANY = 64

/** A picture written down as in a check: a hexadecimal digit for every dot, a point for a black one. */
export function drawn(rows: string[]): Picture {
  const p = blank().fill(ANY)
  rows.forEach((row, y) => [...row].forEach((c, x) => c !== '?' && (p[y * SIDE + x] = Number.parseInt(c, 16) || 0)))
  return p
}

/** The picture in words, one line for every row that has something in it. */
export function described(p: Picture): string[] {
  const lines: string[] = []
  for (let y = 0; y < SIDE; y++) {
    const runs: string[] = []
    for (let x = 0; x < SIDE;) {
      const row = p.subarray(y * SIDE, (y + 1) * SIDE)
      const here = colour(row[x] ?? 0)
      let end = x
      while (end + 1 < SIDE && colour(row[end + 1] ?? 0) === here) end++
      if (here !== COLOURS[0]) runs.push(`${end > x ? `${x} to ${end}` : x} ${here[0]}`)
      x = end + 1
    }
    if (runs.length) lines.push(`Row ${y}: ${runs.join(', ')}`)
  }
  return lines
}

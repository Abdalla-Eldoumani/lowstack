/** Scrolls a box, and nothing around it, until something in it can be seen above `floor`. */
export function bring(box: Element | null, what: Element, floor = Infinity) {
  if (!box) return
  const [r, b] = [what.getBoundingClientRect(), box.getBoundingClientRect()]
  const low = Math.min(b.bottom, floor)
  if (r.top < b.top + 40) box.scrollTop += r.top - b.top - 60
  else if (r.bottom > low - 40) box.scrollTop += Math.min(r.bottom - low + 60, r.top - b.top)
}

/** Whoever presses the button before there is an answer is taken to where the answer goes. */
export function toAnswer() {
  const ask = document.querySelector('[data-ask]')
  ask?.scrollIntoView({ block: 'nearest' })
  ask?.querySelector('input')?.focus({ preventScroll: true })
}

/** Where the bar with the next step begins, which covers the end of the page. */
export const barTop = () => document.querySelector('[data-bar]')?.getBoundingClientRect().top

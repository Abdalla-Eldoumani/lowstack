'use client'

import { type RefObject, useEffect, useState } from 'react'

/** Whether something is too large for its box. If so, the box has to take the keyboard, or only a mouse can reach the rest. */
export function useScrolls(box: RefObject<HTMLElement | null>, drawn = true): { tabIndex?: 0 } {
  const [scrolls, setScrolls] = useState(false)
  useEffect(() => {
    const el = box.current
    if (!el) return
    const measure = () => setScrolls(el.scrollWidth > el.clientWidth + 1 || el.scrollHeight > el.clientHeight + 1)
    const watch = new ResizeObserver(measure)
    watch.observe(el)
    for (const child of el.children) watch.observe(child)
    return () => watch.disconnect()
  }, [box, drawn])
  return scrolls ? { tabIndex: 0 } : {}
}

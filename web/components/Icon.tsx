// One family of icons: 24 units, strokes of two, square ends like cut wire.

const PATHS = {
  start: 'M6 5v14M19 5.5 10 12l9 6.5z',
  back: 'M16 5 8 12l8 7',
  forward: 'M8 5l8 7-8 7',
  end: 'M18 5v14M5 5.5 14 12l-9 6.5z',
  play: 'M7 4.5 19 12 7 19.5z',
  pause: 'M8 5v14M16 5v14',
  check: 'M4 12.5 9.5 18 20 6.5',
  cross: 'M6 6l12 12M18 6 6 18',
  open: 'M4 12h15M13 6l6 6-6 6',
  again: 'M19 12a7 7 0 1 1-2.2-5.1M19 3.5v4.4h-4.4',
  link: 'M10 14 20 4M13 4h7v7M18 14v6H4V6h6',
  light: 'M12 4V2M12 22v-2M4 12H2M22 12h-2M6 6 4.6 4.6M19.4 19.4 18 18M6 18l-1.4 1.4M19.4 4.6 18 6M12 8a4 4 0 1 0 0 8 4 4 0 0 0 0-8z',
  dark: 'M19.5 14.5A8 8 0 0 1 9.5 4.5a8 8 0 1 0 10 10z',
} as const

export type IconName = keyof typeof PATHS

export function Icon({ name, size = 22, title }: { name: IconName; size?: number; title?: string }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth="2.2"
      strokeLinejoin="miter"
      role={title ? 'img' : undefined}
      aria-label={title}
      aria-hidden={title ? undefined : true}
      style={{ flex: 'none' }}
    >
      <path d={PATHS[name]} />
    </svg>
  )
}

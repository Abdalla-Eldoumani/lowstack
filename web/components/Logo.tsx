/** A ribbon of four wires, folded once into an L. The fold is what a cable does at a corner. */
export function Logo({ size = 34 }: { size?: number }) {
  const strips = ['var(--wire-1)', 'var(--wire-2)', 'var(--wire-3)', 'var(--wire-4)']
  return (
    <svg width={size} height={size} viewBox="0 0 40 40" aria-hidden="true" style={{ flex: 'none' }}>
      {strips.map((c, i) => {
        const x = 4 + i * 4.6
        const y = 36 - i * 4.6
        return (
          <path
            key={c}
            d={`M${x} 3V${y}H37`}
            fill="none"
            stroke={c}
            strokeWidth="4"
            strokeLinejoin="miter"
          />
        )
      })}
    </svg>
  )
}

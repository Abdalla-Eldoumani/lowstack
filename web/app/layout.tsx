import type { Metadata, Viewport } from 'next'
import localFont from 'next/font/local'
import './globals.css'

const recursive = localFont({
  src: '../fonts/recursive.woff2',
  weight: '400 900',
  variable: '--recursive',
  display: 'swap',
  // The one that stands in for it is in globals.css. This tool only knows how to make one for plain text.
  adjustFontFallback: false,
})

export const metadata: Metadata = {
  // A link that somebody shares shows a picture, and that needs a whole address.
  metadataBase: new URL(process.env.SITE_URL || 'https://abdalla-eldoumani.github.io'),
  title: { default: 'Lowstack: see what your C program does to the machine', template: '%s | Lowstack' },
  description:
    'Run C and RISC-V assembly in the browser, watch every value move through memory, and answer questions about your own program.',
  openGraph: { siteName: 'Lowstack', type: 'website' },
  twitter: { card: 'summary_large_image' },
}

export const viewport: Viewport = {
  themeColor: [
    { media: '(prefers-color-scheme: light)', color: '#ffffff' },
    { media: '(prefers-color-scheme: dark)', color: '#1b2024' },
  ],
}

// Set before the first paint, so that a chosen theme never flashes in the other one first.
const THEME = `try{var t=localStorage.getItem('lowstack-theme');if(t)document.documentElement.dataset.theme=t}catch(e){}`

export default function Layout({ children }: { children: React.ReactNode }) {
  return (
    <html lang="en" className={recursive.variable} suppressHydrationWarning>
      <head>
        <script dangerouslySetInnerHTML={{ __html: THEME }} />
      </head>
      <body>
        <a className="unseen skip" href="#main">
          Skip to the page
        </a>
        {children}
      </body>
    </html>
  )
}

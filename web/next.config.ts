import type { NextConfig } from 'next'

// GitHub Pages serves the site from a folder, every other host from the root.
const basePath = process.env.BASE_PATH ?? ''

const config: NextConfig = {
  output: 'export',
  basePath,
  trailingSlash: true,
  reactStrictMode: true,
  agentRules: false,
  experimental: { agentUpgrade: false },
  devIndicators: false,
  env: {
    BASE_PATH: basePath,
    // Where the server answers. Empty means that this copy of the site has none.
    API: process.env.API ?? '',
    CONTACT: process.env.CONTACT ?? '',
  },
}

export default config

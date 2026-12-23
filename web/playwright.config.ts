import { defineConfig } from '@playwright/test'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'

// The tests look at what people get: the exported site, served by the real server, with an empty
// database. Build both first, see the README.
const PORT = 8099
const server = resolve('../target/server/lowstack-server')
const data = join(tmpdir(), `lowstack-test-${process.pid}.db`)

export default defineConfig({
  testDir: 'tests',
  fullyParallel: true,
  forbidOnly: Boolean(process.env.CI),
  reporter: 'list',
  timeout: 90_000,
  use: { baseURL: `http://127.0.0.1:${PORT}`, viewport: { width: 1440, height: 900 }, trace: 'retain-on-failure' },
  webServer: {
    command: `"${server}" serve --local --site out --data "${data}" --listen 127.0.0.1:${PORT}`,
    url: `http://127.0.0.1:${PORT}/api/health`,
  },
})

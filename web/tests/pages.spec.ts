import { accessible, expect, test } from './help'

const pages = [
  '/',
  '/learn/',
  '/practice/',
  '/machine/',
  '/roadmaps/',
  '/roadmaps/embedded/',
  '/roadmaps/systems/',
  '/roadmaps/security/',
  '/roadmaps/performance/',
  '/teach/',
  '/class/',
  '/about/',
  '/accessibility/',
  '/privacy/',
]

for (const [name, width] of [
  ['a phone', 375],
  ['a laptop', 1440],
] as const) {
  for (const colorScheme of ['light', 'dark'] as const) {
    test(`every page works on ${name} in ${colorScheme} colours`, async ({ page }) => {
      await page.setViewportSize({ width, height: 800 })
      await page.emulateMedia({ colorScheme })
      for (const path of pages) {
        await test.step(path, async () => {
          await page.goto(path, { waitUntil: 'networkidle' })
          await expect(page.getByRole('heading', { level: 1 })).toHaveCount(1)
          await accessible(page)
          const wide = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
          expect(wide, 'the page scrolls sideways').toBe(0)
        })
      }
    })
  }
}

test('an address that leads nowhere says so', async ({ page }) => {
  const answer = await page.request.get('/no/such/page/')
  expect(answer.status()).toBe(404)
  expect(await answer.text()).toContain('This address points to nothing')
})

test('every link leads somewhere', async ({ page }) => {
  const seen = new Set<string>()
  const todo = [...pages]
  for (let path = todo.pop(); path; path = todo.pop()) {
    if (seen.has(path)) continue
    seen.add(path)
    const answer = await page.request.get(path)
    expect(answer.status(), path).toBe(200)
    for (const [, to] of (await answer.text()).matchAll(/href="(\/[^"#?]*)/g)) {
      if (to && !to.startsWith('/_next/')) todo.push(to)
    }
  }
  expect(seen.size).toBeGreaterThan(40)
})

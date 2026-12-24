import { accessible, course, expect, test } from './help'

const pages = [
  '/',
  '/learn/',
  '/practice/',
  '/machine/',
  '/roadmaps/',
  ...course.sectors.map((s) => `/roadmaps/${s.id}/`),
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

test('a word from a textbook finds the lesson', async ({ page }) => {
  await page.goto('/learn/')
  const find = page.getByLabel('Find a lesson')
  await find.fill('debounce')
  await expect(page.getByText('1 lesson', { exact: true })).toBeVisible()
  await expect(page.getByRole('link', { name: /Real buttons lie/ })).toBeVisible()
  await accessible(page)
  await find.fill('hieroglyphs')
  await expect(page.getByText('No lesson about that yet.')).toBeVisible()
  await find.fill('')
  await expect(page.getByRole('link', { name: /One line at a time/ })).toHaveCount(2)
})

test('somebody can draw on the board of the front page, with a mouse, with keys and without holding anything', async ({ page }) => {
  await page.goto('/')
  await page.getByRole('button', { name: 'Switch it on' }).click()
  const lit = async () =>
    Number((await page.getByRole('img', { name: /^A screen of/ }).getAttribute('aria-label'))?.match(/(\d+) of them/)?.[1] ?? 0)
  await expect.poll(lit).toBe(1)
  await page.keyboard.press('ArrowRight', { delay: 300 })
  await expect.poll(lit).toBeGreaterThan(3)
  const before = await lit()
  await page.getByRole('button', { name: 'Button 1' }).click({ delay: 300 })
  await expect.poll(lit).toBeGreaterThan(before + 2)
  await page.getByLabel('They stay down until I press them again').check()
  await page.getByRole('button', { name: 'Button 3' }).click()
  await expect(page.getByRole('button', { name: 'Button 3' })).toHaveAttribute('aria-pressed', 'true')
  const then = await lit()
  await expect.poll(lit).toBeGreaterThan(then + 5)
  await accessible(page)
})

test('the timeline is drawn where it belongs and does not slide there', async ({ page }) => {
  await page.addInitScript(() => {
    const slid: string[] = []
    Object.assign(window, { slid })
    addEventListener('transitionrun', (e) => (e.target as Element).closest('[aria-label=Timeline]') && slid.push(e.propertyName), true)
  })
  for (const path of ['/', '/learn/one-line-at-a-time/', '/learn/swap/#2']) {
    await page.goto('about:blank')
    await page.goto(path)
    await expect(page.getByRole('group', { name: 'Timeline' })).toContainText('main')
    await page.waitForTimeout(300)
    expect(await page.evaluate(() => (window as unknown as { slid: string[] }).slid), path).toEqual([])
  }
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
  expect(seen.size).toBeGreaterThan(course.lessons.length + course.problems.length + course.sectors.length)
})

import { accessible, course, expect, guess, test, write } from './help'

test.use({ contextOptions: { reducedMotion: 'reduce' } })

test('an idea that caught somebody is remembered and asked about', async ({ page }) => {
  await page.goto('/')
  await page.getByLabel('Line 13 prints').fill('5 3')
  await page.getByRole('button', { name: 'Check' }).click()
  await expect(page.getByText('A function can change the variables I pass to it.')).toBeVisible()
  await accessible(page)

  await page.goto('/practice/')
  await expect(page.getByText('A function can change the variables I pass to it.')).toBeVisible()
  await expect(page.getByText('Caught you once')).toBeVisible()
  await accessible(page)
})

test('a session has ten questions and says how it went', async ({ page }) => {
  await page.goto('/practice/session/?topic=memory')
  for (let i = 1; i <= 10; i++) {
    await expect(page.getByRole('heading', { level: 2, name: `Question ${i}`, exact: true })).toBeVisible()
    const radio = page.getByRole('radio')
    const lines = page.getByRole('button', { name: /^Line \d+:/ })
    if (await radio.count()) await radio.first().check()
    else if (await lines.count()) await lines.nth(2).click()
    else await page.locator('main form input').fill('7')
    await page.getByRole('button', { name: 'Check my answer' }).click()
    await expect(page.getByRole('region', { name: 'What to do now' })).toContainText(/Right|Not this time/)
    if (i < 3) await accessible(page)
    const on = page.getByRole('button', { name: i === 10 ? 'See how it went' : 'Next question' })
    if (!(await on.isVisible())) await page.getByRole('button', { name: 'Show me why' }).click()
    await on.click()
  }
  await expect(page.getByRole('heading', { name: /of 10 right/ })).toBeVisible()
  await accessible(page)
})

test('progress can be carried to another computer', async ({ page, browser }) => {
  await page.goto('/practice/clamp/')
  await write(page, 'Your program', '// from the lab\n')
  await page.goto('/privacy/')
  const [file] = await Promise.all([
    page.waitForEvent('download'),
    page.getByRole('button', { name: 'Save my progress as a file' }).click(),
  ])
  const path = await file.path()

  const home = await (await browser.newContext({ baseURL: test.info().project.use.baseURL })).newPage()
  await home.goto('/privacy/')
  await accessible(home)
  await home
    .getByLabel('Go on from a file')
    .setInputFiles({ name: 'cat.json', mimeType: 'application/json', buffer: Buffer.from('{"cat":1}') })
  await expect(home.getByText('That file is not one of ours')).toBeVisible()
  await home.getByLabel('Go on from a file').setInputFiles(path)
  await expect(home.getByText('Done. You can go on where you were.')).toBeVisible()
  await home.goto('/practice/clamp/')
  await expect(home.getByRole('textbox', { name: 'Your program' })).toContainText('from the lab')
})

for (const p of course.problems) {
  test(`"${p.title}" can be solved`, async ({ page }) => {
    await page.goto(`/practice/${p.id}/`)
    await page.getByRole('button', { name: 'Run the checks' }).click()
    await expect(page.getByText(/checks pass\. Look|does not make sense/)).toBeVisible()
    await accessible(page)
    await write(page, 'Your program', p.solution)
    await page.getByRole('button', { name: 'Run the checks' }).click()
    await expect(page.getByText('All checks pass.')).toBeVisible()
    await page.getByRole('button', { name: 'Continue' }).click()
    const solved = page.getByRole('heading', { level: 2, name: 'Solved, the same way we did it' })
    const asked = page.getByRole('heading', { level: 2, name: 'Your own program' })
    await expect(solved.or(asked)).toBeVisible()
    // A few are so short that there is nothing in them to ask about.
    if (await asked.isVisible()) {
      await guess(page)
      await page.getByRole('button', { name: 'Continue' }).click()
    }
    await expect(solved).toBeVisible()
    await accessible(page)
  })
}

test('another way to solve a problem is shown next to ours, and it stays solved', async ({ page }) => {
  await page.goto('/practice/')
  await page.getByRole('link', { name: 'Not too low, not too high', exact: true }).click()
  const mine = 'int clamp(int x, int low, int high) {\n    while (x < low) x++;\n    while (x > high) x--;\n    return x;\n}\n'
  await write(page, 'Your program', mine)
  await page.getByRole('button', { name: 'Run the checks' }).click()
  await page.getByRole('button', { name: 'Continue' }).click()
  await guess(page)
  await page.getByRole('button', { name: 'Continue' }).click()
  await expect(page.getByRole('region', { name: 'Our program', exact: true })).toBeVisible()
  await expect(page.getByText('instructions in the longest of the checks')).toHaveCount(2)
  await accessible(page)
  await page.getByRole('link', { name: 'Choose another one' }).click()
  await expect(page.getByRole('listitem').filter({ hasText: 'Not too low, not too high' })).toContainText('solved')
})

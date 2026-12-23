import { accessible, expect, test } from './help'

test.use({ contextOptions: { reducedMotion: 'reduce' } })

test('an idea that caught somebody is remembered and asked about', async ({ page }) => {
  await page.goto('/')
  await page.getByLabel('Line 13 prints').fill('5 3')
  await page.getByRole('button', { name: 'Check' }).click()
  await expect(page.getByText('A function can change the variables I pass to it.')).toBeVisible()
  await accessible(page)

  await page.goto('/practice/')
  await expect(page.getByRole('heading', { name: 'A function can change the variables I pass to it.' })).toBeVisible()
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

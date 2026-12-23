import { accessible, expect, test, write } from './help'

test('a program of one’s own is run, looked at and passed on', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await page.goto('/machine/')
  await write(
    page,
    'Your program',
    '#include <stdio.h>\nint main(void) {\n    int last = 5;\n    int a[3];\n    for (int i = 0; i <= 3; i++) {\n        a[i] = 0;\n    }\n    printf("%d\\n", last);\n    return 0;\n}\n',
  )
  await page.getByRole('button', { name: 'Run it' }).click()
  await expect(page.getByText(/This writes a\[3\]/)).toBeVisible()
  await page.getByRole('button', { name: 'Step', exact: true }).click()
  await expect(page.getByText('last is now 5.')).toBeVisible()
  await expect(page.getByRole('row', { name: /last 5/ })).toBeVisible()
  await accessible(page)

  await page.getByRole('button', { name: 'Copy a link to this program' }).click()
  await expect(page.getByText('Copied.')).toBeVisible()
  const link = await page.evaluate(() => navigator.clipboard.readText())
  const other = await context.newPage()
  await other.goto(link)
  await expect(other.getByRole('textbox', { name: 'Your program' })).toContainText('int a[3];')
  await expect(other.getByText(/This writes a\[3\]/)).toBeVisible()
})

test('a mistake is explained where it is', async ({ page }) => {
  await page.goto('/machine/')
  await write(page, 'Your program', 'int main(void) {\n    int n = 3\n    return n;\n}\n')
  await page.getByRole('button', { name: 'Run it' }).click()
  await expect(page.getByRole('heading', { name: 'Line 2 is not C yet' })).toBeVisible()
  await expect(page.getByRole('textbox', { name: 'Your program' })).toContainText(/semicolon|;/)
  await accessible(page)
})

test('questions about it hide the pictures until they are answered', async ({ page }) => {
  await page.goto('/machine/')
  await page.getByRole('button', { name: 'Run it' }).click()
  await page.getByRole('button', { name: 'Ask me about it' }).click()
  await expect(page.getByText('Question 1 of 3')).toBeVisible()
  await expect(page.getByRole('region', { name: 'Memory, right now' })).toHaveCount(0)
  const radio = page.getByRole('radio', { name: /./ }).and(page.locator('main form input'))
  if (await radio.count()) await radio.first().check()
  else await page.locator('main form input').fill('1')
  await page.getByRole('button', { name: 'Check my answer' }).click()
  await expect(page.getByRole('region', { name: 'Memory, right now' })).toBeVisible()
})

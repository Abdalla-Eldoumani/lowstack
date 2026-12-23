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
  await page.getByText('As a table').click()
  await expect(page.getByRole('row', { name: '6 0 0 0 0 3', exact: true })).toBeVisible()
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

test('nobody ends up in front of an empty page', async ({ page }) => {
  await page.goto('/machine/')
  const run = page.getByRole('button', { name: 'Run it', exact: true })
  await page.getByText('RISC-V assembly').click()
  await run.click()
  await expect(page.getByText('It ended with 41 in a0.')).toBeVisible()

  await write(page, 'Your program', '#include <stdio.h>\nint main(void) {\n    int a = 3;\n    return a;\n}\n')
  await run.click()
  await page.getByRole('button', { name: 'Run it as C' }).click()
  await expect(page.getByRole('region', { name: 'Memory, right now' })).toBeVisible()
  await expect(page.getByRole('radio', { name: 'C', exact: true })).toBeChecked()

  await write(page, 'Your program', '')
  await run.click()
  await expect(page.getByText('There is no program yet.')).toBeVisible()
})

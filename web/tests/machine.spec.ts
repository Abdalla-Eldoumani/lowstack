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

test('a program that runs can still have notes under its lines, and gets words from a command line', async ({ page, context }) => {
  await context.grantPermissions(['clipboard-read', 'clipboard-write'])
  await page.goto('/machine/')
  await write(
    page,
    'Your program',
    '#include <stdio.h>\nint main(int argc, char *argv[]) {\n    double each = 7 / argc;\n    if (argc = 3)\n        printf("%s %d\\n", argv[2], each);\n    return 0;\n}\n',
  )
  await page.getByLabel('What stands after its name on the command line').fill('one "two words"')
  await page.getByRole('button', { name: 'Run it' }).click()
  await expect(page.getByText('The compiler has left notes under lines 4 and 5.')).toBeVisible()
  const editor = page.getByRole('textbox', { name: 'Your program' })
  await expect(editor).toContainText('This sets the variable instead of comparing it.')
  await expect(editor).toContainText('%d prints a whole number, and this is double.')
  await page.getByRole('button', { name: 'Step', exact: true }).click()
  await expect(page.getByRole('row', { name: /each 2\.0/ })).toBeVisible()
  await expect(page.getByRole('table', { name: 'Handed over' }).getByText('reads as "two words"')).toBeVisible()
  await accessible(page)

  await page.getByRole('button', { name: 'Copy a link to this program' }).click()
  await expect(page.getByText('Copied.')).toBeVisible()
  const link = await page.evaluate(() => navigator.clipboard.readText())
  const other = await context.newPage()
  await other.goto(link)
  await expect(other.getByLabel('What stands after its name on the command line')).toHaveValue('one "two words"')
  await expect(other.getByText('reads as "two words"')).toBeVisible()
})

test('registers for numbers with a fraction', async ({ page }) => {
  await page.goto('/machine/')
  await page.getByText('RISC-V assembly').click()
  await write(
    page,
    'Your program',
    '.data\nhalf: .double 0.5\n.text\nmain:\n  la x5, half\n  fld f10, 0(x5)\n  fadd.d fa0, fa0, fa0\n  li a7, 3\n  ecall\n  li a7, 10\n  ecall\n',
  )
  await page.getByRole('button', { name: 'Run it' }).click()
  const step = page.getByRole('button', { name: 'Step', exact: true })
  for (let i = 0; i < 3; i++) await step.click()
  await expect(page.getByRole('row', { name: /^fa0 1\.0/ })).toBeVisible()
  await expect(page.getByRole('row', { name: /^t0 0x6000/ })).toBeVisible()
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

test('a game starts when it is run, and the arrow keys steer it', async ({ page }) => {
  await page.goto('/machine/')
  await page.getByLabel('Load an example').selectOption({ label: 'Snake' })
  await page.getByRole('button', { name: 'Run it', exact: true }).click()
  await expect(page.getByRole('img', { name: /^A screen of/ })).toHaveAccessibleName(/[1-9]\d* of them/)
  await expect(page.getByText('with nobody at the buttons')).toBeVisible()

  const down = page.getByRole('button', { name: 'Button 1' })
  await page.keyboard.down('ArrowDown')
  await expect(down).toHaveAttribute('aria-pressed', 'true')
  await page.keyboard.up('ArrowDown')
  await expect(down).toHaveAttribute('aria-pressed', 'false')
  // In a text they move the cursor, as they do everywhere.
  await page.getByRole('textbox', { name: 'Your program' }).click()
  await page.keyboard.down('ArrowDown')
  await expect(down).toHaveAttribute('aria-pressed', 'false')
  await page.keyboard.up('ArrowDown')
  await accessible(page)

  await page.getByRole('button', { name: 'Switch it off' }).click()
  await expect(page.getByRole('button', { name: 'Switch it on' })).toBeVisible()
})

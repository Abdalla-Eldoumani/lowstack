import AxeBuilder from '@axe-core/playwright'
import { test as plain, expect, type Page } from '@playwright/test'
import { readFileSync } from 'node:fs'
import type { Course } from '../lib/course'

export const course = JSON.parse(readFileSync('generated/course.json', 'utf8')) as Course

/** A page on which nothing may go wrong behind the scenes. */
export const test = plain.extend<{ page: Page }>({
  page: async ({ page }, use) => {
    const wrong: string[] = []
    page.on('console', (m) => m.type() === 'error' && wrong.push(m.text()))
    page.on('pageerror', (e) => wrong.push(String(e)))
    await use(page)
    expect(wrong).toEqual([])
  },
})
export { expect }

/** Looks for what a machine can find of the WCAG 2.2 AA rules. */
export async function accessible(page: Page) {
  const { violations } = await new AxeBuilder({ page })
    .withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'])
    .analyze()
  expect(violations.map((v) => `${v.id}: ${v.nodes.map((n) => n.target.join(' ')).join(', ')}`)).toEqual([])
}

/** A text as the page prints it. */
export const printed = (text: string) => text.replaceAll('`', '').replaceAll("'", '’')

/** Gives wrong answers to the questions about somebody's own program, and lets the machine explain. */
export async function guess(page: Page) {
  const press = (name: string) => page.getByRole('button', { name, exact: true }).click()
  for (let last = false; !last;) {
    const radio = page.getByRole('radio')
    const lines = page.getByRole('button', { name: /^Line \d+:/ })
    if (await radio.count()) await radio.first().check()
    else if (await lines.count()) await lines.first().click()
    else await page.locator('main form input').fill('123456')
    await press('Check my answer')
    const on = page.getByRole('button', { name: /^(Continue|Next question)$/ })
    await expect(page.getByRole('region', { name: 'What to do now' })).toContainText(/Right|Not this time/)
    if (!(await on.isVisible())) await press('Show me why')
    last = (await on.textContent()) === 'Continue'
    if (!last) await on.click()
  }
}

/** Replaces what is in the editor. */
export async function write(page: Page, label: string, text: string) {
  await page.getByRole('textbox', { name: label }).click()
  await page.keyboard.press('ControlOrMeta+A')
  await page.keyboard.insertText(text)
}

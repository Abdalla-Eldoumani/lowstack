import type { Page } from '@playwright/test'
import { course, expect, test } from './help'

test.use({ contextOptions: { reducedMotion: 'reduce' } })

/** Presses Tab until something is reached. Whoever uses a keyboard cannot jump either. */
async function reach(page: Page, name: string | RegExp) {
  for (let i = 0; i < 60; i++) {
    await page.keyboard.press('Tab')
    const label = await page.evaluate(() => {
      const el = document.activeElement
      if (!el || el === document.body) return ''
      return el.getAttribute('aria-label') ?? (el as HTMLInputElement).labels?.[0]?.textContent ?? el.textContent ?? ''
    })
    if (typeof name === 'string' ? label === name : name.test(label)) return
  }
  throw new Error(`Tab never reaches ${name}`)
}

test('the first lesson can be done without a mouse', async ({ page }) => {
  const lesson = course.lessons[0]
  if (!lesson) throw new Error('there is no first lesson')
  await page.goto(`/learn/${lesson.id}/`)
  for (const [i, step] of lesson.step.entries()) {
    const heading = page.getByRole('heading', { level: 2, name: step.title, exact: true })
    // Every new step takes the reader to its heading, and Tab goes on from there.
    if (i > 0) await expect(heading).toBeFocused()
    if (step.kind === 'watch') {
      await reach(page, /^Run /)
      await page.keyboard.press('Enter')
    }
    if (step.kind === 'predict') {
      await reach(page, step.question.prompt.replaceAll('`', ''))
      await page.keyboard.type(step.question.answer)
      await page.keyboard.press('Enter')
      await expect(page.getByText('Right.', { exact: true })).toBeVisible()
    }
    if (step.kind === 'write') {
      await reach(page, 'Your program')
      await page.keyboard.press('ControlOrMeta+A')
      await page.keyboard.insertText(step.solution)
      await page.keyboard.press('ControlOrMeta+Enter')
      await expect(page.getByText('All checks pass.')).toBeVisible()
      await page.keyboard.press('Escape')
    }
    if (step.kind === 'own') return
    await reach(page, 'Continue')
    await page.keyboard.press('Enter')
  }
})

test('Escape and Tab lead out of the editor', async ({ page }) => {
  await page.goto('/machine/')
  await reach(page, 'Your program')
  await page.keyboard.press('Tab')
  await expect(page.getByRole('textbox', { name: 'Your program' })).toBeFocused()
  await page.keyboard.press('Escape')
  await page.keyboard.press('Tab')
  await expect(page.getByRole('button', { name: 'Run it' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('button', { name: 'Step', exact: true })).toBeVisible()
})

test('the first stop skips the menu', async ({ page }) => {
  await page.goto('/roadmaps/')
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await page.keyboard.press('Tab')
  const inside = await page.evaluate(() => document.querySelector('main')?.contains(document.activeElement))
  expect(inside).toBe(true)
})

test('the timeline and the memory can be read without seeing them', async ({ page }) => {
  await page.goto('/machine/')
  await page.getByRole('button', { name: 'Run it' }).click()
  const said = page.locator('p[aria-live]')
  await page.getByRole('button', { name: 'Step', exact: true }).focus()
  for (const text of ['a is now {5, 2, 8, 1}.', 'best now points to a[0].']) {
    await page.keyboard.press('Enter')
    await expect(said).toHaveText(text)
  }
  await expect(page.getByRole('table', { name: /main/ }).getByRole('row', { name: /best .*points to a\[0\]/ })).toBeVisible()
})

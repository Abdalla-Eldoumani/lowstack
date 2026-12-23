import { accessible, course, expect, guess, printed, test, write } from './help'

// Runs jump to their end instead of playing, for people who ask their device for less motion.
test.use({ contextOptions: { reducedMotion: 'reduce' } })

for (const lesson of course.lessons) {
  test(`somebody who knows everything gets through "${lesson.title}"`, async ({ page }) => {
    await page.goto(`/learn/${lesson.id}/`)
    const press = (name: string | RegExp) => page.getByRole('button', { name, exact: typeof name === 'string' }).click()

    for (const [i, step] of lesson.step.entries()) {
      await expect(page.getByRole('heading', { level: 2, name: step.title, exact: true })).toBeVisible()
      await accessible(page)
      switch (step.kind) {
        case 'read':
          break
        case 'predict': {
          const { form, answer, step: now } = step.question
          const table = page.getByText('As a table')
          if (await table.count()) {
            await table.click()
            // A question is open, so the table ends where the run stands.
            expect(await page.locator('details tbody tr').count()).toBeLessThanOrEqual(now + 1)
          }
          if (form === 'choice') await page.getByRole('radio', { name: answer, exact: true }).check()
          else await page.locator('main form input').fill(form === 'line' ? answer.replace('line ', '') : answer)
          await press('Check my answer')
          await expect(page.getByText('Right.', { exact: true })).toBeVisible()
          await press('Watch it happen')
          await accessible(page)
          break
        }
        case 'watch':
          await press(/^Run (it|to )/)
          // A board runs at its own speed, for seconds sometimes.
          await expect(page.getByText('Read what happened, then go on.')).toBeVisible({ timeout: 15_000 })
          break
        case 'write':
          // Something that is only there to be tried passes as it is.
          if (!step.open) {
            await press('Run the checks')
            await expect(page.getByText(/checks pass\. Look|does not make sense/)).toBeVisible()
          }
          await write(page, 'Your program', step.solution)
          await press('Run the checks')
          await expect(page.getByText('All checks pass.')).toBeVisible()
          await accessible(page)
          break
        case 'own':
          await guess(page)
          break
      }
      await press('Continue')
      expect(new URL(page.url()).hash).toBe(`#${i + 2}`)
    }
    await expect(page.getByRole('heading', { level: 2, name: `You can now ${printed(lesson.can)}` })).toBeVisible()
    await accessible(page)
  })
}

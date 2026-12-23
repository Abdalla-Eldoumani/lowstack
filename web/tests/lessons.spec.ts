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

test('a press that comes too early leads to where the answer goes', async ({ page }) => {
  await page.setViewportSize({ width: 390, height: 844 })
  for (const [path, role] of [
    ['/learn/swap/', 'textbox'],
    ['/learn/addresses/#3', 'radio'],
  ] as const) {
    await page.goto(path)
    const place = page.locator('main form').getByRole(role).first()
    await page.getByRole('button', { name: 'Check my answer' }).click()
    await expect(page.getByText('Write or pick an answer first.')).toBeVisible()
    await expect(place).toBeFocused()
    const [there, bar] = [await place.boundingBox(), await page.locator('[data-bar]').boundingBox()]
    expect(there && bar && there.y + there.height < bar.y, path).toBe(true)
  }
})

test('the marked line stays in view on a low screen', async ({ page }) => {
  await page.setViewportSize({ width: 1366, height: 620 })
  const seen = () =>
    expect
      .poll(() =>
        page.evaluate(() => {
          const line = document.querySelector('pre [aria-current]')
          const box = line?.closest('pre')?.getBoundingClientRect()
          const row = line?.getBoundingClientRect()
          return Boolean(row && box && row.top >= box.top && row.bottom <= box.bottom && row.bottom <= innerHeight - 60)
        }),
      )
      .toBe(true)
  // Two programs of more than 30 lines: one that is watched and one that asks about its end.
  await page.goto('/learn/tree/')
  await seen()
  await page.getByRole('button', { name: /^Run (it|to )/ }).click()
  await page.getByRole('button', { name: 'Back to the start' }).click()
  await seen()
  for (let i = 0; i < 12; i++) {
    await page.getByRole('button', { name: 'Step', exact: true }).click()
    await seen()
  }
  await page.goto('/learn/tree/#2')
  await expect(page.getByRole('heading', { level: 2, name: course.lessons.find((l) => l.id === 'tree')?.step[1]?.title })).toBeVisible()
  await seen()
})

for (let part = 0; part < 4; part++) {
  test(`every step can be opened by its address, before the machine has arrived (${part + 1} of 4)`, async ({ page }) => {
    test.slow()
    // The machine never comes. What there is to read and to answer has to be there without it.
    await page.route('**/*.wasm', () => {})
    for (const lesson of course.lessons.filter((_, i) => i % 4 === part)) {
      for (const [i, step] of lesson.step.entries()) {
        await page.goto(`/learn/${lesson.id}/?${i + 1}#${i + 1}`, { waitUntil: 'commit' })
        await expect(page.getByRole('heading', { level: 2, name: step.title, exact: true })).toBeVisible()
        if (step.kind === 'predict' && step.question.form === 'choice') {
          await expect(page.getByRole('radio', { name: step.question.answer, exact: true })).toBeVisible()
        }
      }
    }
  })
}

test('nothing is lost that somebody does before the machine has arrived', async ({ page }) => {
  let arrive = () => {}
  await page.route('**/*.wasm', async (route) => {
    await new Promise<void>((done) => (arrive = done))
    await route.continue()
  })
  const now = page.getByRole('region', { name: 'What to do now' })

  const [first] = course.lessons.find((l) => l.id === 'swap')?.step ?? []
  if (first?.kind !== 'predict') throw new Error('this lesson no longer starts with a question')
  await page.goto('/learn/swap/')
  await expect(now).toContainText('write down what it prints')
  await page.locator('main form input').fill(first.question.answer)
  await now.getByRole('button', { name: 'Check my answer' }).click()
  await expect(now).toContainText('Starting the machine.')
  arrive()
  await expect(now).toContainText('Right.')

  await page.goto('/learn/one-line-at-a-time/')
  await now.getByRole('button', { name: 'Run to the end' }).click()
  await expect(now).toContainText('Starting the machine.')
  arrive()
  await expect(now).toContainText('Read what happened, then go on.')

  await page.goto('/machine/')
  await page.getByRole('button', { name: 'Run it', exact: true }).click()
  const waiting = page.getByRole('button', { name: 'Starting the machine' })
  await expect(waiting).toBeVisible()
  arrive()
  await expect(waiting).toBeHidden()
  await expect(page.getByRole('heading', { name: 'What it did' })).toBeVisible()
})

import type { Browser, Page } from '@playwright/test'
import { accessible, course, expect, test, write } from './help'

const LARGEST = `#include <stdio.h>

int main(void) {
    int a[8];
    int n;
    scanf("%d", &n);
    for (int i = 0; i < n; i++) {
        scanf("%d", &a[i]);
    }
    int best = a[0];
    for (int i = 1; i < n; i++) {
        if (a[i] > best) {
            best = a[i];
        }
    }
    printf("%d\\n", best);
    return 0;
}
`

const wrong: string[] = []

/** Somebody with a browser and an account of their own. */
async function person(browser: Browser, name: string): Promise<Page> {
  const page = await (await browser.newContext({ baseURL: test.info().project.use.baseURL })).newPage()
  page.on('pageerror', (e) => wrong.push(`${name}: ${e}`))
  await page.goto('/class/')
  await page.getByRole('button', { name: 'I am new here' }).click()
  await page.getByLabel('Your name').fill(name)
  await page.getByLabel('Your university email').fill(`${name.toLowerCase().replace(' ', '.')}@example.edu`)
  await page.getByLabel('Password').fill('three words in a row')
  await page.getByRole('button', { name: 'Make my account' }).click()
  await expect(page.getByRole('heading', { name: 'Your classes' })).toBeVisible()
  return page
}

test('a lab, from the task to the grades', async ({ browser }) => {
  const teacher = await person(browser, 'Rosa Quintero')
  await accessible(teacher)
  await teacher.getByLabel('Name of the course').fill('Computer Organization')
  await teacher.getByLabel('Term').fill('Winter 2027')
  await teacher.getByRole('button', { name: 'Make the class' }).click()
  await expect(teacher.getByRole('heading', { name: 'Computer Organization' })).toBeVisible()
  // To the list of classes and back, which is the same page with another address.
  await teacher.getByRole('main').getByRole('link', { name: 'Your classes' }).click()
  await expect(teacher.getByRole('heading', { name: 'Your classes' })).toBeVisible()
  await teacher.getByRole('link', { name: 'Computer Organization' }).click()
  await expect(teacher.getByRole('heading', { name: 'Computer Organization' })).toBeVisible()
  const code = (await teacher.getByText(/^[A-Z0-9]{6}$/).textContent()) ?? ''

  // The instructor sets a task of their own, with a test that students do not see.
  await teacher.getByRole('link', { name: 'New assignment' }).click()
  await teacher.getByLabel('Title').fill('Largest of n numbers')
  await teacher.getByLabel('What students have to do').fill('Read `n`, then `n` numbers, and print the largest.')
  await teacher.getByLabel('Input').fill('4\n3 9 2 7')
  await teacher.getByLabel('What it should print').fill('9')
  await teacher.getByRole('button', { name: 'Add a test' }).click()
  await teacher.getByLabel('Input').nth(1).fill('3\n-5 -2 -9')
  await teacher.getByLabel('What it should print').nth(1).fill('-2')
  await teacher.getByLabel('Hidden').nth(1).check()
  await write(teacher, 'Your solution', LARGEST)
  await teacher.getByRole('button', { name: 'Run the checks on it' }).click()
  await expect(teacher.getByText('All of them pass.', { exact: true })).toBeVisible()
  await accessible(teacher)
  await teacher.getByRole('button', { name: 'Give it to the class' }).click()
  await expect(teacher.getByRole('heading', { name: 'Largest of n numbers' })).toBeVisible()
  const address = teacher.url()

  // A student joins and hands in a program that is wrong for negative numbers.
  const student = await person(browser, 'Bea Lindqvist')
  await student.getByLabel('The code from your instructor').fill(code.toLowerCase())
  await student.getByRole('button', { name: 'Join' }).click()
  await student.getByRole('link', { name: 'Largest of n numbers' }).click()
  await write(student, 'Your program', LARGEST.replace('best = a[0]', 'best = 0'))
  await student.getByRole('button', { name: 'Hand in' }).click()
  await expect(student.getByText(/2 of 3 checks pass/)).toBeVisible()
  await expect(student.getByText('One more check is not shown. It did not pass.')).toBeVisible()
  await expect(student.getByRole('list', { name: 'Checks' }).getByTitle('does not pass')).toHaveCount(0)
  await accessible(student)

  // This student is allowed twice the time.
  await teacher.reload()
  await teacher.getByRole('link', { name: 'Computer Organization' }).click()
  await Promise.all([
    teacher.waitForResponse((r) => r.url().includes('/people/') && r.ok()),
    teacher.getByLabel('Time in lab checks for Bea Lindqvist').selectOption('twice as long'),
  ])
  await accessible(teacher)

  // The check opens with a code that only people in the room get to see.
  await teacher.goto(address)
  await teacher.getByLabel('Questions').fill('2')
  await teacher.getByRole('button', { name: 'Open it' }).click()
  await expect(teacher.getByRole('heading', { name: 'The lab check is open' })).toBeVisible()
  await expect(teacher.getByText('8 minutes for each student from when they begin. More for 1 of them.')).toBeVisible()
  await accessible(teacher)
  const word = (await teacher.getByText(/^[A-Z0-9]{5}$/).textContent()) ?? ''
  await student.reload()
  await expect(student.getByText('2 questions about the program you handed in, 16 minutes.')).toBeVisible()
  await student.getByRole('link', { name: 'Take the check' }).click()
  await student.getByLabel('The code your instructor has given you').fill(word)
  await student.getByRole('button', { name: 'Begin' }).click()
  for (const n of [1, 2]) {
    await expect(student.getByRole('heading', { name: `Question ${n} of 2` })).toBeVisible()
    await expect(student.getByText('In this run, somebody types:')).toBeVisible()
    await accessible(student)
    const radio = student.getByRole('radio')
    if (await radio.count()) await radio.first().check()
    else await student.locator('main form input').fill('9')
    await student.getByRole('button', { name: /^Send my/ }).click()
  }
  await expect(student.getByText(/as soon as your instructor closes the check/)).toBeVisible()

  // Once it is closed, both see the answers, and the grades can be taken along.
  await teacher.getByRole('button', { name: 'Close it' }).click()
  await expect(teacher.getByText('1 of 1 handed in, 1 did the lab check.')).toBeVisible()
  await teacher.getByRole('button', { name: 'Bea Lindqvist' }).last().click()
  await expect(teacher.getByRole('heading', { name: 'Bea Lindqvist' })).toBeFocused()
  await expect(teacher.getByText(/The machine says|Right:/).first()).toBeVisible()
  await accessible(teacher)
  await student.reload()
  await expect(student.getByText(/The machine says|Right:/).first()).toBeVisible()
  await accessible(student)
  const [file] = await Promise.all([teacher.waitForEvent('download'), teacher.getByRole('link', { name: 'for Brightspace' }).click()])
  expect(file.suggestedFilename()).toMatch(/\.csv$/)

  // Nobody else gets in.
  const eve = await person(browser, 'Eve Other')
  await eve.goto(address)
  await expect(eve.getByRole('heading', { name: 'There is no such assignment' })).toBeVisible()
  expect(wrong).toEqual([])
})

test('tests that call a function, for a program without main', async ({ browser }) => {
  const teacher = await person(browser, 'Nadia Petrov')
  await teacher.getByLabel('Name of the course').fill('Systems Programming')
  await teacher.getByLabel('Term').fill('Fall 2027')
  await teacher.getByRole('button', { name: 'Make the class' }).click()
  const code = (await teacher.getByText(/^[A-Z0-9]{6}$/).textContent()) ?? ''
  await teacher.getByRole('link', { name: 'New assignment' }).click()
  await teacher.getByLabel('Title').fill('Two functions')
  await teacher.getByLabel('What students have to do').fill('Write `mean` and `reverse`.')
  await teacher.getByLabel('Test 1').selectOption('calls a function and looks at what it gives back')
  await teacher.getByLabel('The call').fill('mean({7, 8, 9, 6}, n)')
  await teacher.getByLabel('What it should give back').fill('7.5')
  await teacher.getByRole('button', { name: 'Add a test' }).click()
  await teacher.getByLabel('Test 2').selectOption('calls a function and looks at what it did to an array or a text')
  await teacher.getByLabel('The call').nth(1).fill('reverse({1, 2, 3}, 3)')
  await teacher.getByLabel('What should be in it afterwards').fill('{3, 2, 1}')
  const functions = `double mean(const int *a, int n) {
    int sum = 0;
    for (int i = 0; i < n; i++)
        sum += a[i];
    return (double)sum / n;
}

void reverse(int *a, int n) {
    for (int i = 0; i < n / 2; i++) {
        int t = a[i];
        a[i] = a[n - 1 - i];
        a[n - 1 - i] = t;
    }
}
`
  await write(teacher, 'Your solution', functions)
  const run = teacher.getByRole('button', { name: 'Run the checks on it' })
  await run.click()
  await expect(teacher.getByText('Write the call as in C, with the values in it')).toBeVisible()
  await accessible(teacher)
  await teacher.getByLabel('The call').first().fill('mean({7, 8, 9, 6}, 4)')
  await run.click()
  await expect(teacher.getByText('All of them pass.', { exact: true })).toBeVisible()
  await teacher.getByRole('button', { name: 'Give it to the class' }).click()
  await expect(teacher.getByRole('heading', { name: 'Two functions' })).toBeVisible()
  const address = teacher.url()

  const student = await person(browser, 'Tomas Berg')
  await student.getByLabel('The code from your instructor').fill(code)
  await student.getByRole('button', { name: 'Join' }).click()
  await student.getByRole('link', { name: 'Two functions' }).click()
  await write(student, 'Your program', functions.replace('(double)sum', 'sum'))
  await student.getByRole('button', { name: 'Try the checks' }).click()
  await expect(student.getByText('mean({7, 8, 9, 6}, 4) should give 7.5, and gives 7.0.')).toBeVisible()
  await expect(
    student.getByText(/2 of 3 checks in the list pass. The first one that does not is “.*”. Nothing handed in yet./),
  ).toBeVisible()
  await expect(student.getByText('reverse({1, 2, 3}, 3) leaves {3, 2, 1}')).toBeVisible()
  await write(student, 'Your program', functions)
  await student.getByRole('button', { name: 'Hand in' }).click()
  await expect(student.getByText(/3 of 3 checks pass/)).toBeVisible()

  await teacher.goto(address)
  await teacher.getByLabel('Questions').fill('1')
  await teacher.getByRole('button', { name: 'Open it' }).click()
  const word = (await teacher.getByText(/^[A-Z0-9]{5}$/).textContent()) ?? ''
  await student.reload()
  await student.getByRole('link', { name: 'Take the check' }).click()
  await student.getByLabel('The code your instructor has given you').fill(word)
  await student.getByRole('button', { name: 'Begin' }).click()
  await expect(student.getByRole('heading', { name: 'Question 1 of 1' })).toBeVisible()
  await expect(student.getByText('mean({7, 8, 9, 6}, 4)')).toBeVisible()
  expect(wrong).toEqual([])
})

test('a busy server is asked again, and the visitor only has to wait', async ({ browser }) => {
  const page = await person(browser, 'Ines Carvalho')
  let asked = 0
  await page.route('**/api/classes', (route) =>
    ++asked < 3
      ? route.fulfill({ status: 503, contentType: 'application/json', body: '{"error":"The server is busy."}' })
      : route.continue(),
  )
  await page.getByLabel('Name of the course').fill('Operating Systems')
  await page.getByLabel('Term').fill('Fall 2027')
  await page.getByRole('button', { name: 'Make the class' }).click()
  await expect(page.getByRole('heading', { name: 'Operating Systems' })).toBeVisible({ timeout: 15_000 })
  expect(asked).toBe(3)
})

test('an account gets a new password, and goes', async ({ browser }) => {
  const page = await person(browser, 'Omar Haddad')
  await page.getByRole('button', { name: 'Change my password' }).click()
  await page.getByLabel('The password you have now').fill('three words in a row')
  await page.getByLabel('A new one').fill('four words in a row')
  await accessible(page)
  await page.getByRole('button', { name: 'Change it' }).click()
  await expect(page.getByText('You have a new password.')).toBeVisible()

  await page.getByRole('button', { name: 'Sign out' }).click()
  const enter = async (password: string) => {
    await page.getByLabel('Your university email').fill('omar.haddad@example.edu')
    await page.getByLabel('Password').fill(password)
    await page.getByRole('button', { name: 'Sign in' }).click()
  }
  await enter('three words in a row')
  await expect(page.getByText('The email or the password is wrong.')).toBeVisible()
  await enter('four words in a row')
  await page.getByRole('button', { name: 'Delete my account' }).click()
  await page.getByRole('button', { name: 'Yes, delete omar.haddad@example.edu and all of it' }).click()
  await expect(page.getByRole('heading', { name: 'Sign in' })).toBeVisible()
  await enter('four words in a row')
  await expect(page.getByText('The email or the password is wrong.')).toBeVisible()
})

test('somebody who comes to teach is asked to make a class', async ({ page }) => {
  await page.goto('/teach/')
  await page.getByRole('link', { name: 'Make a class' }).click()
  await expect(page.getByRole('heading', { name: 'Make an account' })).toBeVisible()
  await page.getByLabel('Your name').fill('Lena Fischer')
  await page.getByLabel('Your university email').fill('lena.fischer@example.edu')
  await page.getByLabel('Password').fill('three words in a row')
  await page.getByRole('button', { name: 'Make my account' }).click()
  await expect(page.getByRole('main').getByRole('heading', { level: 2 }).first()).toHaveText('Teach a class')
  await accessible(page)
})

test('tasks of ours can be given to a class, with a board or without', async ({ browser }) => {
  const teacher = await person(browser, 'Nora Lindahl')
  await teacher.getByLabel('Name of the course').fill('Embedded Systems')
  await teacher.getByLabel('Term').fill('Winter 2028')
  await teacher.getByRole('button', { name: 'Make the class' }).click()
  const code = (await teacher.getByText(/^[A-Z0-9]{6}$/).textContent()) ?? ''
  const back = teacher.url()
  const student = await person(browser, 'Emil Novak')
  await student.getByLabel('The code from your instructor').fill(code)
  await student.getByRole('button', { name: 'Join' }).click()
  await expect(student.getByRole('heading', { name: 'Embedded Systems' })).toBeVisible()
  const home = student.url()

  for (const id of ['magic-square', 'count-the-presses']) {
    const p = course.problems.find((x) => x.id === id)
    if (!p) throw new Error(`there is no problem ${id}`)
    await teacher.goto(back)
    await teacher.getByRole('link', { name: 'New assignment' }).click()
    await teacher.getByLabel('Begin with').selectOption({ label: p.title })
    await expect(teacher.getByLabel('Title')).toHaveValue(p.title)
    await teacher.getByRole('button', { name: 'Run the checks on it' }).click()
    await expect(teacher.getByText('All of them pass.', { exact: true })).toBeVisible()
    await accessible(teacher)
    await teacher.getByRole('button', { name: 'Give it to the class' }).click()
    await expect(teacher.getByRole('heading', { name: p.title })).toBeVisible()

    await student.goto(home)
    await student.getByRole('link', { name: p.title }).click()
    await write(student, 'Your program', p.solution)
    await student.getByRole('button', { name: 'Hand in' }).click()
    await expect(student.getByText(new RegExp(`${p.exercise.checks.length} of ${p.exercise.checks.length} checks pass`))).toBeVisible()
  }

  // A week more for everybody, and next term the same tasks again.
  await teacher.getByRole('button', { name: 'Change the text or the date' }).click()
  await teacher.getByLabel('Due (may be empty)').fill('2028-02-01T23:59')
  await accessible(teacher)
  await teacher.getByRole('button', { name: 'Save' }).click()
  await expect(teacher.getByText(/^Due .*Feb/)).toBeVisible()
  await student.reload()
  await expect(student.getByText(/Due .*Feb/)).toBeVisible()

  await teacher.goto('/class/')
  await teacher.getByLabel('Name of the course').fill('Embedded Systems')
  await teacher.getByLabel('Term').fill('Fall 2028')
  await teacher.getByRole('button', { name: 'Make the class' }).click()
  await expect(teacher.getByText('Fall 2028', { exact: true })).toBeVisible()
  await accessible(teacher)
  await teacher.getByRole('button', { name: 'Take them over' }).click()
  await expect(teacher.getByText('no due date, 0 of 0 handed in')).toHaveCount(2)
  expect(wrong).toEqual([])
})

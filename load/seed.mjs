// Fills an empty server with classes, students and their programs, so that load.js has something to
// ask about. The server has to run with --behind-proxy, because one address may not register this often.
//
//   node load/seed.mjs http://127.0.0.1:8081 1000 > /tmp/people.json

const [base = 'http://127.0.0.1:8081', wanted = '1000'] = process.argv.slice(2)
const CLASS = 200
const ASSIGNMENTS = 4

let requests = 0
function visitor() {
  let cookie = ''
  return async (method, path, body) => {
    const r = await fetch(`${base}/api${path}`, {
      method,
      headers: {
        ...(body ? { 'content-type': 'application/json' } : {}),
        ...(cookie ? { cookie } : {}),
        'x-forwarded-for': `10.0.${(requests++ >> 8) % 256}.${requests % 256}`,
      },
      body: body && JSON.stringify(body),
    })
    cookie = r.headers.get('set-cookie')?.split(';')[0] ?? cookie
    const text = await r.text()
    if (!r.ok) throw new Error(`${method} ${path}: ${r.status} ${text}`)
    return { ...JSON.parse(text), cookie }
  }
}

const head = '#include <stdio.h>\n#include <stdlib.h>\n\n'
const main = `
int main(void) {
    int a[40];
    int n;
    scanf("%d", &n);
    for (int i = 0; i < n; i++) {
        a[i] = (i * 37 + 11) % 100;
    }
    sort(a, n);
    for (int i = 0; i < n; i++) {
        printf("%d ", a[i]);
    }
    printf("\\n");
    return 0;
}
`
// Three ways in which students write a sort. With 40 numbers the slowest takes about 10,000 steps.
const programs = [
  `void sort(int *a, int n) {
    for (int i = 0; i < n; i++) {
        for (int j = 0; j + 1 < n - i; j++) {
            if (a[j] > a[j + 1]) {
                int t = a[j];
                a[j] = a[j + 1];
                a[j + 1] = t;
            }
        }
    }
}
`,
  `void sort(int *a, int n) {
    for (int i = 1; i < n; i++) {
        int x = a[i];
        int j = i - 1;
        while (j >= 0 && a[j] > x) {
            a[j + 1] = a[j];
            j--;
        }
        a[j + 1] = x;
    }
}
`,
  `void swap(int *a, int *b) {
    int t = *a;
    *a = *b;
    *b = t;
}

void sort(int *a, int n) {
    for (int i = 0; i < n - 1; i++) {
        int least = i;
        for (int j = i + 1; j < n; j++) {
            if (a[j] < a[least]) {
                least = j;
            }
        }
        swap(&a[i], &a[least]);
    }
}
`,
]
const sorted = (n) =>
  Array.from({ length: n }, (_, i) => (i * 37 + 11) % 100)
    .sort((a, b) => a - b)
    .join(' ')

const task = (title) => ({
  title,
  text: 'Write `sort`. It puts the `n` numbers of `a` in order, the smallest first.',
  start: `${head}void sort(int *a, int n) {\n}\n${main}`,
  hidden: [1],
  due: null,
  exercise: {
    lang: 'c',
    inputs: { stdin: '8' },
    checks: [
      { name: 'Eight numbers', kind: 'prints', stdin: '8', text: sorted(8) },
      { name: 'Forty numbers', kind: 'prints', stdin: '40', text: sorted(40) },
      { name: 'One number', kind: 'prints', stdin: '1', text: sorted(1) },
      { name: 'Nothing goes wrong in memory', kind: 'clean' },
    ],
  },
})

const people = []
const total = Number(wanted)
for (let first = 0; first < total; first += CLASS) {
  const teacher = visitor()
  const k = first / CLASS
  const password = 'a long enough password'
  await teacher('POST', '/register', { email: `teacher${k}@example.edu`, name: `Teacher ${k}`, password })
  const room = await teacher('POST', '/classes', { name: `Class ${k}`, term: 'Load' })
  const work = []
  for (let i = 0; i < ASSIGNMENTS; i++) {
    const { id } = await teacher('POST', `/classes/${room.id}/assignments`, task(`Sort ${i + 1}`))
    const { code } = await teacher('POST', `/assignments/${id}/check`, { minutes: 90, questions: 4 })
    work.push({ id, code })
  }
  for (let i = first; i < Math.min(total, first + CLASS); i += 8) {
    await Promise.all(
      Array.from({ length: Math.min(8, total - i, first + CLASS - i) }, async (_, d) => {
        const me = visitor()
        await me('POST', '/register', { email: `student${i + d}@example.edu`, name: `Student ${i + d}`, password })
        await me('POST', '/classes/join', { code: room.code })
        const source = head + programs[(i + d) % programs.length] + main
        let cookie = ''
        for (const w of work) ({ cookie } = await me('POST', `/assignments/${w.id}/submissions`, { source }))
        people[i + d] = { cookie, source, work }
      }),
    )
  }
  console.error(`${Math.min(total, first + CLASS)} of ${total}`)
}
console.log(JSON.stringify(people))

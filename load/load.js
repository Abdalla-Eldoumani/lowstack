// How many students one server can take. Needs k6 2.x and the people that seed.mjs made.
//
//   k6 run -e PEOPLE=/tmp/people.json -e MODE=sessions -e RATE=5 load/load.js
//
// MODE     sessions  students arrive RATE times a second and do what students do, with time to think
//          spike     the same, jumping from a tenth of RATE to RATE and back
//          sit       only the request that begins a lab check, RATE times a second
//          submit    only the request that hands in a program
//          login     only signing in
// THINK    1 is the time a person takes. Smaller numbers keep the generator small.
// SHARE    the part of the sessions that are lab checks, the others hand in. 0.5 unless given.
//
// Arrivals do not wait for the server. A generator that waits offers less load just when the server
// is slow, and then reports that all is well.

import { check, sleep } from 'k6'
import { SharedArray } from 'k6/data'
import exec from 'k6/execution'
import http from 'k6/http'

const { BASE = 'http://127.0.0.1:8081', PEOPLE = '/tmp/people.json', MODE = 'sessions', DURATION = '60s' } = __ENV
const RATE = Number(__ENV.RATE || 5)
const THINK = Number(__ENV.THINK || 1)
const SHARE = Number(__ENV.SHARE || 0.5)
/** Where in the list to begin, so that a second run finds people who have not sat the check yet. */
const FROM = Number(__ENV.FROM || 0)

const people = new SharedArray('people', () => JSON.parse(open(PEOPLE)))

const long = MODE === 'sessions' || MODE === 'spike'
// A lab check holds somebody for about two minutes. Little's law, and half as much again.
const seats = Math.ceil(RATE * (long ? 130 * THINK + 2 : 1) * 1.5) + 10
const arrivals = { timeUnit: '1s', preAllocatedVUs: seats, maxVUs: seats * 2, exec: long ? 'session' : MODE }
const low = Math.max(1, Math.round(RATE / 10))

export const options = {
  scenarios: {
    load:
      MODE === 'spike'
        ? {
            ...arrivals,
            executor: 'ramping-arrival-rate',
            startRate: low,
            stages: [
              { target: low, duration: '20s' },
              { target: RATE, duration: '10s' },
              { target: RATE, duration: '40s' },
              { target: low, duration: '10s' },
              { target: low, duration: '40s' },
            ],
          }
        : { ...arrivals, executor: 'constant-arrival-rate', rate: RATE, duration: DURATION },
  },
  thresholds: {
    'http_req_duration{expected_response:true}': ['p(95)<500', 'p(99)<1000'],
    http_req_failed: ['rate<0.01'],
    // A dropped arrival means that the generator was too small, and the run says nothing.
    dropped_iterations: ['count<1'],
    'http_req_duration{name:sit}': [],
    'http_req_duration{name:submit}': [],
    'http_req_duration{name:answer}': [],
    'http_req_duration{name:login}': [],
  },
  summaryTrendStats: ['med', 'p(95)', 'p(99)', 'max'],
}

const think = (from, to) => THINK > 0 && sleep((from + Math.random() * (to - from)) * THINK)

/** Everybody once, then everybody again with the next assignment. */
function somebody() {
  const n = FROM + exec.scenario.iterationInTest
  const me = people[n % people.length]
  const work = me.work[Math.floor(n / people.length) % me.work.length]
  const send = (method, path, name, body) => {
    const r = http.request(method, `${BASE}/api${path}`, body ? JSON.stringify(body) : null, {
      headers: { 'Content-Type': 'application/json', Cookie: me.cookie, 'X-Forwarded-For': `10.1.${(n >> 8) % 256}.${n % 256}` },
      tags: { name },
    })
    check(r, { [`${name} answers`]: (x) => x.status === 200 }, { name })
    return r
  }
  return { n, me, work, send }
}

export function sit() {
  const { work, send } = somebody()
  return send('POST', `/assignments/${work.id}/sitting`, 'sit', { code: work.code })
}

export function submit() {
  const { me, work, send } = somebody()
  return send('POST', `/assignments/${work.id}/submissions`, 'submit', { source: me.source })
}

export function login() {
  const { n, send } = somebody()
  send('POST', '/login', 'login', { email: `student${n % people.length}@example.edu`, password: 'a long enough password' })
}

export function session() {
  const { me, work, send } = somebody()
  send('GET', '/me', 'me')
  send('GET', `/assignments/${work.id}`, 'assignment')
  if (Math.random() >= SHARE) {
    // The page has checked the program many times before this. The server does it once, when it counts.
    think(20, 60)
    send('POST', `/assignments/${work.id}/submissions`, 'submit', { source: me.source })
    think(5, 10)
    send('GET', `/assignments/${work.id}`, 'assignment')
    return
  }
  think(5, 20)
  let r = send('POST', `/assignments/${work.id}/sitting`, 'sit', { code: work.code })
  while (r.status === 200) {
    const s = r.json()
    if (s.done) break
    think(15, 45)
    r = send('POST', `/sittings/${s.id}`, 'answer', { n: s.n, given: s.options ? s.options[0] : '7' })
  }
}

// Shell, routing, saved state, and every screen except the lesson workspace.
(function () {
  const C = window.LSContent;
  const $ = (s, r = document) => r.querySelector(s);
  const $$ = (s, r = document) => [...r.querySelectorAll(s)];
  const esc = s => String(s).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
  // Storage can be missing or refuse writes (private mode, embedded frames).
  const store = {
    get(k, d) { try { const v = localStorage.getItem('lowstack:' + k); return v ? JSON.parse(v) : d; } catch (e) { return d; } },
    set(k, v) { try { localStorage.setItem('lowstack:' + k, JSON.stringify(v)); } catch (e) { /* keep running without it */ } },
    clear() { try { Object.keys(localStorage).filter(k => k.startsWith('lowstack:')).forEach(k => localStorage.removeItem(k)); } catch (e) { /* nothing to clear */ } },
  };
  const COURSE = { code: 'LOW-4821', name: 'Computer Organization', term: 'Winter 2027', school: 'Demo University' };
  const seedAssignments = () => [
    { id: 'a1', title: 'A1: Read a crash', lesson: 'crash', due: '2027-01-22', points: 5 },
    { id: 'a2', title: 'A2: Fix swap with pointers', lesson: 'swap', due: '2027-01-29', points: 10 },
    { id: 'a3', title: 'A3: Sum an array in assembly', lesson: 'sum', due: '2027-02-05', points: 10 },
  ];
  const S = {
    user: store.get('user', null), prefs: store.get('prefs', { theme: 'dark', contrast: false, calm: false, size: 'm', offline: false }),
    progress: store.get('progress', {}), mis: store.get('mis', []), assignments: store.get('assignments', null) || seedAssignments(),
    subs: store.get('subs', {}), kit: store.get('kit', null), assign: null,
  };
  const save = k => store.set(k, S[k]);
  const lessonById = id => C.lessons.find(l => l.id === id);
  const online = () => navigator.onLine !== false && !S.prefs.offline;
  const fmtDate = d => new Date(d + 'T12:00:00').toLocaleDateString('en-CA', { month: 'short', day: 'numeric', year: 'numeric' });
  const light = () => S.prefs.theme === 'light';

  const line = d => `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="${d}" fill="none" stroke="currentColor" stroke-width="1.6" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
  const solid = d => `<svg viewBox="0 0 16 16" aria-hidden="true"><path d="${d}" fill="currentColor"/></svg>`;
  const icon = (n) => ({
    back: line('M10 3 5 8l5 5'), step: line('m6 3 5 5-5 5'), line: line('m3 3 5 5-5 5M9 3l5 5-5 5'), go: line('M2.5 8h11M9 3.5 13.5 8 9 12.5'),
    reset: solid('M3 3h1.6v10H3zM13 3.2v9.6L6 8z'), play: solid('M4.5 2.8v10.4L13 8z'), pause: solid('M4 3h3v10H4zM9 3h3v10H9z'),
    ok: line('m3 8.5 3.2 3L13 4.5'), no: line('m4 4 8 8M12 4l-8 8'),
    sun: line('M8 5.2a2.8 2.8 0 1 0 0 5.6 2.8 2.8 0 0 0 0-5.6zM8 1.5v1.3M8 13.2v1.3M1.5 8h1.3M13.2 8h1.3M3.4 3.4l.9.9M11.7 11.7l.9.9M12.6 3.4l-.9.9M4.3 11.7l-.9.9'),
    moon: line('M13.2 9.6A5.6 5.6 0 0 1 6.4 2.8a5.6 5.6 0 1 0 6.8 6.8z'),
  }[n]);

  function toast(msg) {
    const t = $('#toast'); t.textContent = msg; t.classList.add('on');
    clearTimeout(toast.t); toast.t = setTimeout(() => t.classList.remove('on'), 4200);
  }
  function say(msg) { const l = $('#live'); l.textContent = ''; setTimeout(() => { l.textContent = msg; }, 30); }
  function dialog(title, body, actions = '<button class="btn primary" value="ok">Close</button>') {
    const d = $('#dlg');
    d.innerHTML = `<form method="dialog"><h2>${esc(title)}</h2><div class="dlg-body">${body}</div><div class="dlg-act">${actions}</div></form>`;
    if (d.open) d.close();
    d.showModal();
    return new Promise(res => d.addEventListener('close', () => res(d.returnValue), { once: true }));
  }

  // Draws each link as a board track with a via at both ends. The rise happens
  // just before the target, where the panes leave a gap, so it never crosses code.
  function trace(svg, links) {
    const box = svg.getBoundingClientRect();
    svg.innerHTML = links.map(([x1, y1, x2, y2]) => {
      x1 -= box.left; x2 -= box.left; y1 -= box.top; y2 -= box.top;
      const dir = y2 < y1 ? -1 : 1, k = Math.min(9, Math.abs(y2 - y1) / 2), cx = Math.max(x1 + k, x2 - 9 - k);
      return `<path d="M${x1},${y1}H${cx - k}L${cx},${y1 + dir * k}V${y2 - dir * k}L${cx + k},${y2}H${x2}"/><circle cx="${x1}" cy="${y1}" r="3.5"/><circle cx="${x2}" cy="${y2}" r="3.5"/>`;
    }).join('');
  }
  // Where the text inside el ends, so a track can leave from the end of a line of code.
  const textEnd = el => { const r = document.createRange(); r.selectNodeContents(el); return r.getBoundingClientRect(); };

  // ---- form validation shared by every form ----
  const rules = {
    name: v => (v.trim().length >= 2 ? '' : 'Enter your name, at least 2 characters.'),
    email: v => (/^[^\s@]+@[^\s@]+\.[^\s@]{2,}$/.test(v.trim()) ? '' : 'Enter an email address like name@school.ca.'),
    password: v => (v.length >= 8 ? '' : 'Use at least 8 characters.'),
    code: v => (!v.trim() ? '' : !/^[A-Za-z]{3}-\d{4}$/.test(v.trim()) ? 'Course codes look like ABC-1234.' : v.trim().toUpperCase() !== COURSE.code ? 'No course uses this code. Check with your instructor, or leave it blank.' : ''),
    codeReq: v => (v.trim() ? rules.code(v) : 'Enter the course code from your instructor.'),
    title: v => (v.trim().length >= 3 ? '' : 'Give the assignment a title of at least 3 characters.'),
    due: v => (!v ? 'Choose a due date.' : v <= new Date().toISOString().slice(0, 10) ? 'The due date must be in the future.' : ''),
    points: v => (/^\d+$/.test(v) && +v >= 1 && +v <= 100 ? '' : 'Points must be a whole number from 1 to 100.'),
  };
  function field(id, label, rule, attrs = '', hint = '') {
    return `<div class="field"><label for="${id}">${label}</label><input id="${id}" name="${id}" data-rule="${rule}" aria-describedby="${id}-m" ${attrs}>
      <p class="msg" id="${id}-m">${hint}</p></div>`;
  }
  function check(input) {
    const err = rules[input.dataset.rule](input.value), m = $('#' + input.id + '-m');
    input.setAttribute('aria-invalid', err ? 'true' : 'false');
    if (!m.dataset.hint) m.dataset.hint = m.textContent;
    m.textContent = err || m.dataset.hint; m.classList.toggle('err', !!err);
    return !err;
  }
  function validate(form) {
    const bad = $$('[data-rule]', form).filter(i => !check(i));
    if (bad.length) { bad[0].focus(); say(`${bad.length} field${bad.length > 1 ? 's need' : ' needs'} attention. ${$('#' + bad[0].id + '-m').textContent}`); }
    return !bad.length;
  }
  // Keyboard focus landing in the demo pauses it, so the control under the cursor is not redrawn.
  document.addEventListener('focusin', e => { if (demo.t && !demo.own && e.target.closest && e.target.closest('#demo')) { demo.touched = true; demoPlay(false); const b = $('[data-act="demo-play"]'); if (b) b.innerHTML = playLabel(); } });
  document.addEventListener('focusout', e => { if (e.target.matches && e.target.matches('[data-rule]') && e.target.value) check(e.target); });

  // ---- screens ----
  // The welcome page runs lesson 1.3 for real, so a visitor can step before signing up.
  const demo = {};
  function demoHtml() {
    const E = window.LSEngine, Wk = window.LSWork;
    if (!demo.m) { const L = lessonById('swap'), prog = E.assemble(window.LSCompile.compile(L.src, 'c').asm), res = E.run(prog); const at = n => res.steps.findIndex(x => prog.ins[x.i].loc === n); Object.assign(demo, { prog, res, lines: L.src.split('\n'), m: E.Machine(prog, res), from: at(8) }); demo.m.seek(at(3) + 2); }
    const { m, prog, res, lines } = demo, st = m.previous(), cur = m.current(), n = res.steps.length, ins = prog.ins;
    const x = st && ins[st.i], nx = cur && ins[cur.i], at = x || nx, F = Wk.frames(m.pos, prog, res);
    const show = v => (v >= E.RAM_BASE ? E.hex(v) : v > 0x7fffffff ? v - 0x100000000 : v);
    const reg = r => (r === 13 ? 'sp' : r === 14 ? 'lr' : r === 15 ? 'pc' : 'r' + r), w = st && st.mem[0], g = st && st.reg[0];
    const where = a => { const q = F.names.get(a & ~3); return q ? `${q.name} in ${q.fn}()` : E.hex(a); };
    demo.said = !st ? 'Nothing has run yet. Press Step.' : w ? `Line ${x.loc} wrote ${show(w[3])} to ${where(w[0])}.` : g ? `${reg(g[0])} now holds ${show(g[2])}.` : 'The program jumped to another instruction.';
    // The instructions that came from the same line of C as the one that just ran.
    let lo = at ? at.idx : 0, hi = lo;
    while (at && lo > 0 && ins[lo - 1].loc === at.loc) lo--;
    while (at && hi < ins.length - 1 && ins[hi + 1].loc === at.loc) hi++;
    const old = new Map((st ? st.mem : []).map(([a, , o]) => [a & ~3, o]));
    const moved = new Set((st ? st.reg : []).map(q => q[0])), shown = [0, 1, 2, 3, 7, 13];
    const cell = r => { const c = moved.has(r) ? ' class="chg"' : ''; return `<th scope="row"${c}>${reg(r)}</th><td${c}>${show(m.reg[r])}</td>`; };
    let rows = '';
    F.stack.forEach((f, i) => {
      const end = i + 1 < F.stack.length ? F.stack[i + 1].base : F.sp, named = [];
      for (let a = f.base - 4; a >= end; a -= 4) if (F.names.has(a)) named.push(a);
      if (!named.length) return;
      rows += `<tr class="fr"><th colspan="3" scope="colgroup">${esc(f.fn)}() <span class="tag ${i === F.stack.length - 1 ? 'good' : ''}">${i === F.stack.length - 1 ? 'running' : 'waiting'}</span></th></tr>`
        + named.map(a => `<tr class="${old.has(a) ? 'chg' : ''}"><td class="ad">${E.hex(a)}</td><th scope="row">${esc(F.names.get(a).name)}</th><td>${show(m.word(a))}${old.has(a) ? `<span class="was">was ${show(old.get(a))}</span>` : ''}</td></tr>`).join('');
    });
    return `<div class="bpane bsrc"><span class="cap file">main.c</span><ol>${lines.map((t, i) => `<li class="${x && x.loc === i + 1 ? 'ran' : nx && nx.loc === i + 1 ? 'next' : ''}"><span class="ln">${i + 1}</span><code class="l">${Wk.tint(t, 'c') || ' '}</code></li>`).join('')}</ol></div>
      <div class="bpane basm"><span class="cap">${at && at.loc ? `Line ${at.loc} compiles to` : 'Start-up code'}</span><ol>${at ? ins.slice(lo, hi + 1).map(q => `<li class="${x && q.idx === x.idx ? 'ran' : nx && q.idx === nx.idx ? 'next' : ''}"><span class="ad">${E.hex(q.addr).slice(-4)}</span><code class="l">${Wk.tint(q.text, 'asm')}</code></li>`).join('') : ''}</ol>
        <span class="cap">Registers</span><table class="state regs2"><tbody>${[0, 1, 2].map(i => `<tr>${cell(shown[i])}${cell(shown[i + 3])}</tr>`).join('')}</tbody></table></div>
      <div class="bpane bstk"><span class="cap">Stack</span>${rows ? `<table class="state mem"><colgroup><col class="c-ad"><col class="c-nm"><col></colgroup><tbody>${rows}</tbody></table>` : '<p class="fine">Nothing on the stack yet.</p>'}</div>
      <figcaption><button class="btn small" type="button" data-act="demo-back" ${m.pos ? '' : 'disabled'}>${icon('back')} Back</button><button class="btn small primary" type="button" data-act="demo-step" ${m.pos < n ? '' : 'disabled'}>Step ${icon('step')}</button><button class="btn small ghost" type="button" data-act="demo-play">${playLabel()}</button>
        <span class="said">${esc(demo.said)}</span><span class="count">${m.pos} / ${n}</span></figcaption><svg class="wire" aria-hidden="true"></svg>`;
  }
  const still = () => S.prefs.calm || (window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches);
  const playLabel = () => (demo.t ? `${icon('pause')} Pause` : `${icon('play')} Play`);
  function demoPaint() {
    const f = $('#demo'); if (!f) return;
    const held = f.contains(document.activeElement) && document.activeElement.dataset.act;
    f.innerHTML = demoHtml(); demoWire();
    if (held) { demo.own = true; ($(`[data-act="${held}"]:not(:disabled)`) || $('[data-act="demo-play"]')).focus(); demo.own = false; }
  }
  // The welcome demo steps through main() once by itself, until the visitor touches it.
  function demoPlay(on) {
    clearInterval(demo.t); demo.t = 0;
    if (on) demo.t = setInterval(() => { if (!$('#demo') || demo.m.pos >= demo.res.steps.length) demoPlay(false); else demo.m.forward(); demoPaint(); }, 1100);
  }
  function demoWire() {
    const fig = $('#demo'); if (!fig) return;
    const svg = $('.wire', fig), a = $('.bsrc li.ran .l', fig), b = $('.basm li.ran', fig), c = $('.bstk tr.chg', fig), links = [];
    // Tracks only make sense while the three panes sit side by side.
    if (a && b && b.getBoundingClientRect().left > a.getBoundingClientRect().left + 40) {
      const ar = textEnd(a), br = b.getBoundingClientRect(), bt = textEnd($('.l', b));
      links.push([ar.right + 10, ar.top + ar.height / 2, br.left + 2, br.top + br.height / 2]);
      if (c) { const cr = c.getBoundingClientRect(); links.push([bt.right + 10, bt.top + bt.height / 2, cr.left + 2, cr.top + cr.height / 2]); }
    }
    trace(svg, links);
  }
  function vWelcome() {
    const built = t => t.items.filter(i => i[2]).length;
    return `<section class="hero">
      <h1>See what your code does to the machine.</h1>
      <p class="lead">Lowstack runs your C, Rust and assembly on an emulated microcontroller, here in the browser. Step forward and backward and watch each line change registers, memory and pins.</p>
      <p class="row-act"><button class="btn primary big" type="button" data-act="try">Open lesson 1.3 ${icon('go')}</button><button class="btn big" type="button" data-act="to-signup">Create an account</button><span class="fine">Nothing to install. Programs run in this tab.</span></p>
      <figure class="bench" id="demo" aria-label="Lesson 1.3 running: the C source, the instructions one line became, and what they changed on the stack">${demoHtml()}</figure>
      <p class="fine bench-note">This is lesson 1.3, running on this page. swap() changes x and y, and a and b in main() stay as they were.</p>
    </section>
    <section class="below">
      <div class="about"><h2>How a lesson goes</h2>
        <p>You get a short program with something wrong in it. Before the line that matters runs, the lesson stops and asks what you expect to happen. Then you step through it, see what the machine did, and change the code until the checks on registers and memory pass.</p>
        <h2>What it covers</h2>
        <ul class="tracklist">${C.tracks.map(t => `<li><b>${t.name}</b><span>${t.blurb}</span><span class="st">${t.soon ? 'planned' : `${built(t)} of ${t.items.length} lessons built`}</span></li>`).join('')}</ul></div>
      <form class="panel signup" id="signup" novalidate><h2>Create your account</h2>
        ${field('name', 'Name', 'name', 'autocomplete="name" required')}
        ${field('email', 'Email', 'email', 'type="email" autocomplete="email" required')}
        ${field('password', 'Password', 'password', 'type="password" autocomplete="new-password" required', 'At least 8 characters.')}
        <fieldset class="field seg"><legend>I am a</legend>
          <label><input type="radio" name="role" value="student" checked><span>Student</span></label>
          <label><input type="radio" name="role" value="instructor"><span>Instructor</span></label></fieldset>
        ${field('code', 'Course code <span class="opt">optional</span>', 'code', 'autocapitalize="characters" placeholder="ABC-1234"', `Try ${COURSE.code} to join the demo course.`)}
        <button class="btn primary wide" type="submit">Create account</button>
        <button class="btn ghost wide" type="button" data-act="guest">Look around without an account</button>
        <p class="fine">This is a prototype. No account is created and nothing leaves this browser.</p>
      </form></section>`;
  }
  function vStart() {
    const o = [['swap', 'I know a little C', 'Start with why a function cannot change its caller’s variables.'], ['sum', 'I want to read and write assembly', 'Start with loading values from memory in a loop.'], ['blink', 'I want to make hardware do things', 'Start by turning on an LED from the registers that control the pins.'], ['borrow', 'I write Rust, or want to', 'Start with what a reference is once the program is running.']];
    return `<section class="narrow"><h1>Where do you want to start, ${esc(S.user.name.split(' ')[0])}?</h1>
      <p class="lead">Pick one. You can switch tracks at any time.</p>
      <ul class="choices">${o.map(([id, t, d]) => `<li><a class="choice" href="#lesson-${id}"><span class="num">${lessonById(id).num}</span><span class="ct"><b>${t}</b><span>${d}</span></span><span class="st">${lessonById(id).minutes} min</span>${icon('go')}</a></li>`).join('')}</ul>
      <p><a href="#home">Skip to the course map</a></p></section>`;
  }
  function vHome() {
    const done = id => S.progress[id] && S.progress[id].done;
    const next = C.lessons.find(l => !done(l.id)) || C.lessons[0];
    const nDone = C.lessons.filter(l => done(l.id)).length;
    const due = S.user.course ? S.assignments.filter(a => !S.subs[a.id]) : [];
    const mis = [...new Set(S.mis.map(m => m.code))];
    return `<section class="page"><header class="page-h"><h1>${nDone === C.lessons.length ? 'Every lesson in this prototype is complete' : nDone ? 'Pick up where you stopped' : 'Start your first lesson'}</h1>
      <p class="prog"><span class="pads" aria-hidden="true">${C.lessons.map(l => `<i class="${done(l.id) ? 'on' : ''}"></i>`).join('')}</span><span><b>${nDone}</b> of ${C.lessons.length} lessons done</span></p></header>
      <div class="home-grid"><a class="panel upnext" href="#lesson-${next.id}"><span class="cap">${done(next.id) ? 'Review' : 'Up next'}, ${next.minutes} min</span><h2><span class="num">${next.num}</span> ${esc(next.title)}</h2><p>${esc(next.goal)}</p><span class="btn primary">Open lesson ${icon('go')}</span></a>
      <div class="panel"><span class="cap">${S.user.course ? `${esc(COURSE.name)}, ${COURSE.term}` : 'Course'}</span>
        ${S.user.course ? (due.length ? `<h2>${due.length} assignment${due.length > 1 ? 's' : ''} to hand in</h2><ul class="rows">${due.slice(0, 3).map(a => `<li><a href="#work">${esc(a.title)}</a><span>due ${fmtDate(a.due)}</span></li>`).join('')}</ul>` : '<h2>Nothing due</h2><p>Every assignment is handed in.</p>')
        : '<h2>Not in a course</h2><p>If your instructor gave you a code, add it under Assignments.</p><a class="btn" href="#work">Add a course code</a>'}</div>
      <div class="panel"><span class="cap">To revisit</span>${mis.length ? `<h2>${mis.length} idea${mis.length > 1 ? 's' : ''} to check again</h2><ul class="rows">${mis.map(c => `<li><span>${esc(C.misconceptions[c])}</span><a href="#lesson-${S.mis.find(m => m.code === c).lesson}">Lesson ${lessonById(S.mis.find(m => m.code === c).lesson).num}</a></li>`).join('')}</ul>` : '<h2>Nothing yet</h2><p>When a prediction is wrong, the idea behind it is listed here with the lesson that covers it.</p>'}</div></div>
      <div class="tracks">${C.tracks.filter(t => !t.soon).map(t => `<section class="track"><header><h2>${t.name}</h2><p>${t.blurb}</p></header><ol>${t.items.map(([num, title, id]) => {
        const l = id && lessonById(id);
        return l ? `<li><a href="#lesson-${id}" class="${done(id) ? 'done' : ''}"><span class="num">${num}</span><span>${esc(l.title)}</span><span class="st">${done(id) ? icon('ok') + '<span class="sr">Done</span>' : l.minutes + ' min'}</span></a></li>`
          : `<li class="planned"><span class="num">${num}</span><span>${title}</span><span class="sr">Planned</span></li>`;
      }).join('')}</ol></section>`).join('')}</div>
      ${C.tracks.filter(t => t.soon).map(t => `<p class="planned-track"><span class="cap">Planned after these</span><b>${t.name}</b><span>${t.items.map(i => i[1]).join(', ')}</span></p>`).join('')}
      <p class="fine key"><i></i> built <i class="off"></i> planned, not built yet</p></section>`;
  }
  function vWork() {
    if (!S.user.course) return `<section class="narrow"><h1>You are not in a course yet</h1>
      <p class="lead">Assignments come from an instructor. Enter the course code they gave you.</p>
      <form class="panel" id="join" novalidate>${field('jcode', 'Course code', 'codeReq', 'placeholder="ABC-1234"', `Try ${COURSE.code} to join the demo course.`)}<button class="btn primary" type="submit">Join course</button></form></section>`;
    return `<section class="page"><header class="page-h"><div><h1>Assignments</h1><p class="sub">${esc(COURSE.name)}, ${COURSE.term}, ${COURSE.school}</p></div></header>
      ${S.assignments.length ? `<div class="panel flush table-wrap"><table><caption class="sr">Assignments with due dates and status</caption><thead><tr><th>Assignment</th><th>Due</th><th>Points</th><th>Status</th><th><span class="sr">Open</span></th></tr></thead><tbody>
      ${S.assignments.map(a => { const s = S.subs[a.id]; return `<tr><td>${esc(a.title)}<span class="sub">Lesson ${lessonById(a.lesson).num}</span></td><td>${fmtDate(a.due)}</td><td>${a.points}</td>
        <td>${s ? `<span class="tag ${s.queued ? 'warn' : 'good'}">${s.queued ? 'Queued, offline' : `Graded ${s.score}/${a.points}`}</span>` : '<span class="tag">Not handed in</span>'}</td>
        <td class="end"><a class="btn small" href="#lesson-${a.lesson}" data-assign="${a.id}">${s ? 'Reopen' : 'Start'}</a></td></tr>`; }).join('')}</tbody></table></div>`
      : '<div class="empty"><h2>No assignments yet</h2><p>Your instructor has not posted any.</p></div>'}
      <p class="fine">Grades come from the machine’s final state. Sending them to a school gradebook needs a server, which this prototype does not have.</p></section>`;
  }

  // Sample class for the instructor screen. Names are invented.
  const roster = ['Amira Haddad', 'Ben Okafor', 'Chloe Tremblay', 'Daniyal Raza', 'Emma Lindqvist', 'Felipe Castro', 'Grace Nakamura', 'Hamza Yusuf', 'Isla MacLeod', 'Jun Park', 'Kavya Iyer', 'Liam O’Brien']
    .map((n, i) => ({ name: n, done: [8, 6, 8, 4, 7, 2, 5, 8, 0, 6, 8, 3][i], last: [1, 1, 2, 5, 1, 9, 2, 1, 14, 3, 1, 6][i], grade: [96, 84, 100, 61, 92, 40, 80, 100, null, 76, 88, 58][i] }));
  const heat = [['1.3', 'swap', [['M1', 58], ['M2', 9], ['M3', 12]]], ['1.4', 'bounds', [['M12', 44], ['M8', 19]]], ['1.6', 'ret', [['M12', 27], ['M13', 21], ['M8', 15]]], ['2.2', 'sum', [['M6', 64], ['M7', 6]]], ['3.1', 'blink', [['M9', 71], ['M10', 8]]], ['4.2', 'check', [['M14', 38], ['M15', 24]]]];
  function vTeach() {
    const f = (vTeach.q || '').toLowerCase(), rows = roster.filter(r => r.name.toLowerCase().includes(f));
    return `<section class="page"><header class="page-h"><div><h1>What the class is getting wrong</h1><p class="sub">Instructor view for ${esc(COURSE.name)}, ${COURSE.term}</p></div>
      <p class="tag warn">Sample data</p></header>
      <div class="stats"><div><b>42</b><span>students enrolled</span></div><div><b>37</b><span>active in the last 7 days</span></div><div><b>11 min</b><span>median time on lesson 1.3</span></div><div><b>3</b><span>assignments posted</span></div></div>
      <section class="panel"><header class="panel-h"><h2>Wrong first predictions, by idea</h2><p>Share of the class that chose each wrong answer before stepping. Teach the longest bars first.</p></header>
        <div class="table-wrap"><table class="heat"><thead><tr><th>Lesson</th><th>Mistaken idea</th><th>Class share</th></tr></thead><tbody>
        ${heat.map(([num, id, ms]) => ms.map(([m, p], k) => `<tr class="${k ? '' : 'grp'}">${k ? '' : `<th rowspan="${ms.length}" scope="rowgroup"><a href="#lesson-${id}"><span class="num">${num}</span> ${esc(lessonById(id).title)}</a></th>`}<td>${esc(C.misconceptions[m])}</td><td><span class="bar" style="--p:${p}"><i></i><b>${p}%</b></span></td></tr>`).join('')).join('')}</tbody></table></div></section>
      <div class="two"><section class="panel"><header class="panel-h"><h2>Students</h2>
        <label class="inline" for="rq">Filter by name <input id="rq" type="search" value="${esc(vTeach.q || '')}"></label></header>
        ${rows.length ? `<div class="table-wrap"><table><thead><tr><th>Name</th><th>Lessons done</th><th>Last active</th><th>Grade</th></tr></thead><tbody>${rows.map(r => `<tr><td>${esc(r.name)}</td><td>${r.done} of ${C.lessons.length}</td><td>${r.last === 1 ? 'today' : r.last + ' days ago'}${r.last > 7 ? ' <span class="tag warn">inactive</span>' : ''}</td><td>${r.grade === null ? '<span class="sub">no work yet</span>' : r.grade + '%'}</td></tr>`).join('')}</tbody></table></div>`
        : `<div class="empty"><p>No student matches “${esc(vTeach.q)}”.</p></div>`}
        <p class="row-act"><button class="btn" data-act="csv">Export grades</button><span class="fine">Showing ${rows.length} of 12 sample students.</span></p></section>
      <div><section class="panel"><header class="panel-h"><h2>Post an assignment</h2></header>
        <form id="newassign" novalidate>${field('title', 'Title', 'title', 'required')}
          <div class="field"><label for="alesson">Lesson</label><select id="alesson">${C.lessons.map(l => `<option value="${l.id}">${l.num} ${esc(l.title)}</option>`).join('')}</select></div>
          <div class="pair">${field('due', 'Due date', 'due', 'type="date" required')}${field('points', 'Points', 'points', 'inputmode="numeric" value="10" required')}</div>
          <button class="btn primary" type="submit">Post assignment</button></form>
        <ul class="rows">${S.assignments.map(a => `<li><span>${esc(a.title)}</span><span>due ${fmtDate(a.due)}, ${a.points} pts</span></li>`).join('')}</ul></section>
      <section class="panel"><header class="panel-h"><h2>Gradebook sync</h2></header>
        <p><span class="tag">Not connected</span> Lowstack will pass grades to Brightspace, Canvas and Moodle through LTI 1.3, the standard those systems use for outside tools.</p>
        <button class="btn" data-act="lti">Connect a gradebook</button></section></div></div></section>`;
  }
  function vPricing() {
    const p = [['Free', '$0', '', 'For trying it and for self-study.', ['First three lessons of every track', 'Step forward and backward', 'Virtual Pico board'], ''],
      ['Course access', '$39', 'per student, per course, per term', 'Bought by the student when an instructor adopts Lowstack.', ['Every lesson the instructor assigns', 'Graded assignments with reasons', 'Free for instructors and TAs'], 'main'],
      ['Individual', '$9', 'a month, or $72 a year', 'For learners outside a course.', ['All tracks and projects', 'Progress and a list of ideas to revisit', 'Cancel at any time'], '']];
    return `<section class="page"><header class="page-h"><div><h1>Pilot pricing</h1><p class="sub">In Canadian dollars</p></div><p class="tag warn">Nothing is charged in this prototype</p></header>
      <div class="plans">${p.map(([n, pr, per, d, f, c]) => `<section class="panel plan ${c}"><h2>${n}</h2><p class="price"><b>${pr}</b> <span>${per}</span></p><p>${d}</p><ul class="plain">${f.map(x => `<li>${x}</li>`).join('')}</ul></section>`).join('')}</div>
      <section class="panel kit"><div><span class="cap">Hardware kit, waitlist</span><h2>Run the same lessons on a real Pico</h2>
        <p>A Raspberry Pi Pico, breadboard, LEDs, resistors and buttons, matched to track 3. We have not set a price. Join the list and tell us what you would pay. That decides whether we build it.</p></div>
        ${S.kit ? `<p class="tag good">You are on the list as ${esc(S.kit.email)}</p>` : `<form id="kit" novalidate>${field('kemail', 'Email', 'email', 'type="email" autocomplete="email"')}
          <div class="field"><label for="kpay">What would you pay for the kit?</label><select id="kpay"><option>Under $30</option><option>$30 to $49</option><option>$50 to $79</option><option>$80 or more</option><option>I would not buy a kit</option></select></div>
          <button class="btn primary" type="submit">Join the waitlist</button></form>`}</section></section>`;
  }
  function vPrefs() {
    const sw = (k, label, hint) => `<label class="switch"><input type="checkbox" data-pref="${k}" ${S.prefs[k] ? 'checked' : ''}><span><b>${label}</b><small>${hint}</small></span></label>`;
    const seg = (name, cur, o) => `<fieldset class="field seg"><legend>${name === 'theme' ? 'Theme' : 'Text size'}</legend>${o.map(([v, t]) => `<label><input type="radio" name="${name}" value="${v}" ${cur === v ? 'checked' : ''}><span>${t}</span></label>`).join('')}</fieldset>`;
    return `<section class="narrow"><h1>Display and access</h1>
      <div class="panel">${seg('theme', light() ? 'light' : 'dark', [['dark', 'Dark'], ['light', 'Light']])}${seg('size', S.prefs.size, [['s', 'Small'], ['m', 'Medium'], ['l', 'Large']])}
        ${sw('contrast', 'High contrast', 'Black on white, heavier borders, and no meaning carried by colour alone.')}
        ${sw('calm', 'Reduce motion', 'Run jumps to the end and panels stop animating. Your system setting is also respected.')}</div>
      <div class="panel"><h2>Keyboard</h2><table class="keys"><tbody>${[['.', 'Step one instruction'], [',', 'Step back one instruction'], ['L', 'Step one line of C or Rust'], ['R', 'Run or pause'], ['0', 'Back to the start'], ['?', 'Show this list']].map(([k, d]) => `<tr><td><kbd>${k}</kbd></td><td>${d}</td></tr>`).join('')}</tbody></table>
        <p class="fine">Shortcuts are off while you type in an editor or a form. Tab always moves to the next control, including inside editors.</p></div>
      <div class="panel"><h2>Prototype controls</h2>${sw('offline', 'Simulate being offline', 'Shows what a student sees when the connection drops.')}
        <button class="btn" data-act="wipe">Clear saved progress and sign out</button></div></section>`;
  }
  const vMissing = () => '<section class="narrow"><h1>That page does not exist</h1><p class="lead">The link may be old.</p><a class="btn primary" href="#home">Go to the course map</a></section>';

  // ---- routing and shell ----
  const nav = [['home', 'Learn'], ['work', 'Assignments'], ['teach', 'Teach'], ['pricing', 'Plans']];
  function applyPrefs() {
    const h = document.documentElement;
    h.dataset.theme = S.prefs.contrast ? 'hc' : light() ? 'light' : ''; h.dataset.calm = S.prefs.calm ? '1' : ''; h.dataset.size = S.prefs.size;
    $('#offline').hidden = online(); document.body.dataset.off = online() ? '' : '1';
  }
  function who(r) {
    const flip = S.prefs.contrast ? '' : `<button class="btn icon ghost" type="button" data-act="theme" title="Switch to the ${light() ? 'dark' : 'light'} theme">${icon(light() ? 'moon' : 'sun')}<span class="sr">Switch to the ${light() ? 'dark' : 'light'} theme</span></button>`;
    $('#who').innerHTML = flip + (S.user ? `<a href="#prefs" class="btn small ghost" ${r === 'prefs' ? 'aria-current="page"' : ''}>Preferences</a><span class="chip" title="${esc(S.user.name)}">${esc(S.user.name.trim()[0].toUpperCase())}</span>` : '');
  }
  // The route is kept here, not only in the URL: in an embedded preview a
  // #link can point at the host page and the hash may not be writable.
  let cur = location.hash.slice(1);
  function route() {
    let r = cur; const dl = $('#dlg'); if (dl.open) dl.close();
    if (!S.user && r !== 'welcome') { r = 'welcome'; }
    if (S.user && (!r || r === 'welcome')) r = 'home';
    window.LSWork && window.LSWork.leave(); $('#toast').classList.remove('on'); demoPlay(false);
    const main = $('#main'), lesson = r.startsWith('lesson-') && lessonById(r.slice(7));
    document.body.dataset.view = lesson ? 'lesson' : r;
    $('#topnav').innerHTML = S.user ? nav.map(([id, t]) => `<a href="#${id}" ${r === id || (id === 'home' && lesson) ? 'aria-current="page"' : ''}>${t}</a>`).join('') : '';
    who(r);
    if (lesson) window.LSWork.open(lesson, main);
    else main.innerHTML = ({ welcome: vWelcome, start: vStart, home: vHome, work: vWork, teach: vTeach, pricing: vPricing, prefs: vPrefs }[r] || vMissing)();
    if (r === 'welcome' && !demo.touched && !still()) { demo.m.seek(demo.from); demoPlay(true); demoPaint(); }
    else if (r === 'welcome') requestAnimationFrame(demoWire);
    document.title = (lesson ? lesson.title : (nav.find(n => n[0] === r) || [0, r === 'prefs' ? 'Preferences' : 'Welcome'])[1]) + ' · Lowstack';
    if (route.ready) { main.focus({ preventScroll: true }); window.scrollTo(0, 0); }
    route.ready = true;
  }
  const go = h => { cur = h; try { if (location.hash !== '#' + h) history.pushState(null, '', '#' + h); } catch (e) { /* URL stays as it is */ } route(); };
  const fromUrl = () => { const h = location.hash.slice(1); if (h !== cur) { cur = h; route(); } };
  const guest = () => { S.user = { name: 'Guest', role: 'student', course: false, guest: true }; save('user'); };

  document.addEventListener('submit', e => {
    const f = e.target; if (f.method === 'dialog') return; // dialog forms close themselves
    e.preventDefault();
    if (!f.id || !validate(f)) return;
    if (f.id === 'signup') {
      S.user = { name: $('#name').value.trim(), role: f.role.value, course: !!$('#code').value.trim() }; save('user');
      go(S.user.role === 'instructor' ? 'teach' : 'start');
      toast(S.user.course ? `Account ready. You joined ${COURSE.name}.` : 'Account ready.');
    } else if (f.id === 'join') { S.user.course = true; save('user'); route(); toast(`You joined ${COURSE.name}.`); }
    else if (f.id === 'newassign') {
      S.assignments.push({ id: 'a' + Date.now(), title: $('#title').value.trim(), lesson: $('#alesson').value, due: $('#due').value, points: +$('#points').value }); save('assignments');
      route(); toast('Assignment posted to the class.');
    } else if (f.id === 'kit') { S.kit = { email: $('#kemail').value.trim(), pay: $('#kpay').value }; save('kit'); route(); toast('You are on the kit waitlist.'); }
  });
  document.addEventListener('click', e => {
    const a = e.target.closest('[data-assign]'); if (a) S.assign = a.dataset.assign;
    // After the line above: opening a lesson reads S.assign.
    const ln = e.target.closest('a[href^="#"]');
    if (ln && !e.ctrlKey && !e.metaKey && !e.shiftKey && e.button === 0) { e.preventDefault(); const h = ln.getAttribute('href').slice(1); if (h === 'main') $('#main').focus(); else go(h); }
    const b = e.target.closest('[data-act]'); if (!b) return;
    const act = b.dataset.act;
    if (act.startsWith('demo-')) {
      const playing = demo.t; demo.touched = true; demoPlay(false);
      if (act === 'demo-play' && !playing) { if (demo.m.pos >= demo.res.steps.length) demo.m.seek(demo.from); demoPlay(true); }
      else if (act !== 'demo-play') demo.m[act === 'demo-step' ? 'forward' : 'back']();
      demoPaint(); demo.own = true; ($(`[data-act="${act}"]:not(:disabled)`) || $('#demo button:not(:disabled)')).focus(); demo.own = false; if (act !== 'demo-play') say(demo.said);
    }
    if (act === 'try') { guest(); go('lesson-swap'); }
    if (act === 'guest') { guest(); go('start'); }
    if (act === 'to-signup') { $('#signup').scrollIntoView({ behavior: S.prefs.calm ? 'auto' : 'smooth', block: 'center' }); $('#name').focus({ preventScroll: true }); }
    if (act === 'theme') { S.prefs.theme = light() ? 'dark' : 'light'; save('prefs'); applyPrefs(); who(document.body.dataset.view); $('[data-act="theme"]').focus(); say(`${light() ? 'Light' : 'Dark'} theme.`); }
    if (act === 'wipe') { store.clear(); try { location.hash = ''; } catch (e) { /* reload is enough */ } location.reload(); }
    if (act === 'lti') dialog('Gradebook sync is not built yet', '<p>This prototype runs entirely in the browser. Passing grades to a school system needs a server that holds the LTI 1.3 keys for each school, and that server does not exist yet.</p><p>Until then, use Export grades and upload the file to your gradebook.</p>');
    if (act === 'csv') {
      const csv = 'name,lessons_done,grade_percent\n' + roster.map(r => `"${r.name}",${r.done},${r.grade === null ? '' : r.grade}`).join('\n');
      dialog('Export grades', `<p>Comma-separated values, one row per student. This is sample data.</p><textarea class="csv" readonly rows="8" aria-label="Grades as CSV">${esc(csv)}</textarea><p id="csv-m" class="fine" role="status"></p>`,
        `<button class="btn" type="button" id="csv-copy">Copy</button>${window.self === window.top ? `<a class="btn" download="lowstack-grades.csv" href="data:text/csv;charset=utf-8,${encodeURIComponent(csv)}">Download file</a>` : ''}<button class="btn primary" value="ok">Close</button>`);
      $('#csv-copy').onclick = () => { (navigator.clipboard ? navigator.clipboard.writeText(csv) : Promise.reject()).then(() => { $('#csv-m').textContent = 'Copied.'; }, () => { $('.csv').select(); $('#csv-m').textContent = 'Press Ctrl+C or Cmd+C to copy the selected text.'; }); };
    }
  });
  document.addEventListener('change', e => {
    const t = e.target;
    if (t.dataset.pref) { S.prefs[t.dataset.pref] = t.checked; save('prefs'); applyPrefs(); who('prefs'); say(`${t.closest('label').querySelector('b').textContent} ${t.checked ? 'on' : 'off'}.`); }
    if ((t.name === 'size' || t.name === 'theme') && t.closest('.panel') && !t.closest('#signup')) { S.prefs[t.name] = t.value; save('prefs'); applyPrefs(); who('prefs'); }
  });
  document.addEventListener('input', e => { if (e.target.id === 'rq') { vTeach.q = e.target.value; const p = e.target.selectionStart; route.ready = false; route(); const n = $('#rq'); n.focus(); n.setSelectionRange(p, p); } });
  document.addEventListener('keydown', e => {
    if (e.key === '?' && !e.target.closest('input,textarea,select')) dialog('Keyboard shortcuts', '<table class="keys"><tbody><tr><td><kbd>.</kbd></td><td>Step one instruction</td></tr><tr><td><kbd>,</kbd></td><td>Step back one instruction</td></tr><tr><td><kbd>L</kbd></td><td>Step one line of C or Rust</td></tr><tr><td><kbd>R</kbd></td><td>Run or pause</td></tr><tr><td><kbd>0</kbd></td><td>Back to the start</td></tr></tbody></table>');
  });
  window.addEventListener('hashchange', fromUrl); window.addEventListener('popstate', fromUrl);
  window.addEventListener('online', applyPrefs); window.addEventListener('offline', applyPrefs);
  window.addEventListener('resize', () => requestAnimationFrame(demoWire));

  window.LS = { S, C, $, $$, esc, save, icon, toast, say, dialog, online, lessonById, fmtDate, go, COURSE, trace, textEnd };
  window.addEventListener('DOMContentLoaded', () => { applyPrefs(); route(); });
})();

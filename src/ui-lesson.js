// The lesson workspace: editor, compiled listing, machine state, transport,
// prediction gate, hints, state-based checks and assignment hand-in.
(function () {
  const E = window.LSEngine, K = window.LSCompile, { S, C, $, $$, esc, save, icon, toast, say, dialog, online, fmtDate, COURSE, trace, textEnd } = window.LS;
  const hex = E.hex, inRam = v => v >= E.RAM_BASE && v < E.STACK_TOP;
  const regName = r => (r === 13 ? 'sp' : r === 14 ? 'lr' : r === 15 ? 'pc' : 'r' + r);
  const signed = v => (v > 0x7fffffff ? v - 0x100000000 : v);
  const BR = ['b', 'beq', 'bne', 'blt', 'bge', 'bgt', 'ble', 'bcs', 'bcc'];
  let W = null;

  const hi = L => L.kind !== 'asm'; // a compiled language, with a listing and a stack view
  const LANG = { c: 'C', rust: 'Rust', asm: 'assembly' };
  const startSrc = L => L.src;
  const fixSrc = L => (typeof L.fix === 'function' ? L.fix(L.src) : L.fix);
  const norm = s => s.replace(/(\/\/|@).*$/gm, '').replace(/\s+/g, '');
  const atStart = () => norm(W.src) === norm(startSrc(W.lesson));
  const calm = () => S.prefs.calm || (window.matchMedia && matchMedia('(prefers-reduced-motion: reduce)').matches);

  function open(lesson, main) {
    const p = S.progress[lesson.id] || {};
    W = { lesson, src: p.src || startSrc(lesson), predicted: p.predicted || null, hints: 0, tab: 'code', timer: null, resistor: '330', dirty: false,
      assign: S.assign ? S.assignments.find(a => a.id === S.assign && a.lesson === lesson.id) : null };
    S.assign = null;
    const c = hi(lesson), file = { c: 'main.c', rust: 'main.rs', asm: 'main.s' }[lesson.kind];
    main.innerHTML = `<div class="work" data-tab="code" data-kind="${lesson.kind}">
      <header class="work-h"><a class="crumb" href="#home">${icon('back')} Course map</a><h1><span class="num">${lesson.num}</span> ${esc(lesson.title)}</h1>
        ${W.assign ? `<p class="tag warn">${esc(W.assign.title)} · due ${fmtDate(W.assign.due)} · ${W.assign.points} points</p>` : ''}
        <div class="tabs" role="tablist" aria-label="Workspace panels">${[['lesson', 'Lesson'], ['code', 'Code'], ['mach', 'Machine']].map(([k, t]) => `<button role="tab" data-tab="${k}" aria-selected="${k === 'code'}" aria-controls="p-${k}">${t}</button>`).join('')}</div></header>
      <section class="col lesson-col scroll" id="p-lesson" aria-label="Lesson"><p class="goal">${esc(lesson.goal)}</p>${lesson.intro.map(t => `<p>${esc(t)}</p>`).join('')}
        <div id="predict"></div><div class="card"><span class="cap">Your task</span><p>${esc(lesson.task)}</p><div id="hints"></div></div><div id="tests"></div></section>
      <section class="col code-col" id="p-code" aria-label="Code">
        <div class="pane"><header class="pane-h"><span class="cap file">${file}</span><span class="grow"></span>${c ? '<button class="btn small ghost" data-w="notes">What’s supported</button>' : ''}<button class="btn small ghost" data-w="resetcode">Reset code</button></header>
          <div class="code scroll" id="ed"><div class="gutter" aria-hidden="true"></div><div class="code-body"><div class="band next"></div><div class="band ran"></div><pre class="ink" aria-hidden="true"></pre><textarea spellcheck="false" autocomplete="off" autocapitalize="off" wrap="off" aria-label="${LANG[lesson.kind]} source code" aria-describedby="errs"></textarea></div></div></div>
        ${c ? '<div class="pane"><header class="pane-h"><span class="cap">Compiled assembly</span></header><ol class="asm scroll" id="asm" aria-label="Instructions"></ol></div>' : ''}
        ${lesson.cNote ? `<div class="pane note"><header class="pane-h"><span class="cap">The same thing in C</span></header><pre>${esc(lesson.cNote)}</pre></div>` : ''}
        <div id="errs" role="alert"></div><p class="narr" id="narr" aria-hidden="true"></p></section>
      <section class="col mach-col scroll" id="p-mach" aria-label="Machine state"></section>
      <footer class="transport" role="group" aria-label="Execution controls">
        <button class="btn icon" data-w="reset" title="Back to the start (0)">${icon('reset')}<span class="sr">Back to the start</span></button>
        <button class="btn icon" data-w="back" title="Step back (,)">${icon('back')}<span class="sr">Step back one instruction</span></button>
        <button class="btn icon" data-w="step" title="Step (.)">${icon('step')}<span class="sr">Step one instruction</span></button>
        ${c ? `<button class="btn" data-w="line" title="Step one line of ${LANG[lesson.kind]} (L)">${icon('line')} Line</button>` : ''}
        <button class="btn" data-w="run" title="Run or pause (R)"><span id="runic">${icon('play')}</span> <span id="runtx">Run</span></button>
        <div class="scrub"><input type="range" id="scrub" min="0" max="0" value="0" aria-label="Position in the run"><div class="ticks" aria-hidden="true"></div></div>
        <output id="count" for="scrub">0 / 0</output>
        <button class="btn primary" data-w="check">Run and check</button>
        ${W.assign ? '<button class="btn" data-w="submit">Hand in</button>' : ''}
      </footer><svg class="wire" aria-hidden="true"></svg></div>`;
    $('#ed textarea').value = W.src;
    build();
  }
  function leave() { if (W) { stop(); clearTimeout(W.deb); W = null; } }

  // ---- build ----
  function build() {
    stop();
    const L = W.lesson; let asm = W.src; W.errors = []; W.m = W.result = W.tests = null; W.dirty = false;
    if (hi(L)) { const r = K.compile(W.src, L.kind); W.errors = r.errors; asm = r.asm; }
    if (!W.errors.length) { W.prog = E.assemble(asm); W.errors = W.prog.errors; }
    if (!W.errors.length) {
      W.result = E.run(W.prog); W.m = E.Machine(W.prog, W.result);
      const st = W.result.steps, ins = W.prog.ins, p = L.predict;
      W.gate = !p || !atStart() ? -1 : p.beforeStep != null ? Math.min(p.beforeStep, st.length) : st.findIndex((s, k) => ins[s.i].loc === p.beforeLine && (!k || ins[st[k - 1].i].loc !== p.beforeLine));
      W.low = st.reduce((lo, s) => s.mem.reduce((l, w) => Math.min(l, w[0]), lo), E.STACK_TOP);
      W.labelAt = {}; Object.entries(W.prog.labels).forEach(([k, v]) => { W.labelAt[v] = k; });
    }
    paint();
    return !W.errors.length;
  }
  const gated = () => W.gate >= 0 && !W.predicted;

  // Replays the run up to pos to rebuild the call stack, name stack slots, and list every store with the slot it hit.
  function frames(pos, prog = W.prog, result = W.result) {
    const st = result.steps, ins = prog.ins, stack = [{ fn: '_start', base: E.STACK_TOP, r7: null }], labels = new Map(), mem = new Map(), writes = [], vars = {};
    let sp = E.STACK_TOP, r7 = 0, callerWrites = 0;
    const slots = f => (f.r7 === null ? [] : prog.vars.filter(v => v.fn === f.fn).map(v => [f.r7 + v.off, v.name]));
    const nameOf = a => { for (let i = stack.length - 1; i > 0; i--) { const hit = slots(stack[i]).find(([b]) => b === a); if (hit) return hit[1]; } return labels.get(a) || ''; };
    for (let k = 0; k < pos; k++) {
      const s = st[k], x = ins[s.i], top = stack[stack.length - 1];
      if (x.op === 'push') { const rs = x.args[0].replace(/[{}\s]/g, '').split(',').map(r => E.REG[r]).sort((a, b) => a - b); s.mem.forEach(([a], j) => labels.set(a, rs[j] === 14 ? 'return address' : 'saved ' + regName(rs[j]))); }
      else s.mem.forEach(([a, , , n]) => { if (stack.length > 1 && a >= top.base && a >= E.RAM_BASE + 0x800) callerWrites++; writes.push({ k, loc: x.loc, addr: a, value: signed(n), fn: top.fn, name: nameOf(a), indexed: !/\[r7\b/.test(x.text) }); });
      s.mem.forEach(([a, , , n]) => mem.set(a, n));
      if (x.op === 'bl') stack.push({ fn: x.args[0], base: sp, r7: null });
      s.reg.forEach(([r, o, n]) => { if (r === 13) { if (x.op === 'pop') for (let a = o; a < n; a += 4) labels.delete(a); sp = n; } if (r === 7) r7 = n; });
      if (((x.op === 'pop' && /pc/.test(x.args[0])) || x.op === 'bx') && stack.length > 1) { const f = stack.pop(); vars[f.fn] = Object.fromEntries(slots(f).map(([a, n]) => [n, signed(mem.get(a) || 0)])); }
      if (/^add r7, sp/.test(x.text)) stack[stack.length - 1].r7 = r7;
    }
    const names = new Map();
    stack.forEach(f => slots(f).forEach(([a, name]) => names.set(a, { name, fn: f.fn })));
    return { stack, labels, names, sp, callerWrites, writes, vars };
  }
  const describe = (v, F, ptr = true) => { const n = ptr && inRam(v) && F.names.get(v); return n ? `${hex(v)} <span class="ptr">points to ${n.name}</span>` : inRam(v) || v > 0xffff ? hex(v) : String(signed(v)); };

  // ---- painting ----
  const WORDS = { c: 'int|void|unsigned|const|return|if|else|while|for|break|continue', rust: 'fn|let|mut|return|if|else|while|loop|for|in|break|continue|i32|u32|usize' };
  function tint(src, kind) {
    const re = kind !== 'asm' ? new RegExp(`(\\/\\/.*$)|\\b(${WORDS[kind]})\\b|(\\b0x[0-9a-fA-F]+\\b|\\b\\d+\\b)`, 'gm')
      : /((?:@|\/\/).*$)|(^\s*[A-Za-z_]\w*:|\.[a-z]+\b)|(#?-?\b0x[0-9a-fA-F]+\b|#-?\d+\b|=\w+|\b\d+\b)|\b(r\d{1,2}|sp|lr|pc)\b/gm;
    let out = '', last = 0, m;
    while ((m = re.exec(src))) { out += esc(src.slice(last, m.index)) + `<span class="${m[1] ? 'cm' : m[2] ? 'kw' : m[3] ? 'nu' : 'rg'}">${esc(m[0])}</span>`; last = re.lastIndex; }
    return out + esc(src.slice(last));
  }
  function srcLine(step) { if (!step) return -1; const x = W.prog.ins[step.i]; return hi(W.lesson) ? x.loc - 1 : x.line; }
  function paintEditor() {
    const ed = $('#ed'), bad = new Set(W.errors.filter(e => e.line != null).map(e => e.line));
    $('.gutter', ed).innerHTML = W.src.split('\n').map((_, i) => `<span class="${bad.has(i) ? 'bad' : ''}" data-line="${i}" title="Run to line ${i + 1}">${i + 1}</span>`).join('');
    $('.ink', ed).innerHTML = W.src.split('\n').map(l => `<span class="l">${tint(l, W.lesson.kind)}</span>`).join('\n') + '\n';
    const live = W.m && !W.dirty, set = (sel, n) => { const b = $(sel, ed); b.classList.toggle('on', n >= 0); b.style.setProperty('--l', n); };
    set('.band.next', live ? srcLine(W.m.current()) : -1); set('.band.ran', live ? srcLine(W.m.previous()) : -1);
  }
  function paintAsm() {
    const ol = $('#asm'); if (!ol) return;
    if (!W.m) { ol.innerHTML = ''; return; }
    const cur = W.m.current(), prev = W.m.previous(), curLoc = cur ? W.prog.ins[cur.i].loc : -1; let lastLoc = -1;
    ol.innerHTML = W.prog.ins.map(x => {
      const first = x.loc !== lastLoc; lastLoc = x.loc;
      const cls = [cur && cur.i === x.idx ? 'next' : '', prev && prev.i === x.idx ? 'ran' : '', x.loc === curLoc ? 'same' : ''].join(' ');
      return `${W.labelAt[x.addr] ? `<li class="lbl">${esc(W.labelAt[x.addr])}:</li>` : ''}<li class="${cls}"><span class="ln">${first && x.loc ? 'line ' + x.loc : ''}</span><span class="ad">${hex(x.addr).slice(-4)}</span><code>${tint(x.text, 'asm')}</code></li>`;
    }).join('');
    const n = $('li.next', ol) || $('li.ran', ol);
    // Scroll the list itself, never the page, so the current instruction stays in view at every width.
    if (n) { const t = n.getBoundingClientRect().top - ol.getBoundingClientRect().top + ol.scrollTop, pad = 40; if (t < ol.scrollTop + pad) ol.scrollTop = t - pad; else if (t + n.offsetHeight > ol.scrollTop + ol.clientHeight - pad) ol.scrollTop = t + n.offsetHeight - ol.clientHeight + pad; }
  }
  function paintMachine() {
    const box = $('#p-mach');
    if (!W.m) { box.innerHTML = '<div class="empty"><h2>No machine yet</h2><p>Fix the problem shown under the editor and the registers and memory appear here.</p></div>'; return; }
    const m = W.m, prev = W.dirty ? null : m.previous(), F = frames(m.pos), L = W.lesson;
    const regChg = new Map((prev ? prev.reg : []).map(([r, o]) => [r, o])); if (prev && prev.pc) regChg.set(15, prev.pc[0]);
    const memChg = new Map(); (prev ? prev.mem : []).forEach(([a, size, o]) => memChg.set(a & ~3, o));
    const regs = hi(L) ? [0, 1, 2, 3, 7, 13, 14, 15] : L.board ? [0, 1, 15] : [0, 1, 2, 3, 15];
    let h = `<section class="panel"><header class="panel-h"><h2>Registers</h2><p>The processor’s own working slots.</p></header>${hi(L)
      // C and Rust lessons are about the stack, so the eight registers sit two to a row and leave it room.
      ? `<table class="state regs2"><tbody>${[0, 1, 2, 3].map(i => `<tr>${[regs[i], regs[i + 4]].map(r => { const ch = regChg.has(r) && r !== 15 ? ' class="chg"' : ''; return `<th scope="row"${ch}>${regName(r)}</th><td${ch}>${describe(m.reg[r], F, r < 7)}${ch ? '<span class="sr"> changed</span>' : ''}</td>`; }).join('')}</tr>`).join('')}</tbody></table>`
      : `<table class="state"><tbody>${regs.map(r => `<tr class="${regChg.has(r) && r !== 15 ? 'chg' : ''}"><th scope="row">${regName(r)}</th><td>${describe(m.reg[r], F, r < 7)}${regChg.has(r) && r !== 15 ? `<span class="was">was ${inRam(regChg.get(r)) || regChg.get(r) > 0xffff ? hex(regChg.get(r)) : signed(regChg.get(r))}</span>` : ''}</td></tr>`).join('')}</tbody></table>`}
      ${L.kind === 'asm' && !L.board ? `<p class="flags" aria-label="Condition flags">${['n', 'z', 'c', 'v'].map(f => `<span class="${m.flags[f] ? 'set' : ''}">${f.toUpperCase()} ${m.flags[f] ? 1 : 0}</span>`).join('')}<small>Set by the last arithmetic step. bne jumps while Z is 0.</small></p>` : ''}</section>`;
    const row = (a, name, cls = '') => { const v = m.word(a), w = m.lastWriter(a), age = w === null || W.dirty || cls ? 0 : m.pos - 1 - w, warm = age > 0 && age < 6, lab = name === 'return address' ? (() => { const t = W.prog.ins[W.prog.byAddr[v & ~1]]; return `${hex(v)} <span class="ptr ${t ? '' : 'lost'}">${t ? (t.loc ? 'back to line ' + t.loc : 'back to start-up') : 'no instruction at this address'}</span>`; })() : describe(v, F, !/^saved/.test(name || ''));
      return `<tr class="${memChg.has(a) ? 'chg' : warm ? 'warm' : ''} ${cls}"${warm ? ` style="--age:${age}"` : ''}><td class="ad">${hex(a)}</td><th scope="row">${esc(name || '')}</th><td>${w !== null && !W.dirty ? `<button class="who" data-who="${a}" title="Go to the step that wrote this value">${lab}</button>` : lab}${memChg.has(a) ? `<span class="was">was ${inRam(memChg.get(a)) ? hex(memChg.get(a)) : signed(memChg.get(a))}</span>` : ''}</td></tr>`; };
    if (hi(L)) {
      let body = '';
      F.stack.forEach((f, i) => {
        const lo = i + 1 < F.stack.length ? F.stack[i + 1].base : F.sp; if (lo >= f.base) return;
        body += `<tr class="fr"><th colspan="3" scope="colgroup">${esc(f.fn)}() ${i === F.stack.length - 1 ? '<span class="tag good">running</span>' : '<span class="tag">waiting</span>'}</th></tr>`;
        for (let a = f.base - 4; a >= lo; a -= 4) body += row(a, (F.names.get(a) || {}).name || F.labels.get(a) || 'unused');
      });
      let dead = ''; for (let a = F.sp - 4, n = 0; a >= W.low && n < 8; a -= 4, n++) if (m.lastWriter(a) !== null) dead += row(a, '', 'dead');
      h += `<section class="panel"><header class="panel-h"><h2>Stack</h2><p>One block per call, highest address at the top. Select a value to jump to the step that wrote it.</p></header>
        ${body || dead ? `<table class="state mem"><colgroup><col class="c-ad"><col class="c-nm"><col></colgroup><thead><tr><th>Address</th><th>Name</th><th>Value</th></tr></thead><tbody>${body}${dead ? `<tr class="fr"><th colspan="3" scope="colgroup">Released <span class="fine">Below sp. Old values stay until something overwrites them.</span></th></tr>${dead}` : ''}</tbody></table>` : '<p class="fine pad">Nothing on the stack yet. Step to watch main build its frame.</p>'}</section>`;
      if (W.prog.data.length) { const starts = Object.entries(W.prog.labels).filter(([, a]) => inRam(a)).sort((p, q) => p[1] - q[1]);
        const gname = a => { const [n, b] = starts.filter(([, v]) => v <= a).pop() || ['data', a], many = W.prog.data.filter(d => d.addr >= b && !starts.some(([, v]) => v > b && v <= d.addr)).length > 1; return many ? `${n}[${(a - b) / 4}]` : n; };
        h += `<section class="panel"><header class="panel-h"><h2>Globals</h2><p>Declared outside every function. Each keeps one address for the whole run.</p></header><table class="state mem"><colgroup><col class="c-ad"><col class="c-nm"><col></colgroup><thead><tr><th>Address</th><th>Name</th><th>Value</th></tr></thead><tbody>${W.prog.data.map(d => row(d.addr, gname(d.addr))).join('')}</tbody></table></section>`; }
    } else if (W.prog.data.length) {
      const rd = prev && prev.rd ? prev.rd : null, base = W.prog.data[0].addr, name = W.labelAt[base] || 'data';
      h += `<section class="panel"><header class="panel-h"><h2>Memory, byte by byte</h2><p>Each number takes 4 bytes, lowest byte first. The outlined bytes are what the last load read.</p></header>
        <table class="state bytes"><thead><tr><th>Address</th><th>Name</th><th>+0</th><th>+1</th><th>+2</th><th>+3</th><th>Word</th></tr></thead><tbody>${W.prog.data.map((d, i) => `<tr><td class="ad">${hex(d.addr)}</td><th scope="row">${esc(name)}[${i}]</th>${[0, 1, 2, 3].map(b => { const a = d.addr + b, on = rd && a >= rd[0] && a < rd[0] + rd[1]; return `<td class="byte ${on ? 'rd' : ''}">${m.ram[a - E.RAM_BASE].toString(16).padStart(2, '0')}${on ? '<span class="sr"> read</span>' : ''}</td>`; }).join('')}<td>${m.word(d.addr)}</td></tr>`).join('')}</tbody></table>
        ${rd ? `<p class="fine pad">Last load read ${rd[1]} bytes starting at ${hex(rd[0])}${(rd[0] - base) % 4 ? ', which is not the start of a number.' : '.'}</p>` : ''}</section>`;
    }
    if (L.board) h += board(m, prev);
    box.innerHTML = h;
  }
  function board(m, prev) {
    const oe = (m.io.oe & 4) !== 0, out = (m.io.out & 4) !== 0, lit = oe && out, R = W.resistor, mA = R === 'none' ? null : (3.3 - 2.0) / +R * 1000, burnt = lit && R === 'none';
    const bits = (v, name, off) => `<tr class="${prev && prev.gpio && prev.gpio[0][name === 'GPIO_OE' ? 'oe' : 'out'] !== v ? 'chg' : ''}"><th scope="row">${name}<small>${hex(E.SIO + off)}</small></th>${[7, 6, 5, 4, 3, 2, 1, 0].map(b => `<td class="bit ${(v >> b) & 1 ? 'one' : ''} ${b === 2 ? 'gp2' : ''}">${(v >> b) & 1}</td>`).join('')}</tr>`;
    const yn = (ok, t) => `<li class="${ok ? 'yes' : 'nope'}">${icon(ok ? 'ok' : 'no')}<span>${t}</span></li>`;
    return `<section class="panel"><header class="panel-h"><h2>Board</h2><p>A virtual Raspberry Pi Pico with an LED on pin GP2.</p></header>
      <svg class="board ${lit ? (burnt ? 'burnt' : 'lit') : ''}" viewBox="0 0 320 150" role="img" aria-label="Pico board. The LED on GP2 is ${burnt ? 'damaged' : lit ? 'on' : 'off'}.">
        <rect class="pcb" x="14" y="14" width="96" height="122" rx="5"/><rect class="usb" x="48" y="8" width="28" height="14" rx="2"/><rect class="chip" x="44" y="62" width="36" height="36" rx="2"/>
        ${[0, 1, 2, 3, 4, 5, 6, 7].map(i => `<rect class="pin" x="10" y="${26 + i * 13}" width="8" height="6"/><rect class="pin ${i === 2 ? 'hot' : ''}" x="106" y="${26 + i * 13}" width="8" height="6"/>`).join('')}
        <text x="62" y="118" text-anchor="middle" class="silk">PICO</text><text x="120" y="48" class="lab">GP2</text>
        <path class="wirep" d="M114 55h50"/>${R === 'none' ? '<path class="wirep" d="M164 55h44"/>' : `<rect class="res" x="164" y="48" width="44" height="14" rx="3"/><text x="186" y="42" text-anchor="middle" class="lab">${R} Ω</text>`}
        <path class="wirep" d="M208 55h30"/><circle class="halo" cx="256" cy="55" r="30"/><circle class="led" cx="256" cy="55" r="15"/>${burnt ? '<path class="x" d="m248 47 16 16m0-16-16 16"/>' : ''}
        <path class="wirep" d="M256 70v46h-24"/><text x="226" y="120" text-anchor="end" class="lab">GND</text></svg>
      <ul class="checks">${yn(oe, 'GP2 is an output <small>GPIO_OE bit 2</small>')}${yn(out, 'GP2 is driven high <small>GPIO_OUT bit 2</small>')}
        ${yn(lit && !burnt, lit ? (burnt ? 'Nothing limits the current. On a real board this can damage the LED or the pin.' : `LED is on at about ${mA.toFixed(1)} mA${+R <= 100 ? ', close to the most a Pico pin should supply' : ''}`) : 'No current flows, so the LED is off')}</ul>
      <div class="field inline"><label for="res">Resistor</label><select id="res">${[['none', 'None'], ['100', '100 Ω'], ['330', '330 Ω'], ['1000', '1 kΩ']].map(([v, t]) => `<option value="${v}" ${R === v ? 'selected' : ''}>${t}</option>`).join('')}</select><span class="fine">Current = (3.3 V − 2.0 V) ÷ resistance</span></div>
      <table class="state bitrow"><thead><tr><th>Register</th>${[7, 6, 5, 4, 3, 2, 1, 0].map(b => `<th>${b}</th>`).join('')}</tr></thead><tbody>${bits(m.io.oe, 'GPIO_OE', 0x20)}${bits(m.io.out, 'GPIO_OUT', 0x10)}</tbody></table></section>`;
  }
  function narrate(html) {
    const m = W.m, s = m.previous(), t = v => (html ? `<b>${v}</b>` : v);
    if (!s) return `Ready. Step runs one instruction${hi(W.lesson) ? `, and Line runs one line of ${LANG[W.lesson.kind]}` : ''}. Whatever a step changes is marked in gold.`;
    const x = W.prog.ins[s.i], F = frames(m.pos), nm = a => { const n = F.names.get(a & ~3); return n ? ` (${n.name} in ${n.fn})` : ''; }, show = v => (inRam(v) || v > 0xffff ? hex(v) : signed(v)), p = [];
    if (s.fault) return `${html ? `<code>${esc(x.text)}</code>` : x.text} stopped the program. ${s.fault.panic ? 'The check before the array access failed: ' : ''}${s.fault.msg}${s.fault.panic ? '.' : ''}`;
    if (s.rd && x.op !== 'pop') p.push(`read ${s.rd[1]} byte${s.rd[1] > 1 ? 's' : ''} at ${hex(s.rd[0])}${nm(s.rd[0])}`);
    s.mem.forEach(([a, , , n]) => p.push(`wrote ${t(show(n))} to ${hex(a)}${nm(a)}`));
    s.reg.forEach(([r, , n]) => p.push(`${regName(r)} is now ${t(show(n))}`));
    if (s.gpio) p.push(`pin registers are now OUT ${hex(s.gpio[1].out, 2)}, OE ${hex(s.gpio[1].oe, 2)}`);
    if (x.op === 'bl') p.push(`called ${x.args[0]}`);
    else if ((x.op === 'pop' && /pc/.test(x.args[0])) || x.op === 'bx') p.push('returned to the caller');
    else if (BR.includes(x.op)) p.push(s.pc && s.pc[1] !== s.pc[0] + 2 ? `jumped to ${x.args[0]}` : 'did not jump');
    if (s.flags && !p.length) p.push('compared the values and set the flags');
    if (x.op === 'bkpt') p.push('stopped the program');
    return `${html ? `<code>${esc(x.text)}</code>` : x.text}: ${p.join(', ') || 'no visible change'}.`;
  }
  function paintLesson() {
    const L = W.lesson, P = L.predict, pd = $('#predict');
    if (!P) pd.innerHTML = '';
    else if (W.predicted) { const o = P.options[W.predicted.i], right = P.options.find(x => x.ok);
      pd.innerHTML = `<div class="card ${o.ok ? 'good' : 'bad'}"><span class="cap">Your prediction</span><p class="q">${esc(P.q)}</p><p class="verdict">${icon(o.ok ? 'ok' : 'no')} You said: ${esc(o.t)}. ${o.ok ? 'Correct.' : 'Not quite.'}</p><p>${esc(o.why)}</p>${o.ok ? '' : `<p>The answer is: ${esc(right.t)}. ${esc(right.why.replace(/^Right\. /, ''))}</p><p class="fine">Added to your “to revisit” list: ${esc(C.misconceptions[o.mis])}.</p>`}</div>`; }
    else if (W.m && W.gate >= 0 && W.m.pos === W.gate) pd.innerHTML = `<form class="card ask" id="pform" novalidate><span class="cap">Predict before you step</span><fieldset><legend class="q">${esc(P.q)}</legend>${P.options.map((o, i) => `<label class="radio"><input type="radio" name="p" value="${i}" required> <span>${esc(o.t)}</span></label>`).join('')}</fieldset><button class="btn primary" type="submit">Lock in my answer</button><p class="fine" id="pmsg" role="alert"></p></form>`;
    else pd.innerHTML = W.gate >= 0 ? `<div class="card quiet"><span class="cap">Prediction ahead</span><p>Stepping pauses ${P.beforeLine ? 'before line ' + P.beforeLine : 'part way through'} and asks what you expect to see.</p></div>` : '';
    $('#hints').innerHTML = (L.hint || []).slice(0, W.hints).map((t, i) => `<p class="hint"><span class="cap">Hint ${i + 1}</span> ${esc(t)}</p>`).join('') +
      (W.hints < (L.hint || []).length ? `<button class="btn small" data-w="hint">${W.hints ? 'Another hint' : 'Show a hint'}</button>` : L.fix && atStart() ? '<button class="btn small" data-w="solve">Show the fix in the editor</button>' : '');
    const T = W.tests, all = T && T.every(t => t.ok), idx = C.lessons.indexOf(L), nxt = C.lessons[idx + 1];
    $('#tests').innerHTML = `<div class="card ${T ? (all ? 'good' : 'bad') : ''}"><span class="cap">Checks on the machine</span>
      <ul class="checks">${L.tests.map((t, i) => { const r = T && T[i]; return `<li class="${r ? (r.ok ? 'yes' : 'nope') : 'todo'}">${r ? icon(r.ok ? 'ok' : 'no') : '<i></i>'}<span>${esc(t.label)}${r && !r.ok ? `<small>${esc(r.why)}</small>` : ''}</span></li>`; }).join('')}</ul>
      ${T ? (all ? `<p class="verdict">${icon('ok')} Lesson complete.</p>${W.assign ? '<p>Use Hand in to send this result to your instructor.</p>' : nxt ? `<a class="btn primary" href="#lesson-${nxt.id}">Next: ${nxt.num} ${esc(nxt.title)}</a>` : '<a class="btn primary" href="#home">Back to the course map</a>'}` : `<p class="fine">These are read from registers and memory after the run, so you see what the program did and why it falls short.</p>`) : '<p class="fine">Checked when the program runs to its end.</p>'}</div>`;
  }
  function paintTransport() {
    const len = W.result ? W.result.steps.length : 0, pos = W.m ? W.m.pos : 0, sc = $('#scrub');
    sc.max = len; sc.value = pos; sc.disabled = !W.m; sc.style.setProperty('--p', (len ? pos / len * 100 : 0) + '%'); sc.setAttribute('aria-valuetext', `step ${pos} of ${len}`);
    $('#count').textContent = W.dirty ? 'edited' : `${pos} / ${len}`;
    const stuck = W.m && gated() && pos === W.gate;
    $$('[data-w="step"],[data-w="line"]').forEach(b => { b.disabled = !!W.m && !W.dirty && (pos >= len || stuck); });
    $$('[data-w="back"],[data-w="reset"]').forEach(b => { b.disabled = !W.m || W.dirty || pos === 0; });
    $('#runic').innerHTML = icon(W.timer ? 'pause' : 'play'); $('#runtx').textContent = W.timer ? 'Pause' : 'Run';
    $('.ticks').innerHTML = !W.result || len > 400 || !len ? '' : W.result.steps.map((s, k) => (s.mem.length || s.gpio ? `<i style="left:${((k + 1) / len) * 100}%"></i>` : '')).join('') + (gated() ? `<b style="left:${(W.gate / len) * 100}%" title="Prediction"></b>` : '');
    const er = $('#errs'), f = W.result && W.result.fault, end = W.m && pos === len;
    er.innerHTML = W.errors.length ? `<div class="errbox"><b>${hi(W.lesson) ? 'This does not compile yet' : `${W.errors.length} problem${W.errors.length > 1 ? 's' : ''} in the code`}</b><ul>${W.errors.map(e => `<li>${e.line != null ? `<span class="ln">Line ${e.line + 1}</span> ` : ''}${esc(e.msg)}</li>`).join('')}</ul></div>`
      : f && end ? `<div class="errbox"><b>${f.limit ? 'Stopped: the program did not finish' : f.panic ? `Panic: the program stopped itself at line ${W.prog.ins[f.i].loc}` : 'Fault: the machine stopped the program'}</b><p>${f.panic ? 'A check that the compiler placed before the array access failed: ' : ''}${esc(f.msg)}${f.panic ? '.' : ''}</p>${f.limit ? '<p>Step back from here, or go to the start and step forward to find the loop.</p>' : ''}</div>` : '';
    $('#narr').innerHTML = W.m && !W.dirty ? `<span class="cap">Last step</span> ${narrate(true)}` : W.dirty ? '<span class="cap">Edited</span> Rebuilding from your changes.' : '';
  }
  function wire() {
    const svg = $('.wire'); if (!svg || !W) return; svg.innerHTML = '';
    if (window.innerWidth < 1180 || !W.m || W.dirty) return;
    const seen = el => { if (!el) return null; const r = el.getBoundingClientRect(), s = el.closest('.scroll').getBoundingClientRect(); return r.height && r.top >= s.top - 2 && r.bottom <= s.bottom + 2 ? r : null; };
    const mid = r => r.top + r.height / 2, out = (el, r) => [Math.min(textEnd(el).right + 10, r.right - 8), mid(r)];
    const a = seen($('#ed .band.ran.on')), al = a && $$('#ed .ink .l')[srcLine(W.m.previous())], bl = $('#asm li.ran'), b = seen(bl);
    const reg = $('.mach-col .chg'), c = seen($('.mach-col .mem .chg, .mach-col .bytes tr:has(.rd)')) || seen(reg && reg.closest('tr'));
    const links = [];
    if (hi(W.lesson)) { if (a && al && b) links.push([...out(al, a), b.left + 2, mid(b)]); if (b && c) links.push([...out($('code', bl), b), c.left + 2, mid(c)]); }
    else if (a && al && c) links.push([...out(al, a), c.left + 2, mid(c)]);
    trace(svg, links);
  }
  function paint() {
    paintEditor(); paintAsm(); paintMachine(); paintLesson(); paintTransport();
    const c = window.innerWidth >= 1180 && $('.mach-col .mem .chg, .mach-col .bytes .rd'); if (c) c.scrollIntoView({ block: 'nearest' });
    requestAnimationFrame(wire);
  }

  // ---- moving through the run ----
  function stop() { if (W && W.timer) { clearInterval(W.timer); W.timer = null; } }
  function finish() {
    const F = frames(W.result.steps.length), x = { callerWrites: F.callerWrites, writes: F.writes, vars: F.vars, sawFault: !!W.result.fault && !W.result.fault.limit };
    W.tests = W.lesson.tests.map(t => { const ok = !!t.check(W.m, W.result, x); return { ok, why: ok ? '' : t.fail(W.m, W.result, x) }; });
    if (W.tests.every(t => t.ok)) { (S.progress[W.lesson.id] = S.progress[W.lesson.id] || {}).done = true; save('progress'); }
  }
  function goTo(n, quiet) {
    if ((W.dirty || !W.m) && !build()) { say(`The code has ${W.errors.length} problem${W.errors.length > 1 ? 's' : ''}. ${W.errors[0].msg}`); if (W.tab !== 'code') tab('code'); return false; }
    const len = W.result.steps.length, was = W.m.pos;
    n = Math.max(0, Math.min(len, n)); if (gated() && n > W.gate) n = W.gate;
    W.m.seek(n); W.tests = null; if (n === len) finish();
    if (n === len || (gated() && n === W.gate)) stop();
    paint();
    if (gated() && n === W.gate && n >= was) { if (window.innerWidth < 1180) tab('lesson'); const f = $('#pform input'); if (f) f.focus(); say('Paused for a prediction. ' + W.lesson.predict.q); }
    else if (!quiet) say(`Step ${n} of ${len}. ${narrate(false)}${n === len && W.tests ? ` ${W.tests.filter(t => t.ok).length} of ${W.tests.length} checks pass.` : ''}`);
    return true;
  }
  function stepLine() {
    if ((W.dirty || !W.m) && !goTo(0, true)) return;
    const st = W.result.steps, ins = W.prog.ins; let n = W.m.pos; if (n >= st.length) return;
    const loc = ins[st[n].i].loc; do n++; while (n < st.length && ins[st[n].i].loc === loc);
    goTo(n);
  }
  function run() {
    if (W.timer) { stop(); paintTransport(); return; }
    if ((W.dirty || !W.m) && !goTo(0, true)) return;
    const len = W.result.steps.length; if (W.m.pos >= len) W.m.seek(0);
    if (calm()) { goTo(len); return; }
    const per = Math.ceil(len / 240);
    W.timer = setInterval(() => { goTo(W.m.pos + per, true); }, 70); paintTransport();
  }
  function tab(k) { W.tab = k; $('.work').dataset.tab = k; $$('.tabs [role=tab]').forEach(b => b.setAttribute('aria-selected', b.dataset.tab === k)); requestAnimationFrame(wire); }
  function setSrc(v) { W.src = v; $('#ed textarea').value = v; (S.progress[W.lesson.id] = S.progress[W.lesson.id] || {}).src = v; save('progress'); build(); }
  async function submit() {
    if (!W.tests) { toast('Run and check your work before handing it in.'); return; }
    const a = W.assign, pass = W.tests.filter(t => t.ok).length, score = Math.round(a.points * pass / W.tests.length);
    const r = await dialog(`Hand in ${a.title}?`, `<p>${pass} of ${W.tests.length} checks pass, which scores ${score} of ${a.points}. You can hand in again until ${fmtDate(a.due)}; the latest attempt counts.</p>${online() ? '' : '<p class="tag warn">You are offline. The hand-in will be queued and sent when you reconnect.</p>'}`, '<button class="btn" value="no">Not yet</button><button class="btn primary" value="yes">Hand in</button>');
    if (r !== 'yes') return;
    S.subs[a.id] = { score, at: Date.now(), queued: !online() }; save('subs');
    dialog(online() ? 'Handed in' : 'Queued', `<p>${online() ? `${esc(a.title)} scored ${score} of ${a.points} for ${esc(COURSE.name)}.` : 'Saved on this device. It will be sent when the connection returns.'}</p>${W.tests.some(t => !t.ok) ? `<ul>${W.tests.map((t, i) => (t.ok ? '' : `<li>${esc(W.lesson.tests[i].label)}: ${esc(t.why)}</li>`)).join('')}</ul>` : ''}`, '<a class="btn" href="#work">All assignments</a><button class="btn primary" value="ok">Keep working</button>');
  }

  // ---- events ----
  document.addEventListener('click', e => {
    if (!W) return;
    const t = e.target.closest('[data-tab]'); if (t && t.closest('.tabs')) { tab(t.dataset.tab); return; }
    const gl = e.target.closest('.gutter [data-line]');
    if (gl) { // run forward to the next time this line starts, or from the top if it does not come up again
      if ((W.dirty || !W.m) && !goTo(0, true)) return;
      const st = W.result.steps, n = +gl.dataset.line, starts = k => srcLine(st[k]) === n && (!k || srcLine(st[k - 1]) !== n);
      let k = st.findIndex((_, i) => i > W.m.pos && starts(i)); if (k < 0) k = st.findIndex((_, i) => starts(i));
      stop(); if (k < 0) toast(`No instruction in this run came from line ${n + 1}.`); else goTo(k);
      return;
    }
    const who = e.target.closest('[data-who]');
    if (who) { const k = W.m.lastWriter(+who.dataset.who); stop(); goTo(k + 1, true); say(`Step ${k + 1} wrote this value. ${narrate(false)}`); return; }
    const b = e.target.closest('[data-w]'); if (!b) return;
    const w = b.dataset.w; if (w !== 'run') stop();
    if (w === 'step') goTo(W.m && !W.dirty ? W.m.pos + 1 : 1);
    if (w === 'back') goTo(W.m.pos - 1);
    if (w === 'reset') goTo(0);
    if (w === 'line') stepLine();
    if (w === 'run') run();
    if (w === 'check') { if (goTo(0, true)) goTo(Infinity); if (window.innerWidth < 1180 && W.tests) tab('lesson'); }
    if (w === 'hint') { W.hints++; paintLesson(); say('Hint: ' + W.lesson.hint[W.hints - 1]); }
    if (w === 'solve') { setSrc(fixSrc(W.lesson)); toast('The fix is in the editor. Run it and compare.'); }
    if (w === 'notes') dialog(`What this prototype compiles: ${LANG[W.lesson.kind]}`, `<p>This page has its own small compiler. It handles the ${LANG[W.lesson.kind]} these lessons use and tells you when a line is outside that.</p><ul>${K.notes[W.lesson.kind].map(t => `<li>${esc(t)}</li>`).join('')}</ul><p class="fine">The full product will compile with ${W.lesson.kind === 'rust' ? 'rustc' : 'GCC'} on a server.</p>`);
    if (w === 'resetcode') { setSrc(startSrc(W.lesson)); toast('Starting code restored.'); }
    if (w === 'submit') submit();
  });
  document.addEventListener('input', e => {
    if (!W) return;
    if (e.target.matches('#ed textarea')) { stop(); W.src = e.target.value; W.dirty = true; (S.progress[W.lesson.id] = S.progress[W.lesson.id] || {}).src = W.src; save('progress'); W.tests = null; paintEditor(); paintTransport(); wire();
      clearTimeout(W.deb); W.deb = setTimeout(() => { if (W && W.dirty) build(); }, 400); } // rebuild once typing pauses
    if (e.target.id === 'scrub') { stop(); goTo(+e.target.value); }
  });
  document.addEventListener('change', e => { if (W && e.target.id === 'res') { W.resistor = e.target.value; paintMachine(); const n = $('#res'); n.focus(); say($('.board').getAttribute('aria-label') + ' ' + $$('.mach-col .checks li').pop().textContent); } });
  document.addEventListener('submit', e => {
    if (!W || e.target.id !== 'pform') return;
    e.preventDefault(); const c = e.target.p.value;
    if (c === '') { $('#pmsg').textContent = 'Choose one answer first.'; return; }
    const o = W.lesson.predict.options[+c];
    W.predicted = { i: +c, ok: o.ok }; (S.progress[W.lesson.id] = S.progress[W.lesson.id] || {}).predicted = W.predicted; save('progress');
    if (!o.ok) { S.mis.push({ code: o.mis, lesson: W.lesson.id, at: Date.now() }); save('mis'); }
    paint(); say(`${o.ok ? 'Correct.' : 'Not quite.'} ${o.why} Stepping is unlocked.`);
    const v = $('#predict .card'); if (v) { v.tabIndex = -1; v.focus(); }
  }, true);
  document.addEventListener('keydown', e => {
    if (!W || e.ctrlKey || e.metaKey || e.altKey || e.target.closest('input,textarea,select,dialog')) return;
    const k = e.key.toLowerCase(), map = { '.': 'step', ',': 'back', l: 'line', r: 'run', 0: 'reset' };
    if (map[k]) { const b = $(`[data-w="${map[k]}"]`); if (b && !b.disabled) { e.preventDefault(); b.click(); } }
  });
  window.addEventListener('resize', () => requestAnimationFrame(wire));
  document.addEventListener('scroll', () => requestAnimationFrame(wire), true);

  window.LSWork = { open, leave, frames, tint };
})();

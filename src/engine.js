// Lowstack prototype engine: a small ARM Thumb-style machine that records
// every register and memory change so the UI can step in both directions.
(function (root) {
  const RAM_BASE = 0x20000000, RAM_SIZE = 0x1000, STACK_TOP = RAM_BASE + RAM_SIZE;
  const FLASH_BASE = 0x10000000, SIO = 0xd0000000;
  const GPIO = { OUT: 0x10, SET: 0x14, CLR: 0x18, XOR: 0x1c, OE: 0x20, OE_SET: 0x24, OE_CLR: 0x28 };
  const STEP_LIMIT = 20000;
  const REG = { sp: 13, lr: 14, pc: 15, fp: 7 };
  for (let i = 0; i < 13; i++) REG['r' + i] = i;
  const BRANCH = { b: () => true, beq: f => f.z, bne: f => !f.z, blt: f => f.n !== f.v, bge: f => f.n === f.v,
    bgt: f => !f.z && f.n === f.v, ble: f => f.z || f.n !== f.v, bcs: f => f.c, bcc: f => !f.c };
  const u32 = x => x >>> 0;
  const hex = (x, w = 8) => '0x' + u32(x).toString(16).padStart(w, '0');

  function num(t, labels) {
    t = t.replace(/^[#=]/, '');
    if (/^-?0x[0-9a-f]+$/i.test(t) || /^-?\d+$/.test(t)) return Number(t);
    if (labels && t in labels) return labels[t];
    return NaN;
  }

  // assemble(text) -> { ins, labels, vars, errors }
  function assemble(text) {
    const ins = [], labels = {}, vars = [], errors = [], data = [], panics = {};
    let loc = 0, section = 'text', dataAddr = RAM_BASE, addr = FLASH_BASE;
    const lines = text.split('\n');
    lines.forEach((raw, i) => {
      let s = raw.replace(/(@|\/\/|;).*$/, '').trim();
      if (!s) return;
      let m;
      while ((m = s.match(/^([A-Za-z_]\w*):\s*/))) {
        labels[m[1]] = section === 'text' ? addr : dataAddr;
        if (section === 'text') ins.push({ label: m[1], marker: true, addr, line: i });
        s = s.slice(m[0].length);
      }
      if (!s) return;
      if ((m = s.match(/^\.panic\s+(\d+)\s+(.*)$/))) { panics[m[1]] = m[2]; return; }
      if (s[0] === '.') {
        const [d, ...rest] = s.split(/[\s,]+/);
        if (d === '.loc') loc = Number(rest[0]);
        else if (d === '.data') section = 'data';
        else if (d === '.text') section = 'text';
        else if (d === '.word') rest.forEach(w => { data.push({ addr: dataAddr, value: w, line: i }); dataAddr += 4; });
        else if (d === '.var') vars.push({ name: rest[0], fn: rest[1], off: Number(rest[2]), size: Number(rest[3] || 4) });
        else errors.push({ line: i, msg: `Unknown directive ${d}` });
        return;
      }
      if (section !== 'text') { errors.push({ line: i, msg: 'Instructions belong in .text' }); return; }
      const sp = s.indexOf(' ');
      const op = (sp < 0 ? s : s.slice(0, sp)).toLowerCase();
      const rest = sp < 0 ? '' : s.slice(sp + 1).trim();
      const args = [];
      let depth = 0, cur = '';
      for (const ch of rest) {
        if (ch === '[' || ch === '{') depth++;
        if (ch === ']' || ch === '}') depth--;
        if (ch === ',' && depth === 0) { args.push(cur.trim()); cur = ''; } else cur += ch;
      }
      if (cur.trim()) args.push(cur.trim());
      ins.push({ op, args, text: s.replace(/\s+/g, ' '), line: i, loc, addr });
      addr += op === 'bl' ? 4 : 2;
    });
    const real = ins.filter(x => !x.marker);
    real.forEach((x, k) => { x.idx = k; });
    const byAddr = {};
    real.forEach(x => { byAddr[x.addr] = x.idx; });
    const known = new Set(['push', 'pop', 'mov', 'movs', 'add', 'adds', 'sub', 'subs', 'mul', 'muls', 'ldr', 'str', 'ldrb', 'strb',
      'cmp', 'bl', 'bx', 'lsls', 'lsrs', 'asrs', 'ands', 'orrs', 'eors', 'negs', 'mvns', 'udf', 'nop', 'bkpt', ...Object.keys(BRANCH)]);
    real.forEach(x => {
      if (!known.has(x.op)) errors.push({ line: x.line, msg: `Unknown instruction "${x.op}". This machine knows: mov, add, sub, mul, ldr, str, cmp, b, beq, bne, blt, bge, bgt, ble, bl, bx, push, pop, lsls, lsrs, asrs, ands, orrs, eors, negs, mvns.` });
      if ((x.op in BRANCH || x.op === 'bl') && !(x.args[0] in labels)) errors.push({ line: x.line, msg: `Label "${x.args[0] || ''}" is not defined.` });
      x.args.forEach(a => {
        const r = a.replace(/[\[\]{}#=]/g, ' ').trim().split(/[\s,]+/);
        r.forEach(t => { if (/^r\d+$/i.test(t) && !(t.toLowerCase() in REG)) errors.push({ line: x.line, msg: `"${t}" is not a register. Registers are r0 to r12, sp, lr and pc.` }); });
      });
    });
    data.forEach(d => { d.value = num(d.value, labels); if (Number.isNaN(d.value)) errors.push({ line: d.line, msg: 'Bad .word value' }); });
    return { ins: real, labels, vars, errors, data, byAddr, lines, panics };
  }

  // run(program, entry) -> { steps, init, exit, fault }
  // Each step: { i, reg:[[r,old,new]], mem:[[addr,size,old,new]], gpio:[k,old,new][], flags:[old,new], depth }
  function run(prog, entry = '_start') {
    const reg = new Array(16).fill(0), ram = new Uint8Array(RAM_SIZE);
    let flags = { n: false, z: false, c: false, v: false };
    const io = { out: 0, oe: 0 };
    prog.data.forEach(d => { for (let b = 0; b < 4; b++) ram[d.addr - RAM_BASE + b] = (d.value >>> (8 * b)) & 255; });
    reg[13] = STACK_TOP; reg[14] = 0xfffffffe;
    reg[15] = prog.labels[entry] ?? (prog.ins[0] ? prog.ins[0].addr : FLASH_BASE);
    const init = { reg: reg.slice(), ram: ram.slice(), flags: { ...flags }, io: { ...io } };
    const steps = [];
    let fault = null, exit = null, depth = 0, cur;
    const setReg = (r, v) => { v = u32(v); if (reg[r] !== v) { cur.reg.push([r, reg[r], v]); reg[r] = v; } };
    const bad = (a, size, what) => { throw { fault: true, addr: a, msg: `${what} ${size} byte${size > 1 ? 's' : ''} at ${hex(a)}, which is not RAM. Valid RAM is ${hex(RAM_BASE)} to ${hex(STACK_TOP - 1)}.` + (a < 0x100 ? ' An address this close to zero usually means a null or uninitialised pointer.' : '') }; };
    const read = (a, size) => {
      a = u32(a);
      if (a >= SIO && a < SIO + 0x100) return a - SIO === GPIO.OUT ? io.out : a - SIO === GPIO.OE ? io.oe : 0;
      if (a < RAM_BASE || a + size > STACK_TOP) bad(a, size, 'Read');
      cur.rd = [a, size];
      let v = 0; for (let b = 0; b < size; b++) v |= ram[a - RAM_BASE + b] << (8 * b);
      return u32(v);
    };
    const write = (a, size, v) => {
      a = u32(a); v = u32(v);
      if (a >= SIO && a < SIO + 0x100) {
        const o = a - SIO, before = { ...io };
        if (o === GPIO.OUT) io.out = v; else if (o === GPIO.SET) io.out |= v; else if (o === GPIO.CLR) io.out &= ~v;
        else if (o === GPIO.XOR) io.out ^= v; else if (o === GPIO.OE) io.oe = v; else if (o === GPIO.OE_SET) io.oe |= v;
        else if (o === GPIO.OE_CLR) io.oe &= ~v;
        io.out = u32(io.out); io.oe = u32(io.oe);
        cur.gpio = [before, { ...io }];
        return;
      }
      if (a < RAM_BASE || a + size > STACK_TOP) bad(a, size, 'Write');
      const keep = cur.rd, old = read(a, size); cur.rd = keep; // the old value is for undo, not a program read
      for (let b = 0; b < size; b++) ram[a - RAM_BASE + b] = (v >>> (8 * b)) & 255;
      cur.mem.push([a, size, old, size === 1 ? v & 255 : v]);
    };
    const setNZ = v => { const f = { ...flags, n: (v >>> 31) === 1, z: u32(v) === 0 }; return f; };
    const R = t => { const r = REG[String(t).toLowerCase()]; if (r === undefined) throw { fault: true, msg: `"${t}" is not a register.` }; return r; };
    const isReg = t => String(t).toLowerCase() in REG;
    const val = t => (isReg(t) ? reg[R(t)] : u32(num(t, prog.labels)));
    const memArg = a => { const p = a.replace(/[\[\]\s]/g, '').split(','); return u32(reg[R(p[0])] + (p[1] ? val(p[1]) : 0)); };
    const list = a => a.replace(/[{}\s]/g, '').split(',').map(R).sort((x, y) => x - y);

    while (steps.length < STEP_LIMIT) {
      const pc = reg[15], i = prog.byAddr[pc];
      if (pc === 0xfffffffe) { exit = { code: reg[0] }; break; }
      if (i === undefined) { fault = { msg: `The program counter jumped to ${hex(pc)}, where there is no instruction. This usually means a return address on the stack was overwritten.`, addr: pc }; break; }
      const x = prog.ins[i], a = x.args;
      cur = { i, reg: [], mem: [], gpio: null, flags: null, depth };
      let next = pc + (x.op === 'bl' ? 4 : 2), nf = null;
      try {
        const three = (f, setf) => {
          const d = R(a[0]); const l = a.length === 3 ? val(a[1]) : reg[d]; const r = val(a[a.length - 1]);
          const res = f(l, r); if (setf) nf = setf(l, r, res); setReg(d, res);
        };
        const addF = (l, r, res) => ({ n: (u32(res) >>> 31) === 1, z: u32(res) === 0, c: l + r > 0xffffffff, v: ((~(l ^ r) & (l ^ res)) >>> 31) === 1 });
        const subF = (l, r, res) => ({ n: (u32(res) >>> 31) === 1, z: u32(res) === 0, c: l >= r, v: (((l ^ r) & (l ^ res)) >>> 31) === 1 });
        switch (x.op) {
          case 'nop': break;
          case 'bkpt': exit = { code: reg[0] }; break;
          case 'mov': setReg(R(a[0]), val(a[1])); break;
          case 'movs': { const v = val(a[1]); nf = setNZ(v); setReg(R(a[0]), v); break; }
          case 'add': three((l, r) => l + r); break;
          case 'adds': three((l, r) => l + r, addF); break;
          case 'sub': three((l, r) => l - r); break;
          case 'subs': three((l, r) => l - r, subF); break;
          case 'mul': case 'muls': three((l, r) => Math.imul(l, r), x.op === 'muls' ? (l, r, res) => setNZ(res) : null); break;
          case 'ands': three((l, r) => l & r, (l, r, res) => setNZ(res)); break;
          case 'orrs': three((l, r) => l | r, (l, r, res) => setNZ(res)); break;
          case 'eors': three((l, r) => l ^ r, (l, r, res) => setNZ(res)); break;
          case 'lsls': three((l, r) => l << (r & 31), (l, r, res) => setNZ(res)); break;
          case 'lsrs': three((l, r) => l >>> (r & 31), (l, r, res) => setNZ(res)); break;
          case 'asrs': three((l, r) => l >> (r & 31), (l, r, res) => setNZ(res)); break;
          case 'negs': { const v = u32(-val(a[1])); nf = setNZ(v); setReg(R(a[0]), v); break; }
          case 'mvns': { const v = u32(~val(a[1])); nf = setNZ(v); setReg(R(a[0]), v); break; }
          // udf is how a program stops itself; the compiler attaches the reason
          case 'udf': throw { fault: true, panic: true, msg: (prog.panics[num(a[0])] || 'The program stopped itself.').replace(/\{(\w+)\}/g, (_, r) => reg[R(r)]) };
          case 'cmp': { const l = val(a[0]), r = val(a[1]); nf = subF(l, r, l - r); break; }
          case 'ldr': if (a[1][0] === '=') setReg(R(a[0]), val(a[1])); else setReg(R(a[0]), read(memArg(a[1]), 4)); break;
          case 'ldrb': setReg(R(a[0]), read(memArg(a[1]), 1)); break;
          case 'str': write(memArg(a[1]), 4, reg[R(a[0])]); break;
          case 'strb': write(memArg(a[1]), 1, reg[R(a[0])]); break;
          case 'push': { const rs = list(a[0]); let s = reg[13] - 4 * rs.length; if (s < RAM_BASE) throw { fault: true, addr: s, msg: 'Stack overflow: the stack grew below the bottom of RAM.' }; const base = s; rs.forEach(r => { write(s, 4, reg[r]); s += 4; }); setReg(13, base); break; }
          case 'pop': { const rs = list(a[0]); let s = reg[13]; rs.forEach(r => { const v = read(s, 4); s += 4; if (r === 15) { next = v & ~1; depth--; } else setReg(r, v); }); setReg(13, s); break; }
          case 'bl': setReg(14, next | 1); next = prog.labels[a[0]]; depth++; break;
          case 'bx': next = reg[R(a[0])] & ~1; depth--; break;
          default: if (x.op in BRANCH) { if (BRANCH[x.op](flags)) next = prog.labels[a[0]]; }
        }
      } catch (e) {
        if (!e.fault) throw e;
        fault = { msg: e.msg, addr: e.addr, i, panic: !!e.panic }; cur.fault = fault; steps.push(cur); break;
      }
      if (nf) { cur.flags = [flags, nf]; flags = nf; }
      cur.depth = depth;
      if (exit) { steps.push(cur); break; }
      setRegPC(next);
      steps.push(cur);
      if (u32(next) === 0xfffffffe) { exit = { code: reg[0] }; break; }
    }
    function setRegPC(v) { cur.pc = [reg[15], u32(v)]; reg[15] = u32(v); }
    if (!exit && !fault && steps.length >= STEP_LIMIT) fault = { msg: `Stopped after ${STEP_LIMIT.toLocaleString()} instructions. The program is probably in a loop that never ends.`, limit: true };
    return { steps, init, exit, fault };
  }

  // Machine: a cursor over a recorded run. seek(n) applies or undoes deltas.
  function Machine(prog, result) {
    const m = { prog, result, pos: 0, reg: result.init.reg.slice(), ram: result.init.ram.slice(), flags: { ...result.init.flags }, io: { ...result.init.io }, writer: new Map() };
    const poke = (a, size, v) => { for (let b = 0; b < size; b++) m.ram[a - RAM_BASE + b] = (v >>> (8 * b)) & 255; };
    m.forward = () => {
      const s = result.steps[m.pos]; if (!s) return false;
      s.reg.forEach(([r, , n]) => { m.reg[r] = n; });
      s.mem.forEach(([a, size, , n]) => { poke(a, size, n); for (let b = 0; b < size; b++) { const k = a + b; (m.writer.get(k) || m.writer.set(k, []).get(k)).push(m.pos); } });
      if (s.gpio) m.io = { ...s.gpio[1] };
      if (s.flags) m.flags = s.flags[1];
      if (s.pc) m.reg[15] = s.pc[1];
      m.pos++; return true;
    };
    m.back = () => {
      if (m.pos === 0) return false;
      const s = result.steps[--m.pos];
      s.reg.forEach(([r, o]) => { m.reg[r] = o; });
      s.mem.slice().reverse().forEach(([a, size, o]) => { poke(a, size, o); for (let b = 0; b < size; b++) m.writer.get(a + b).pop(); });
      if (s.gpio) m.io = { ...s.gpio[0] };
      if (s.flags) m.flags = s.flags[0];
      if (s.pc) m.reg[15] = s.pc[0];
      return true;
    };
    m.seek = n => { n = Math.max(0, Math.min(result.steps.length, n)); while (m.pos < n) m.forward(); while (m.pos > n) m.back(); };
    m.word = a => { const o = a - RAM_BASE; return u32(m.ram[o] | (m.ram[o + 1] << 8) | (m.ram[o + 2] << 16) | (m.ram[o + 3] << 24)); };
    m.lastWriter = a => { const w = m.writer.get(a); return w && w.length ? w[w.length - 1] : null; };
    m.current = () => result.steps[m.pos] || null;      // the step about to run
    m.previous = () => (m.pos ? result.steps[m.pos - 1] : null); // the step that just ran
    return m;
  }

  const api = { assemble, run, Machine, hex, u32, RAM_BASE, RAM_SIZE, STACK_TOP, FLASH_BASE, SIO, GPIO, STEP_LIMIT, REG };
  if (typeof module !== 'undefined' && module.exports) module.exports = api; else root.LSEngine = api;
})(typeof window !== 'undefined' ? window : globalThis);

// Lowstack prototype compiler. It turns a teaching subset of C, and of Rust,
// into the prototype machine's assembly, with the line and variable tables
// the workspace needs. The product compiles with real toolchains on a server.
(function (root) {
  const fail = (line, msg) => { throw { line, msg }; };
  const INT = { p: 0, n: 0 };
  const OPS = ['..=', '<<=', '>>=', '->', '..', '++', '--', '+=', '-=', '*=', '/=', '%=', '&=', '|=', '^=', '==', '!=', '<=', '>=', '&&', '||', '<<', '>>', ...'+-*/%&|^~!<>=(){}[];,:.'];
  const KEY = { c: ['int', 'void', 'unsigned', 'signed', 'const', 'return', 'if', 'else', 'while', 'for', 'break', 'continue'],
    rust: ['fn', 'let', 'mut', 'return', 'if', 'else', 'while', 'loop', 'for', 'in', 'break', 'continue', 'as', 'true', 'false'] };
  const NO_TYPE = { c: ['char', 'float', 'double', 'long', 'short', 'struct', 'union', 'enum', 'bool'], rust: ['f32', 'f64', 'char', 'String', 'str', 'Vec', 'i64', 'u64', 'struct', 'enum', 'impl'] };
  const NO_STMT = { do: 'do-while loops', switch: 'switch statements', goto: 'goto', match: 'match expressions', struct: 'structs', typedef: 'typedef', use: 'imports' };
  const LIB = n => (/^(printf|puts|putchar|scanf|println|print)$/.test(n) ? `${n} is not available. This program runs on a bare chip with no screen or keyboard. Return a value from main, or watch the variable in memory.`
    : /^(malloc|free|calloc)$/.test(n) ? `${n} is not available in this prototype. Lesson 1.7, on the heap, is planned.` : null);
  const DIV = 'This chip has no divide instruction. A full compiler calls a library routine for / and %, and this prototype does not include one. Use a shift, or subtract in a loop.';

  function lex(src) {
    const out = []; let i = 0, line = 1, m;
    while (i < src.length) {
      const ch = src[i], rest = src.slice(i);
      if (ch === '\n') { line++; i++; } else if (/\s/.test(ch)) i++;
      else if (rest.startsWith('//')) { while (i < src.length && src[i] !== '\n') i++; }
      else if (rest.startsWith('/*')) { const e = src.indexOf('*/', i + 2); if (e < 0) fail(line, 'This comment is opened with /* and never closed.'); line += src.slice(i, e).split('\n').length - 1; i = e + 2; }
      else if ((m = /^(0x[0-9a-fA-F]+|\d+)(_?[iu](?:8|16|32|size))?/.exec(rest))) {
        if (/^\.\d/.test(rest.slice(m[0].length))) fail(line, 'Numbers with a decimal point are not supported. This chip has no floating-point unit.');
        out.push({ t: 'num', v: Number(m[1]), line }); i += m[0].length;
      } else if ((m = /^[A-Za-z_]\w*/.exec(rest))) { out.push({ t: 'id', v: m[0], line }); i += m[0].length; }
      else { const op = OPS.find(o => rest.startsWith(o)); if (!op) fail(line, ch === '"' || ch === "'" ? 'Text and character values are not supported yet. Use numbers.' : `Unexpected character "${ch}".`); out.push({ t: 'op', v: op, line }); i += op.length; }
    }
    out.push({ t: 'eof', v: 'the end of the file', line });
    return out;
  }

  function parse(src, lang) {
    const T = lex(src), rust = lang === 'rust', key = new Set(KEY[lang]); let p = 0;
    const is = v => T[p].t === 'op' && T[p].v === v, isId = v => T[p].t === 'id' && T[p].v === v;
    const eat = v => (is(v) ? (p++, true) : false), eatId = v => (isId(v) ? (p++, true) : false);
    const prev = () => T[Math.max(0, p - 1)].line;
    const need = (v, why) => { if (!eat(v)) fail(why ? prev() : T[p].line, `Expected ${v} ${why || 'here'}, and found ${T[p].t === 'eof' ? T[p].v : '"' + T[p].v + '"'}.`); };
    const semi = () => need(';', 'at the end of this statement');
    const ident = what => { const t = T[p]; if (t.t !== 'id' || key.has(t.v)) fail(t.line, `Expected ${what}, and found ${t.t === 'eof' ? t.v : '"' + t.v + '"'}.`); p++; return t.v; };
    const noType = t => { if (t.t === 'id' && NO_TYPE[lang].includes(t.v)) fail(t.line, rust ? `This prototype compiles i32, usize, references to them and arrays of them. "${t.v}" is not supported yet.` : `This prototype compiles int, pointers to int and arrays of int. "${t.v}" is not supported yet.`); };
    const open = line => { if (T[p].t === 'eof') fail(line, 'This { is never closed.'); };

    // ---- expressions ----
    const LEVELS = rust ? [['||'], ['&&'], ['==', '!=', '<', '>', '<=', '>='], ['|'], ['^'], ['&'], ['<<', '>>'], ['+', '-'], ['*', '/', '%']]
      : [['||'], ['&&'], ['|'], ['^'], ['&'], ['==', '!='], ['<', '>', '<=', '>='], ['<<', '>>'], ['+', '-'], ['*', '/', '%']];
    const ASSIGN = ['=', '+=', '-=', '*=', '/=', '%=', '&=', '|=', '^=', '<<=', '>>='];
    function expr() {
      const l = binary(0), t = T[p];
      if (t.t === 'op' && ASSIGN.includes(t.v)) { p++; return { k: 'assign', op: t.v.slice(0, -1), l, r: expr(), line: t.line }; }
      return l;
    }
    function binary(lv) {
      if (lv === LEVELS.length) return unary();
      let l = binary(lv + 1);
      while (T[p].t === 'op' && LEVELS[lv].includes(T[p].v)) { const t = T[p++]; l = { k: 'bin', op: t.v, l, r: binary(lv + 1), line: t.line }; }
      return l;
    }
    function unary() {
      const t = T[p];
      if (t.t === 'op') {
        if (t.v === '-' || t.v === '!' || t.v === '~') { p++; return { k: 'un', op: t.v, e: unary(), line: t.line }; }
        if (t.v === '*') { p++; return { k: 'deref', e: unary(), line: t.line }; }
        if (t.v === '&') { p++; const mut = rust && eatId('mut'); return { k: 'addr', e: unary(), mut, line: t.line }; }
        if (t.v === '++' || t.v === '--') { if (rust) fail(t.line, 'Rust has no ++ or -- operator. Write i += 1.'); p++; return { k: 'inc', e: unary(), d: t.v === '++' ? 1 : -1, post: false, line: t.line }; }
      }
      let e = primary();
      for (;;) {
        const u = T[p];
        if (eat('[')) { const i = expr(); need(']', 'to close this index'); e = { k: 'idx', a: e, i, line: u.line }; }
        else if (is('++') || is('--')) { if (rust) fail(u.line, 'Rust has no ++ or -- operator. Write i += 1.'); p++; e = { k: 'inc', e, d: u.v === '++' ? 1 : -1, post: true, line: u.line }; }
        else if (rust && eat('.')) { const m = ident('a method name'); need('('); need(')'); if (m !== 'len') fail(u.line, `The only method this prototype knows is len(), on arrays. "${m}" is not supported yet.`); e = { k: 'len', e, line: u.line }; }
        else if (rust && eatId('as')) rType();
        else return e;
      }
    }
    function primary() {
      const t = T[p++];
      if (t.t === 'num') return { k: 'num', v: t.v, line: t.line };
      if (rust && t.t === 'id' && (t.v === 'true' || t.v === 'false')) return { k: 'num', v: t.v === 'true' ? 1 : 0, line: t.line };
      if (t.t === 'id' && !key.has(t.v)) {
        if (!eat('(')) return { k: 'var', name: t.v, line: t.line };
        const args = []; if (!is(')')) do args.push(expr()); while (eat(','));
        need(')', 'to close this call'); return { k: 'call', name: t.v, args, line: t.line };
      }
      if (t.t === 'op' && t.v === '(') { if (!rust && T[p].t === 'id' && ['int', 'void', 'unsigned', 'signed', 'const', ...NO_TYPE.c].includes(T[p].v)) fail(t.line, 'Type casts are not supported in this prototype.'); const e = expr(); need(')', 'to close this bracket'); return e; }
      fail(t.line, t.t === 'eof' ? 'The code ends in the middle of an expression.' : `"${t.v}" does not belong here.`);
    }

    // ---- C ----
    function cBase() { let seen = false, isVoid = false; noType(T[p]); while (T[p].t === 'id' && ['const', 'unsigned', 'signed', 'int', 'void'].includes(T[p].v)) { isVoid = isVoid || T[p].v === 'void'; seen = true; p++; } return seen ? { isVoid } : null; }
    const stars = () => { let n = 0; while (eat('*')) n++; return n; };
    const size = line => { if (T[p].t !== 'num') fail(line, 'An array needs its size written as a number, like int a[4].'); const n = T[p++].v; if (n < 1 || n > 32) fail(line, 'Arrays in this prototype hold 1 to 32 values.'); return n; };
    function cBlock() { const line = prev(), body = []; while (!is('}')) { open(line); body.push(cStmt()); } const end = T[p++].line; return { k: 'block', body, line, end }; }
    function cDecl(line, base) {
      if (base.isVoid) fail(line, 'A variable cannot have type void.');
      const ds = [];
      do {
        const ptr = stars(), name = ident('a variable name'); let n = 0, init = null;
        if (eat('[')) { n = size(line); need(']'); }
        if (eat('=')) { if (n) { need('{', 'to start the list of values'); init = []; if (!is('}')) do init.push(expr()); while (eat(',')); need('}', 'to close the list of values'); if (init.length > n) fail(line, `${name} has ${n} slot${n > 1 ? 's' : ''}, and this list has ${init.length} values.`); } else init = expr(); }
        ds.push({ k: 'decl', name, type: { p: ptr, n }, init, mut: true, line });
      } while (eat(','));
      semi(); return ds.length === 1 ? ds[0] : { k: 'block', body: ds, noscope: true, line };
    }
    function cSimple() { const line = T[p].line, base = cBase(); if (base) return cDecl(line, base); const e = expr(); semi(); return { k: 'expr', e, line }; }
    function cStmt() {
      const t = T[p], line = t.line;
      if (eat('{')) return cBlock();
      if (eat(';')) return { k: 'block', body: [], line };
      if (t.t === 'id') {
        if (NO_STMT[t.v]) fail(line, `This prototype does not compile ${NO_STMT[t.v]} yet.`);
        if (eatId('if')) { need('(', 'after if'); const c = expr(); need(')', 'to close the condition'); const a = cStmt(), b = eatId('else') ? cStmt() : null; return { k: 'if', c, a, b, line }; }
        if (eatId('while')) { need('(', 'after while'); const c = expr(); need(')', 'to close the condition'); return { k: 'while', c, body: cStmt(), line }; }
        if (eatId('for')) { need('(', 'after for'); const init = eat(';') ? null : cSimple(), c = is(';') ? null : expr(); need(';', 'after the loop condition'); const step = is(')') ? null : expr(); need(')', 'to close the for header'); return { k: 'for', init, c, step, body: cStmt(), line }; }
        if (eatId('return')) { const e = is(';') ? null : expr(); semi(); return { k: 'ret', e, line }; }
        if (eatId('break')) { semi(); return { k: 'break', line }; }
        if (eatId('continue')) { semi(); return { k: 'cont', line }; }
      }
      return cSimple();
    }
    function cProgram() {
      const fns = [], globals = [];
      while (T[p].t !== 'eof') {
        const line = T[p].line, base = cBase();
        if (!base) fail(line, `Expected a function or a variable declaration such as int main(void), and found "${T[p].v}".`);
        const ptr = stars(), name = ident('a name');
        if (eat('(')) {
          const params = [];
          if (isId('void') && T[p + 1].v === ')') p++;
          if (!is(')')) do { const pl = T[p].line, b = cBase(); if (!b) fail(pl, `Each parameter needs a type, like int ${T[p].t === 'id' ? T[p].v : 'x'}.`); let pp = stars(); const pn = ident('a parameter name'); if (eat('[')) { if (T[p].t === 'num') p++; need(']'); pp++; } params.push({ name: pn, type: { p: pp, n: 0 }, mut: true }); } while (eat(','));
          need(')', 'to close the parameter list'); need('{', 'to start the function body');
          const body = cBlock(); fns.push({ name, params, ret: { isVoid: base.isVoid && !ptr }, body, line, end: body.end });
        } else {
          let n = 0, vals = [0];
          if (eat('[')) { n = size(line); need(']'); vals = new Array(n).fill(0); }
          const lit = () => { const neg = eat('-'); if (T[p].t !== 'num') fail(line, 'A variable outside every function can only start as a number.'); return (neg ? -1 : 1) * T[p++].v; };
          if (eat('=')) { if (n) { need('{'); let k = 0; if (!is('}')) do { if (k >= n) fail(line, `${name} has ${n} slots, and this list has more values.`); vals[k++] = lit(); } while (eat(',')); need('}'); } else vals = [lit()]; }
          semi(); globals.push({ name, type: { p: ptr, n }, vals, global: true, mut: true });
        }
      }
      return { fns, globals };
    }

    // ---- Rust ----
    function rType() {
      if (eat('&')) { const mut = eatId('mut'), t = rType(); return { p: t.p + 1, n: 0, mref: mut }; }
      if (eat('[')) { rType(); need(';', 'between the element type and the length'); const n = size(T[p].line); need(']'); return { p: 0, n }; }
      const t = T[p++]; noType(t);
      if (t.t === 'id' && /^(i32|u32|usize|isize|bool|i8|u8|i16|u16)$/.test(t.v)) return INT;
      fail(t.line, `Expected a type such as i32 or &mut i32, and found "${t.v}".`);
    }
    function rBlock() {
      need('{', 'to start this block'); const line = prev(), body = [];
      while (!is('}')) { open(line); const s = rStmt(); if (s.tail && !is('}')) fail(s.line, 'Expected ; at the end of this statement.'); body.push(s); }
      const end = T[p++].line; return { k: 'block', body, line, end };
    }
    function rIf() { const line = prev(), c = expr(), a = rBlock(); let b = null; if (eatId('else')) b = eatId('if') ? rIf() : rBlock(); return { k: 'if', c, a, b, line }; }
    function rStmt() {
      const t = T[p], line = t.line;
      if (t.t === 'id') {
        if (NO_STMT[t.v]) fail(line, `This prototype does not compile ${NO_STMT[t.v]} yet.`);
        if (eatId('let')) {
          const mut = eatId('mut'), name = ident('a variable name'); let type = null, init = null;
          if (eat(':')) type = rType();
          if (eat('=')) {
            if (eat('[')) { const first = expr(); if (eat(';')) { const n = size(line); init = { rep: first, n }; } else { init = [first]; while (eat(',')) init.push(expr()); } need(']', 'to close the array'); const n = init.rep ? init.n : init.length; if (type && type.n && type.n !== n) fail(line, `mismatched types: expected an array with ${type.n} elements, found one with ${n} elements.`); type = { p: 0, n }; if (init.rep) init = new Array(n).fill(init.rep); }
            else init = expr();
          }
          semi(); return { k: 'decl', name, type, init, mut, line };
        }
        if (eatId('if')) return rIf();
        if (eatId('while')) { const c = expr(); return { k: 'while', c, body: rBlock(), line }; }
        if (eatId('loop')) return { k: 'while', c: null, body: rBlock(), line };
        if (eatId('for')) { const name = ident('a loop variable'); if (!eatId('in')) fail(line, 'A Rust for loop is written for i in 0..n.'); const lo = expr(), incl = is('..='); if (!eat('..=') && !eat('..')) fail(line, 'This prototype compiles for loops over a range, such as for i in 0..4.'); const hi = expr(); return { k: 'forr', name, lo, hi, incl, body: rBlock(), line }; }
        if (eatId('return')) { const e = is(';') ? null : expr(); semi(); return { k: 'ret', e, line }; }
        if (eatId('break')) { semi(); return { k: 'break', line }; }
        if (eatId('continue')) { semi(); return { k: 'cont', line }; }
      }
      if (is('{')) return rBlock();
      const e = expr();
      if (eat(';')) return { k: 'expr', e, line };
      if (is('}')) return { k: 'ret', e, line, tail: true };
      fail(prev(), 'Expected ; at the end of this statement.');
    }
    function rProgram() {
      const fns = [];
      while (T[p].t !== 'eof') {
        const line = T[p].line;
        if (!eatId('fn')) fail(line, `Expected a function, written fn name() { ... }, and found "${T[p].v}".`);
        const name = ident('a function name'), params = []; need('(', 'after the function name');
        if (!is(')')) do { const mut = eatId('mut'), pn = ident('a parameter name'); need(':', 'between the parameter and its type'); params.push({ name: pn, type: rType(), mut }); } while (eat(','));
        need(')', 'to close the parameter list');
        const ret = { isVoid: !eat('->') }; if (!ret.isVoid) rType();
        const body = rBlock(); fns.push({ name, params, ret, body, line, end: body.end });
      }
      return { fns, globals: [] };
    }
    return rust ? rProgram() : cProgram();
  }

  const words = s => (!s ? 0 : s.k === 'decl' ? (s.type && s.type.n) || 1 : s.k === 'block' ? s.body.reduce((n, x) => n + words(x), 0) : s.k === 'if' ? words(s.a) + words(s.b)
    : s.k === 'while' ? words(s.body) : s.k === 'for' ? words(s.init) + words(s.body) : s.k === 'forr' ? 1 + words(s.body) : 0);
  const hasCall = e => !!e && typeof e === 'object' && (e.k === 'call' || hasCall(e.l) || hasCall(e.r) || hasCall(e.e) || hasCall(e.a) || hasCall(e.i));
  const OP = { '+': 'adds', '-': 'subs', '&': 'ands', '|': 'orrs', '^': 'eors', '<<': 'lsls', '>>': 'asrs' };
  const REL = { '==': ['beq', 'bne'], '!=': ['bne', 'beq'], '<': ['blt', 'bge'], '>=': ['bge', 'blt'], '>': ['bgt', 'ble'], '<=': ['ble', 'bgt'] };

  function generate(prog, lang) {
    const out = [], rust = lang === 'rust', fns = new Map(prog.fns.map(f => [f.name, f])), globals = new Map(prog.globals.map(g => [g.name, g]));
    let labels = 0, panics = 0;
    const L = () => 'L' + (++labels), mark = l => out.push(l + ':');
    const tn = t => (rust ? (t.n ? `[i32; ${t.n}]` : t.p ? (t.mref ? '&mut i32' : '&i32') : 'i32') : t.p ? 'a pointer (int *)' : 'an int');
    if (!fns.has('main')) fail(1, rust ? 'There is no fn main() for the program to start from.' : 'There is no main() function for the program to start from.');
    if (prog.globals.length) { out.push('.data'); prog.globals.forEach(g => out.push(`${g.name}: .word ${g.vals.join(', ')}`)); out.push('.text'); }

    prog.fns.forEach(f => {
      const N = Math.ceil((f.params.length + words(f.body)) / 2) * 8, scopes = [new Map()], vars = [], loops = [], stubs = [];
      let used = 0, loc = -1, retLabel = null;
      const o = s => out.push('  ' + s), at = line => { if (line !== loc) { o('.loc ' + line); loc = line; } };
      const declare = (name, type, mut) => { used += type.n || 1; const v = { name, type, mut, off: N - 4 * used }; scopes[scopes.length - 1].set(name, v); vars.push(v); return v; };
      const find = e => {
        for (let i = scopes.length - 1; i >= 0; i--) if (scopes[i].has(e.name)) return scopes[i].get(e.name);
        if (globals.has(e.name)) return globals.get(e.name);
        fail(e.line, fns.has(e.name) ? `${e.name} is a function. Call it with ${e.name}(...).` : rust ? `cannot find value \`${e.name}\` in this scope. Declare it with let.` : `${e.name} is not declared. Declare it before this line, for example int ${e.name} = 0;`);
      };
      const imm = (dst, v) => o(v >= 0 && v <= 255 ? `movs ${dst}, #${v}` : `ldr ${dst}, =${v > 0xffff ? '0x' + v.toString(16) : v}`);
      // A local variable, or a constant slot of a local array, is reached straight from the frame pointer.
      const direct = e => {
        if (e.k === 'var') { const v = find(e); return v.global ? null : v; }
        if (e.k === 'idx' && e.a.k === 'var' && e.i.k === 'num') { const v = find(e.a); if (!v.global && v.type.n) { if (rust && e.i.v >= v.type.n) fail(e.line, `this operation will panic at runtime: index out of bounds: the length is ${v.type.n} but the index is ${e.i.v}`); return { off: v.off + 4 * e.i.v, type: INT }; } }
        return null;
      };
      // Evaluates e while dst holds a value that is still needed. Returns the register that holds e.
      function second(e, dst, scratch) {
        if (scratch.length && !hasCall(e)) return [scratch[0], gen(e, scratch[0], scratch.slice(1))];
        o(`push {${dst}}`); const t = gen(e, dst, scratch); o(`mov r12, ${dst}`); o(`pop {${dst}}`); return ['r12', t];
      }
      // Leaves the address of e in dst and returns the type stored at that address.
      function addr(e, dst, scratch) {
        if (e.k === 'var') { const v = find(e); if (v.global) o(`ldr ${dst}, =${v.name}`); else o(v.off ? `adds ${dst}, r7, #${v.off}` : `mov ${dst}, r7`); return v.type; }
        if (e.k === 'deref') { const t = gen(e.e, dst, scratch); if (!t.p) fail(e.line, rust ? 'type `i32` cannot be dereferenced. Only a reference can follow *.' : `${e.e.k === 'var' ? e.e.name : 'This value'} is an int, not a pointer, so there is no address for * to follow.`); return { p: t.p - 1, n: 0, mref: t.mref }; }
        if (e.k === 'idx') {
          const base = e.a.k === 'var' ? find(e.a) : null, arr = base && base.type.n;
          if (arr) addr(e.a, dst, scratch); else if (!gen(e.a, dst, scratch).p) fail(e.line, `${e.a.k === 'var' ? e.a.name : 'This value'} is not an array or a pointer, so it cannot be indexed.`);
          if (e.i.k === 'num' && !(rust && arr)) { if (e.i.v) o(`adds ${dst}, ${dst}, #${4 * e.i.v}`); return INT; }
          const [s] = second(e.i, dst, scratch);
          if (rust && arr) { const stub = L(), id = ++panics; o(`cmp ${s}, #${arr}`); o(`bcs ${stub}`); stubs.push([stub, id, e.line, `index out of bounds: the len is ${arr} but the index is {${s}}`]); }
          o(`lsls ${s}, ${s}, #2`); o(`adds ${dst}, ${dst}, ${s}`); return INT;
        }
        fail(e.line, 'This is not something that has an address.');
      }
      const canWrite = lv => {
        if (!rust) return;
        const v = lv.k === 'var' ? find(lv) : lv.k === 'idx' && lv.a.k === 'var' ? find(lv.a) : lv.k === 'deref' && lv.e.k === 'var' ? find(lv.e) : null;
        if (!v) return;
        if (lv.k === 'var' && !v.mut) fail(lv.line, `cannot assign twice to immutable variable \`${v.name}\`. Declare it with \`let mut ${v.name}\`.`);
        if (lv.k === 'idx' && (v.type.n ? !v.mut : !v.type.mref)) fail(lv.line, `cannot assign to \`${v.name}[_]\`, as \`${v.name}\` is not declared as mutable. Declare it with \`let mut ${v.name}\`.`);
        if (lv.k === 'deref' && v.type.p && !v.type.mref) fail(lv.line, `cannot assign to \`*${v.name}\`, which is behind a \`&\` reference. Take \`&mut\` to write through it.`);
      };
      function store(lv, src, scratch, line) {
        if (!['var', 'idx', 'deref'].includes(lv.k)) fail(line, 'The left side of = must be a variable, an array element, or *pointer.');
        canWrite(lv);
        const d = direct(lv);
        if (d) { if (d.type.n) fail(line, 'An array cannot be assigned as a whole. Assign its elements one at a time.'); o(`str ${src}, [r7, #${d.off}]`); }
        else if (scratch.length && !hasCall(lv)) { addr(lv, scratch[0], scratch.slice(1)); o(`str ${src}, [${scratch[0]}]`); }
        else { o(`push {${src}}`); addr(lv, src, scratch); o(`mov r12, ${src}`); o(`pop {${src}}`); o(`str ${src}, [r12]`); }
      }
      function bool(e, dst, scratch) { const no = L(), end = L(); jump(e, no, false, dst, scratch); o(`movs ${dst}, #1`); o(`b ${end}`); mark(no); o(`movs ${dst}, #0`); mark(end); return INT; }
      // Leaves the value of e in dst and returns its type.
      function gen(e, dst, scratch) {
        switch (e.k) {
          case 'num': imm(dst, e.v); return INT;
          case 'var': case 'idx': case 'deref': {
            const d = direct(e);
            if (d && !d.type.n) { o(`ldr ${dst}, [r7, #${d.off}]`); return d.type; }
            const t = addr(e, dst, scratch);
            if (t.n) return { p: 1, n: 0, mref: true }; // an array used as a value is the address of its first element
            o(`ldr ${dst}, [${dst}]`); return t;
          }
          case 'addr': {
            if (rust && e.mut && e.e.k === 'var' && !find(e.e).mut) fail(e.line, `cannot borrow \`${e.e.name}\` as mutable, as it is not declared as mutable. Declare it with \`let mut ${e.e.name}\`.`);
            const t = addr(e.e, dst, scratch); return { p: (t.n ? 0 : t.p) + 1, n: 0, mref: rust ? e.mut : true };
          }
          case 'len': { const v = e.e.k === 'var' && find(e.e); if (!v || !v.type.n) fail(e.line, 'len() works on arrays.'); imm(dst, v.type.n); return INT; }
          case 'un': if (e.op === '!') return bool(e, dst, scratch); if (e.op === '-' && e.e.k === 'num') { imm(dst, -e.e.v); return INT; } gen(e.e, dst, scratch); o(`${e.op === '-' ? 'negs' : 'mvns'} ${dst}, ${dst}`); return INT;
          case 'bin': {
            if (REL[e.op] || e.op === '&&' || e.op === '||') return bool(e, dst, scratch);
            if (e.op === '/' || e.op === '%') fail(e.line, DIV);
            const lt = gen(e.l, dst, scratch), scale = lt.p && (e.op === '+' || e.op === '-');
            if (e.r.k === 'num' && e.r.v * (scale ? 4 : 1) <= 255 && e.op !== '*' && OP[e.op] && !'&|^'.includes(e.op)) { o(`${OP[e.op]} ${dst}, ${dst}, #${e.r.v * (scale ? 4 : 1)}`); return scale ? lt : INT; }
            const [s, rt] = second(e.r, dst, scratch);
            if (scale && !rt.p) o(`lsls ${s}, ${s}, #2`);
            o(e.op === '*' ? `muls ${dst}, ${s}` : `${OP[e.op]} ${dst}, ${dst}, ${s}`);
            return scale && !rt.p ? lt : INT;
          }
          case 'assign': {
            if (e.op === '/' || e.op === '%') fail(e.line, DIV);
            const t = gen(e.op ? { k: 'bin', op: e.op, l: e.l, r: e.r, line: e.line } : e.r, dst, scratch); store(e.l, dst, scratch, e.line); return t;
          }
          case 'inc': {
            const t = gen(e.e, dst, scratch), s = scratch[0];
            if (!s) fail(e.line, 'This expression is nested too deeply for the prototype compiler. Split it into two statements.');
            o(`${e.d > 0 ? 'adds' : 'subs'} ${s}, ${dst}, #${t.p ? 4 : 1}`); store(e.e, s, scratch.slice(1), e.line); if (!e.post) o(`mov ${dst}, ${s}`); return t;
          }
          case 'call': return call(e, dst);
        }
        fail(e.line, 'This expression is not supported.');
      }
      function call(e, dst) {
        const g = fns.get(e.name), n = e.args.length;
        if (!g) fail(e.line, LIB(e.name) || (rust ? `cannot find function \`${e.name}\` in this scope.` : `There is no function called ${e.name}.`));
        if (g.params.length !== n) fail(e.line, `${e.name} takes ${g.params.length} argument${g.params.length === 1 ? '' : 's'}, and this call passes ${n}.`);
        if (n > 4) fail(e.line, 'This prototype passes at most four arguments, the number that fit in r0 to r3.');
        if (dst && g.ret.isVoid) fail(e.line, `${e.name} returns nothing, so its result cannot be used as a value.`);
        if (rust) { const lent = e.args.filter(a => a.k === 'addr' && a.mut && a.e.k === 'var').map(a => a.e.name), twice = lent.find((x, i) => lent.indexOf(x) !== i); if (twice) fail(e.line, `cannot borrow \`${twice}\` as mutable more than once at a time.`); }
        const check = (t, i) => {
          const pm = g.params[i], a = e.args[i], want = pm.type.p > 0, got = t.p > 0, nm = a.k === 'var' ? a.name : null;
          if (want && !got && !(a.k === 'num' && a.v === 0 && !rust)) fail(a.line, rust ? `mismatched types: ${e.name} expects \`${tn(pm.type)}\` for ${pm.name}, found \`i32\`.${nm ? ` Lend it with \`${pm.type.mref ? '&mut ' : '&'}${nm}\`.` : ''}` : `${e.name} expects a pointer (int *) for ${pm.name}, and ${nm || 'this argument'} is an int.${nm ? ` Pass its address with &${nm}.` : ''}`);
          if (!want && got) fail(a.line, rust ? `mismatched types: ${e.name} expects \`i32\` for ${pm.name}, found \`${tn(t)}\`.` : `${e.name} expects an int for ${pm.name}, and this argument is an address. Change the parameter to int *${pm.name}, or pass the value.`);
          if (rust && want && pm.type.mref && !t.mref) fail(a.line, `mismatched types: ${e.name} expects \`&mut i32\` for ${pm.name}, found \`&i32\`. Lend it with \`&mut\`.`);
        };
        // Types are checked left to right on a throwaway pass, so the first wrong argument is the one reported.
        const keep = [out.length, labels, panics, stubs.length];
        e.args.forEach((a, i) => check(gen(a, 'r3', ['r2', 'r1']), i));
        out.length = keep[0]; labels = keep[1]; panics = keep[2]; stubs.length = keep[3];
        if (e.args.some(hasCall)) { e.args.forEach(a => { gen(a, 'r3', ['r2', 'r1']); o('push {r3}'); }); for (let i = n - 1; i >= 0; i--) o(`pop {r${i}}`); }
        else for (let i = n - 1; i >= 0; i--) gen(e.args[i], 'r' + i, Array.from({ length: i }, (_, k) => 'r' + (i - 1 - k)));
        o(`bl ${e.name}`); if (dst && dst !== 'r0') o(`mov ${dst}, r0`);
        return INT;
      }
      // Branches to label when the truth of e equals `when`, and falls through otherwise.
      function jump(e, label, when, dst = 'r3', scratch = ['r2', 'r1']) {
        if (e.k === 'bin' && REL[e.op]) {
          gen(e.l, dst, scratch);
          if (e.r.k === 'num' && e.r.v <= 255) o(`cmp ${dst}, #${e.r.v}`); else o(`cmp ${dst}, ${second(e.r, dst, scratch)[0]}`);
          o(`${REL[e.op][when ? 0 : 1]} ${label}`);
        } else if (e.k === 'bin' && (e.op === '&&' || e.op === '||')) {
          if ((e.op === '&&') !== when) { jump(e.l, label, when, dst, scratch); jump(e.r, label, when, dst, scratch); }
          else { const skip = L(); jump(e.l, skip, !when, dst, scratch); jump(e.r, label, when, dst, scratch); mark(skip); }
        } else if (e.k === 'un' && e.op === '!') jump(e.e, label, !when, dst, scratch);
        else { gen(e, dst, scratch); o(`cmp ${dst}, #0`); o(`${when ? 'bne' : 'beq'} ${label}`); }
      }
      function loop(s, cond, step) {
        const top = L(), end = L(), rec = { brk: end, cont: L(), used: false };
        mark(top); loc = -1; at(s.line); if (cond) jump(cond, end, false);
        loops.push(rec); stmt(s.body); loops.pop();
        if (rec.used) mark(rec.cont);
        at(s.line); if (step) step(); o(`b ${top}`); mark(end);
      }
      function stmt(s, last) {
        at(s.line);
        switch (s.k) {
          case 'block': if (!s.noscope) scopes.push(new Map()); s.body.forEach((x, i) => stmt(x, last && i === s.body.length - 1)); if (!s.noscope) scopes.pop(); break;
          case 'decl': {
            const list = Array.isArray(s.init), t = s.init && !list ? gen(s.init, 'r3', ['r2', 'r1']) : null; // the value is computed before the name exists
            const v = declare(s.name, s.type || (t ? { p: t.p, n: 0, mref: t.mref } : INT), s.mut);
            if (list) { let prevNum = null; for (let i = 0; i < v.type.n; i++) { const x = s.init[i] || { k: 'num', v: 0 }; if (!(x.k === 'num' && x.v === prevNum)) gen(x, 'r3', ['r2', 'r1']); prevNum = x.k === 'num' ? x.v : null; o(`str r3, [r7, #${v.off + 4 * i}]`); } }
            else if (t) o(`str r3, [r7, #${v.off}]`);
            break;
          }
          case 'expr': if (s.e.k === 'call') call(s.e, null); else gen(s.e, 'r3', ['r2', 'r1']); break;
          case 'if': { const no = L(); jump(s.c, no, false); stmt(s.a); if (s.b) { const end = L(); o(`b ${end}`); mark(no); stmt(s.b); mark(end); } else mark(no); loc = -1; break; }
          case 'while': loop(s, s.c); break;
          case 'for': scopes.push(new Map()); if (s.init) stmt(s.init); loop(s, s.c, s.step && (() => gen(s.step, 'r3', ['r2', 'r1']))); scopes.pop(); break;
          case 'forr': {
            if (!['num', 'var', 'len'].includes(s.hi.k)) fail(s.line, 'In this prototype the end of a range must be a number, a variable, or a.len().');
            scopes.push(new Map()); gen(s.lo, 'r3', ['r2', 'r1']); const v = declare(s.name, INT, false); o(`str r3, [r7, #${v.off}]`);
            const i = { k: 'var', name: s.name, line: s.line };
            loop(s, { k: 'bin', op: s.incl ? '<=' : '<', l: i, r: s.hi, line: s.line }, () => { o(`ldr r3, [r7, #${v.off}]`); o('adds r3, r3, #1'); o(`str r3, [r7, #${v.off}]`); });
            scopes.pop(); break;
          }
          case 'ret':
            if (s.e) { if (f.ret.isVoid) fail(s.line, rust ? `mismatched types: ${f.name} has no return type, so it cannot return a value. Add -> i32 to its signature, or end the line with ;` : `${f.name} is declared void, so it cannot return a value.`); gen(s.e, 'r0', ['r3', 'r2']); }
            if (!last) { retLabel = retLabel || L(); o(`b ${retLabel}`); }
            break;
          case 'break': case 'cont': { const l = loops[loops.length - 1]; if (!l) fail(s.line, `${s.k === 'break' ? 'break' : 'continue'} only works inside a loop.`); if (s.k === 'cont') l.used = true; o(`b ${s.k === 'break' ? l.brk : l.cont}`); }
        }
      }
      mark(f.name); at(f.line); o('push {r7, lr}'); if (N) o(`sub sp, #${N}`); o('add r7, sp, #0');
      if (f.params.length > 4) fail(f.line, 'This prototype passes at most four parameters, the number that fit in r0 to r3.');
      f.params.forEach((pm, i) => o(`str r${i}, [r7, #${declare(pm.name, pm.type, pm.mut).off}]`));
      f.body.body.forEach((s, i) => stmt(s, i === f.body.body.length - 1));
      if (retLabel) mark(retLabel);
      loc = -1; at(f.end); o('mov sp, r7'); if (N) o(`add sp, #${N}`); o('pop {r7, pc}');
      stubs.forEach(([lab, id, line, msg]) => { mark(lab); at(line); o(`udf #${id}`); out.push(`.panic ${id} ${msg}`); });
      vars.forEach(v => { if (v.type.n) for (let i = 0; i < v.type.n; i++) o(`.var ${v.name}[${i}] ${f.name} ${v.off + 4 * i}`); else o(`.var ${v.name} ${f.name} ${v.off}`); });
    });
    out.push('_start:', '  .loc 0', '  bl main', '  bkpt');
    return out.join('\n') + '\n';
  }

  // compile(source, 'c' | 'rust') -> { asm } or { errors: [{ line, msg }] }, with line counted from 0
  function compile(src, lang) {
    try { return { asm: generate(parse(src, lang), lang), errors: [] }; }
    catch (e) { if (e && e.msg) return { asm: '', errors: [{ line: Math.max(0, (e.line || 1) - 1), msg: e.msg }] }; throw e; }
  }
  const notes = {
    c: ['int, pointers to int, and arrays of int, inside functions or outside them', 'Functions with up to four parameters', 'if, else, while, for, break, continue, return', '+ - * & | ^ ~ << >> and comparisons, && || !, ++ -- and compound assignment', 'Not yet: char and text, structs, division, the heap, printf'],
    rust: ['i32 and usize (both one 32-bit word here), & and &mut references, fixed-size arrays', 'fn, let, let mut, if, else, while, loop, for over a range, return and a final expression', 'An index check before every array access, as Rust compiles it', 'Compile errors for writing to something not declared mut, wrong argument types, and lending one variable as &mut twice in a call', 'Not yet: the full borrow checker, structs, traits, overflow checks, division'],
  };
  const api = { compile, notes, KEY };
  if (typeof module !== 'undefined' && module.exports) module.exports = api; else root.LSCompile = api;
})(typeof window !== 'undefined' ? window : globalThis);

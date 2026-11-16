// Compiles a source file with the prototype compiler, runs it on the prototype machine, prints the result.
const E = require('../src/engine.js'), C = require('../src/compiler.js'), fs = require('fs');
const [file, lang, show] = process.argv.slice(2);
const r = C.compile(fs.readFileSync(file, 'utf8'), lang);
if (r.errors.length) { console.log('COMPILE ERROR line', r.errors[0].line + 1, ':', r.errors[0].msg); process.exit(0); }
if (show) console.log(r.asm);
const p = E.assemble(r.asm); if (p.errors.length) { console.log('ASM ERRORS', p.errors, '\n' + r.asm); process.exit(1); }
const out = E.run(p);
console.log(out.fault ? 'FAULT: ' + out.fault.msg : 'exit ' + (out.exit.code | 0), '| steps', out.steps.length);

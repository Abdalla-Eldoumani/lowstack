// Inlines fonts, styles and scripts into one file so the prototype opens anywhere with no server.
import { readFileSync, writeFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
// fileURLToPath, because URL.pathname is "/C:/..." on Windows and fs cannot open that.
const here = fileURLToPath(new URL('.', import.meta.url)), fdir = process.argv[2] || here + 'fonts/';
const faces = [['IBM Plex Sans', 'ibm-plex-sans', [400, 500, 600]], ['IBM Plex Sans Condensed', 'ibm-plex-sans-condensed', [500, 600]], ['IBM Plex Mono', 'ibm-plex-mono', [400, 500]]];
const fonts = faces.flatMap(([fam, slug, ws]) => ws.map(w => `@font-face{font-family:'${fam}';font-weight:${w};font-display:swap;src:url(data:font/woff2;base64,${readFileSync(`${fdir}${slug}-latin-${w}-normal.woff2`).toString('base64')}) format('woff2')}`)).join('\n');
const js = ['engine.js', 'compiler.js', 'lessons.js', 'ui-core.js', 'ui-lesson.js'].map(f => readFileSync(here + f, 'utf8')).join('\n');
const out = readFileSync(here + 'page.template.html', 'utf8').replace('/*FONTS*/', () => fonts).replace('/*CSS*/', () => readFileSync(here + 'styles.css', 'utf8')).replace('/*JS*/', () => js);
writeFileSync(here + '../index.html', out);
console.log('index.html', (out.length / 1024).toFixed(0) + ' KB');

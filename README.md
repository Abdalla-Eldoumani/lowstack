# Lowstack prototype

The prototype for Lowstack, a team project for CPSC 598 at the University of Calgary (Group 3).

Open `index.html` in a browser. It is one file, with nothing to install and no server.

Lowstack teaches C, Rust, ARM assembly and hardware. Your program runs on a small emulated
microcontroller inside the page. You step through it forward and backward and watch the
registers, memory and pins change.

## What works

- Eight lessons: 1.3 why swap does not swap, 1.4 one write past the end of an array, 1.5 what a
  crash is, 1.6 the return address, 2.2 walking an array in assembly, 3.1 driving a pin on a
  virtual Raspberry Pi Pico, 4.1 borrowing in Rust, 4.2 Rust's bounds check.
- You can edit the code in every lesson. The assembly updates as you type and errors name the line.
- Each lesson asks for a prediction, gives a task and hints, and checks the result against what
  the machine did.
- Sign-up, a course map, assignments, an instructor view, plans and preferences.
- Dark and light themes, keyboard use, high contrast, reduced motion, three text sizes, and layouts
  from phone to desktop.

## What is not real yet

- The compiler and the machine were written for this prototype. They cover what the lessons use:
  `int`, pointers and arrays in C, and `i32`, `usize`, references and fixed arrays in Rust. There
  is no `char`, struct, division, heap or `printf`, and Rust's borrow checks are partial. The
  product is planned to compile with GCC and rustc on a server.
- Accounts, payments and gradebook sync are not connected to anything. The instructor view shows
  sample data. Progress is saved in this browser only.

## Files

| Path | What it is |
| --- | --- |
| `index.html` | The prototype. Open this one. |
| `src/engine.js` | Assembler, machine, and the step log that lets you go backward |
| `src/compiler.js` | C and Rust to assembly |
| `src/lessons.js` | Lesson text, programs, predictions and checks |
| `src/ui-core.js` | Every screen except the lesson workspace |
| `src/ui-lesson.js` | The lesson workspace |
| `src/styles.css` | Styles |
| `src/page.template.html` | Page shell that the build fills in. It is blank if opened directly. |
| `src/fonts/` | The fonts and their licences |
| `src/build.mjs` | Builds `index.html` from the files above |
| `tests/` | Programs and scripts that compare this compiler with gcc and rustc |

To rebuild after a change, run `node src/build.mjs` (Node 18 or later).

## Tests

`tests/compare.sh` compiles each program in `tests/c` with gcc and in `tests/rs` with rustc, then
compiles the same source with `src/compiler.js` and runs it on `src/engine.js`. On November 15,
2026, with gcc 13.3.0 and rustc 1.97.0, all ten C programs and all four Rust programs gave the
same result, including the text of Rust's out-of-bounds panic. `tests/e` holds programs the
compiler must refuse.

## Fonts

Atkinson Hyperlegible Next and Atkinson Hyperlegible Mono, SIL Open Font License 1.1, from the
`@fontsource` packages. Their 0 and O, and their 1, l and I, are easy to tell apart, which matters
when you read addresses. The licence for each family is in `src/fonts/`.

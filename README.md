# Lowstack

You write C or RISC-V assembly. Lowstack runs it, shows what every line does to the machine, and then asks you about your own program.

![A lesson. A wrong prediction about swap is answered with the idea behind it, and a drawing shows the values of x and y being copied into a and b.](docs/lesson.png)

We are four students at the University of Calgary, and this is our project in CPSC 598. It has not been used in a course yet.

## What it does

- **Lessons.** 77 of them in 15 chapters. They begin with the first variable and go on to a game, a thermostat, a hash table, messages on a bad line and the inside of a processor. Most ask for an answer before the program runs.
- **Practice.** 83 kinds of question, with new names and numbers every time, and 44 small programs to write. When an answer is wrong in a way that many people are wrong, Lowstack says which idea is behind it and asks again some days later.
- **Your own code.** Paste a program and run it forwards and backwards. A write past the end of an array, which a normal run would hide, is explained at the step where it happens.
- **Classes.** An instructor sets a task and students hand in. In the lab, a short check asks every student about the program they handed in themselves. The results leave as a file for Brightspace or Canvas.
- **Roadmaps** into eleven fields, from firmware and robots to databases and games, with the skills that employers asked for in 883 job postings from 120 companies, counted on December 23, 2026.

## Try it

The lessons, the practice and the machine are at https://abdalla-eldoumani.github.io/lowstack/. Classes need the server. With Docker:

```bash
docker build -t lowstack .
docker run -p 8080:8080 -v lowstack:/data lowstack serve --local --site /site --listen 0.0.0.0:8080
```

Then open http://localhost:8080. The first build takes a few minutes.

Without Docker you need [Rust](https://rustup.rs) 1.90 or later and [Node.js](https://nodejs.org) 22 or later. On Windows, use Git Bash.

```bash
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.130 --locked
scripts/build-engine.sh
(cd web && npm ci)
scripts/build-site.sh
cargo run --profile server -p lowstack-server -- serve --local --site web/out
```

To see the classes from both sides, make an account as an instructor, and join with a second account in a private window.

While you work on the site, `cd web && npm run dev` is quicker. It has everything except classes.

## How it is put together

| Folder | What is in it |
| --- | --- |
| `engine/` | The C compiler, the assembler, the machine, the checks for memory errors and the questions |
| `engine-wasm/` | The same engine for the browser |
| `course/` | Lessons, practice, small problems and roadmaps as text, and the program that checks them |
| `server/` | Accounts, classes, handing in and lab checks. All of it is in one SQLite file. |
| `web/` | The site, built with Next.js into plain files |
| `load/` | A load test |

Lessons, practice and your own code run in the browser and send nothing anywhere. When a program is handed in, the server runs it again with the same engine, so a grade does not depend on what a browser said.

The questions about a program come from running it, and most of the wrong answers do too. For "a function can change the variables I pass to it", the engine runs the program on a machine where that is true, and what comes out is the answer that somebody with this idea would give. For an idea about a single line, such as what `p + 1` means, it works out only that line again.

## The machine

It is a 32-bit RISC-V machine (RV32IMFD) with 64 KB of memory, eight lights, buttons, a screen of 32 by 32 dots, a clock, a serial port and a sensor. The compiler produces the kind of code that `gcc -O0` does, so that every line of C has its own instructions. The assembler reads what GCC writes for RV32, and a system call can be made as in RARS, Venus or Linux.

It differs from the compiler on your computer in a few ways:

- `long` has 32 bits, and there is no `long long`. There are no files and no threads, and the size of an array has to be a constant.
- `char` is signed, as it is on a PC. GCC for RISC-V makes it unsigned unless it is told otherwise.
- The arguments of a call are worked out from left to right. Where C leaves that open and it makes a difference, there is a note, and no question is asked about the line.
- The library has the functions a first course uses: printing and reading, strings and characters, `malloc` and `free`, `qsort` and `bsearch`, `rand`, `time`, and most of `math.h`.
- Reading a value that was never set, using memory after `free`, or going past the end of an array is an error here. On a real machine it may look as if nothing happened.

## Tests

```bash
cargo test                      # the engine, the course and the server
cargo build --profile server -p lowstack-server && scripts/build-site.sh
cd web
npm run check                   # types and formatting
npx playwright install chromium
npm test                        # every lesson and a whole lab, in a browser, with accessibility checks
```

With `riscv64-unknown-elf-gcc`, picolibc and `qemu-riscv32` installed, `cargo test` also compiles the same programs with GCC, runs them in QEMU and compares what they print. Some of those programs are written by hand and the rest are random. `FUZZ=2000 cargo test --release --test gcc` tries more of them. Without these tools the comparison is skipped.

`scripts/build-engine.sh` refuses to build a course with a mistake in it. Every question in a lesson is answered by the machine, every sample solution has to pass its own checks, and the code a student starts from has to fail them.

## Writing a lesson

A lesson is one file in `course/lessons`. It has a few small programs and a list of steps: something to read, something to predict, something to watch, something to write, and questions about what was written. You never type in the right answer to a question. You say what to ask about, for example `ask = { kind = "prints", line = 8 }`, and the machine works out the answer and the wrong ones.

```bash
cargo run -p lowstack-course -- --show swap     # the questions of one lesson, with every answer
```

The questions in `course/drills` have blanks that are filled in anew every time, and `course/problems` has the small programs to write.

## Putting it on a server

The [compose file](compose.yaml) runs it behind HTTPS on any machine with Docker and a domain name:

```bash
echo DOMAIN=lowstack.example.ca > .env
docker compose up -d --build
```

A line `CONTACT=you@example.ca` in the same file gives visitors an address to write to. Without it the site sends them to the issues of this repository.

The server does not send email. When somebody has forgotten their password, this prints a new one, which they can change after they have signed in:

```bash
docker compose exec lowstack lowstack-server reset-password student@example.ca
```

A site without classes needs no server. `BASE_PATH=/lowstack npx next build` in `web` makes one for a folder such as GitHub Pages gives you.

On one processor core, 60 students a second began to hand in or to take a check, for five minutes. Up to 5,400 were busy at the same time, and 99 of 100 answers came within 57 ms. When far more than that arrive at once, the server turns some away for a moment, and their browsers ask again. `load/` has the test.

// Lesson content is data. Each lesson lists its program, the question the
// student answers before running, and the checks made on machine state.
(function (root) {
  const hex = v => root.LSEngine.hex(v);
  const stopped = r => (r.fault ? 'The program stopped before main could return.' : `main returned ${r.exit ? r.exit.code : 'nothing'}.`);
  const lessons = [
    {
      id: 'swap', track: 'c', num: '1.3', title: 'Why swap() does not swap', minutes: 12, kind: 'c',
      goal: 'See where a function’s parameters live, and why writing to them does not change the caller’s variables.',
      intro: [
        'This program looks like it exchanges a and b. Run it and main still sees a = 1 and b = 2.',
        'The reason is in memory. Each call gets its own block on the stack, called a frame. Parameters are copies stored in the callee’s frame.',
      ],
      src: `void swap(int x, int y) {
    int t = x;
    x = y;
    y = t;
}

int main(void) {
    int a = 1, b = 2;
    swap(a, b);
    return a * 10 + b;
}`,
      fix: `void swap(int *x, int *y) {
    int t = *x;
    *x = *y;
    *y = t;
}

int main(void) {
    int a = 1, b = 2;
    swap(&a, &b);
    return a * 10 + b;
}`,
      predict: {
        beforeLine: 10,
        q: 'swap(a, b) has just returned. What do a and b hold in main’s frame?',
        options: [
          { t: 'a = 2, b = 1', ok: false, mis: 'M1', why: 'This treats x and y as the caller’s own variables. In C, arguments are copied: x and y are new slots in swap’s frame.' },
          { t: 'a = 1, b = 2', ok: true, why: 'Right. swap exchanged its own copies. Step back through line 3 and watch which addresses change.' },
          { t: 'a = 2, b = 2', ok: false, mis: 'M2', why: 'That would happen without the temporary t. Here t keeps the old x, and none of the writes reach main anyway.' },
          { t: 'They are undefined after the call', ok: false, mis: 'M3', why: 'main’s frame stays intact during the call. Only swap’s frame is released when it returns.' },
        ],
      },
      task: 'Change swap so main returns 21. Pass the addresses of a and b, and write through them.',
      hint: ['swap needs to know where a and b live, not what they hold.', 'Use int *x and int *y as parameters, and call swap(&a, &b).', 'Inside swap, *x means “the int at the address stored in x”.'],
      tests: [
        { id: 'ret', label: 'main returns 21', check: (m, r) => r.exit && r.exit.code === 21, fail: (m, r) => `${stopped(r)} 12 means a and b were never exchanged.` },
        { id: 'frame', label: 'swap writes into main’s frame through pointers', check: (m, r, x) => x.callerWrites > 0, fail: () => 'swap made 0 writes to main’s frame. Every write landed in swap’s own frame.' },
        { id: 'sp', label: 'The stack pointer is restored on return', check: (m, r) => r.exit && m.reg[13] === 0x20001000, fail: () => 'sp did not return to where it started.' },
      ],
    },
    {
      id: 'bounds', track: 'c', num: '1.4', title: 'One write past the end', minutes: 10, kind: 'c',
      goal: 'Find a write that lands outside an array, in a program whose answer still looks right.',
      intro: [
        'fill() stores 1, 2, 3, 4 in a and returns their sum. It returns 10, which is correct.',
        'The loop runs once too often. a has slots 0 to 3, and the loop also writes a[4]. C does not check the index, so that write goes to whatever sits next to a in the frame. Which variable that is depends on the compiler. Here you can see it.',
      ],
      src: `int fill(void) {
    int seen = 0;
    int a[4];
    for (int i = 0; i <= 4; i++) {
        a[i] = i + 1;
    }
    seen = a[0] + a[1] + a[2] + a[3];
    return seen;
}

int main(void) {
    return fill();
}`,
      fix: s => s.replace('i <= 4', 'i < 4'),
      predict: {
        beforeLine: 7,
        q: 'The loop has finished. It ran with i = 0 to 4, and a has four slots. Where did a[4] = 5 go?',
        options: [
          { t: 'Nowhere. C drops a write past the end of an array', ok: false, mis: 'M12', why: 'C compiles a[i] into an address calculation and a store, with no check. The store ran.' },
          { t: 'Into seen, the variable next to a in the frame', ok: true, why: 'Right. Select the value of seen in the Stack panel to jump to the store that wrote it.' },
          { t: 'The program would have crashed', ok: false, mis: 'M8', why: 'The address is ordinary stack memory, so the machine accepts the store. Nothing reports it.' },
        ],
      },
      task: 'The first check below already passes. Make the second one pass: keep every write inside a.',
      hint: ['Step back from line 7 and watch the Stack panel on the last pass through line 5.', 'The largest valid index is 3.', 'Change i <= 4 to i < 4.'],
      tests: [
        { id: 'ret', label: 'fill returns 10', check: (m, r) => r.exit && r.exit.code === 10, fail: (m, r) => stopped(r) },
        { id: 'in', label: 'Every array write lands inside a', check: (m, r, x) => r.exit && !x.writes.some(w => w.indexed && !/^a\[/.test(w.name)),
          fail: (m, r, x) => { const w = x.writes.find(v => v.indexed && !/^a\[/.test(v.name)); return w ? `Line ${w.loc} wrote ${w.value} to ${w.name || 'memory outside the frame'} at ${hex(w.addr)}. a has slots 0 to 3, so that write was a[4].` : stopped(r); } },
      ],
    },
    {
      id: 'crash', track: 'c', num: '1.5', title: 'What a crash is', minutes: 6, kind: 'c',
      goal: 'Read a fault as a memory access the machine refused, and find the line that caused it.',
      intro: [
        'p is a pointer that holds address 0. Line 3 asks the machine to store 5 at that address.',
        'There is no RAM at address 0 on this chip, so the store is refused. On a laptop you would see “Segmentation fault” with no line number. Here you can see the instruction and the address.',
      ],
      src: `int main(void) {
    int *p = 0;
    *p = 5;
    return 0;
}`,
      predict: {
        beforeLine: 3,
        q: 'Line 3 is about to run. What happens?',
        options: [
          { t: 'p becomes 5', ok: false, mis: 'M4', why: 'That would be p = 5. The star means “the memory p points at”, so the write goes to address 0.' },
          { t: 'The machine refuses the write and the program stops', ok: true, why: 'Right. Address 0 is not RAM, so the store faults.' },
          { t: 'Nothing, because p points at nothing', ok: false, mis: 'M5', why: 'A null pointer still holds a number, 0, and the processor will try to use it as an address.' },
        ],
      },
      task: 'Step to the fault and read which address the store used.',
      hint: ['Step by instruction, not by line, to see the single store that fails.'],
      tests: [{ id: 'seen', label: 'You reached the fault and saw its address', check: (m, r, x) => x.sawFault, fail: () => 'Step forward until the program stops.' }],
    },
    {
      id: 'ret', track: 'c', num: '1.6', title: 'The return address', minutes: 10, kind: 'c',
      goal: 'See where a function keeps the address it returns to, and what happens when a loop writes over it.',
      intro: [
        'When main calls clear(), the processor saves the address of the next instruction in main. clear() pushes it onto the stack, just above its own variables.',
        'buf has two slots and the loop writes four. Watch the rows named saved r7 and return address in the Stack panel.',
      ],
      src: `void clear(void) {
    int buf[2];
    for (int i = 0; i < 4; i++) {
        buf[i] = 0;
    }
}

int main(void) {
    clear();
    return 7;
}`,
      fix: s => s.replace('i < 4', 'i < 2'),
      predict: {
        beforeLine: 4,
        q: 'buf has two slots and the loop runs four times. What do the last two writes hit?',
        options: [
          { t: 'Nothing. C ignores writes past the end', ok: false, mis: 'M12', why: 'C compiles buf[i] into an address calculation and a store, with no check. All four stores run.' },
          { t: 'The saved r7 and the return address, so clear() cannot get back to main', ok: true, why: 'Right. They sit just above buf. When clear() ends, pop loads 0 into pc, and there is no instruction at address 0.' },
          { t: 'The variable i, so the loop never ends', ok: false, mis: 'M13', why: 'i sits below buf in this frame. Indexes count upward, toward the saved registers.' },
          { t: 'The machine faults on the first write past the end', ok: false, mis: 'M8', why: 'Those addresses are ordinary stack memory, so the stores succeed. The fault comes later, when the function returns.' },
        ],
      },
      task: 'Change the loop so clear() writes only inside buf and main returns 7.',
      hint: ['Step until the row named return address changes, then read the line that did it.', 'buf[2] and buf[3] do not exist. The loop bound sets the largest index.', 'Change i < 4 to i < 2.'],
      tests: [
        { id: 'ret', label: 'main returns 7', check: (m, r) => r.exit && r.exit.code === 7, fail: (m, r) => stopped(r) },
        { id: 'ra', label: 'clear() leaves its return address alone', check: (m, r, x) => !x.writes.some(w => /^(return address|saved)/.test(w.name)),
          fail: (m, r, x) => { const w = x.writes.find(v => /^(return address|saved)/.test(v.name)); return `Line ${w.loc} wrote ${w.value} over the ${w.name} at ${hex(w.addr)}.`; } },
      ],
    },
    {
      id: 'sum', track: 'asm', num: '2.2', title: 'Walking an array with ldr', minutes: 15, kind: 'asm',
      goal: 'Load words from memory in a loop, and learn why a pointer to int moves by 4.',
      intro: [
        'nums holds five 4-byte integers: 1, 2, 3, 4, 5. The loop below should add them and leave 15 in r0.',
        'It runs without an error and returns the wrong number. Step through it and look at what ldr reads on the second pass.',
      ],
      src: `.data
nums: .word 1, 2, 3, 4, 5
.text
_start:
  ldr r1, =nums     @ r1 holds the address of the first number
  movs r0, #0       @ running total
  movs r3, #5       @ how many are left
loop:
  ldr r2, [r1]      @ load the 4 bytes r1 points at
  adds r0, r0, r2
  adds r1, #1       @ move to the next number
  subs r3, #1
  bne loop
  bkpt
`,
      predict: {
        beforeStep: 8,
        q: 'r1 was just increased by 1. The next ldr r2, [r1] reads 4 bytes starting one byte into the array. What lands in r2?',
        options: [
          { t: '2', ok: false, mis: 'M6', why: 'C scales pointer arithmetic for you: p + 1 moves by sizeof(int). Assembly does not. Adding 1 moves one byte.' },
          { t: '0x02000000', ok: true, why: 'Right. The read covers bytes 00 00 00 from the first number and 02 from the second. Little-endian puts the last byte read in the top of the register.' },
          { t: '1', ok: false, mis: 'M7', why: 'r1 did move, so the read starts at a different byte than before.' },
          { t: 'The machine faults', ok: false, mis: 'M8', why: 'The address is still inside RAM. This chip allows the read, which is why the bug is silent.' },
        ],
      },
      task: 'Fix the loop so r0 holds 15 when the program stops.',
      hint: ['How many bytes does one of these numbers take?', 'The pointer has to move by the size of one element.', 'Change adds r1, #1 to adds r1, #4.'],
      fix: s => s.replace('adds r1, #1 ', 'adds r1, #4 '),
      tests: [
        { id: 'r0', label: 'r0 holds 15 at the end', check: (m, r) => r.exit && m.reg[0] === 15, fail: m => `r0 holds ${m.reg[0]} (${hex(m.reg[0])}).` },
        { id: 'ptr', label: 'r1 ends just past the array', check: (m, r) => r.exit && m.reg[1] === 0x20000014, fail: m => `r1 ended at ${hex(m.reg[1])}. Just past five words is 0x20000014.` },
      ],
    },
    {
      id: 'blink', track: 'hw', num: '3.1', title: 'A pin is a bit in a register', minutes: 10, kind: 'asm', board: true,
      goal: 'Turn on an LED by writing to the registers that control the pins.',
      intro: [
        'On the Pico, each pin is controlled by bits in a block of registers called SIO, at address 0xd0000000. The C call gpio_put(2, 1) ends up as one store to that block.',
        'This program drives GP2 high, and the LED stays dark. Run it and read the checklist under the board.',
      ],
      cNote: `gpio_init(2);
gpio_set_dir(2, GPIO_OUT);   // missing below
gpio_put(2, 1);`,
      src: `_start:
  ldr r0, =0xd0000000   @ SIO: the registers that drive the pins
  movs r1, #4           @ bit 2 is GP2  (1 << 2)
  str r1, [r0, #0x14]   @ GPIO_OUT_SET: set the pin high
  bkpt
`,
      predict: {
        beforeStep: 3,
        q: 'The store to GPIO_OUT_SET has run and bit 2 of GPIO_OUT is 1. Is the LED on GP2 lit?',
        options: [
          { t: 'Yes, the pin is high', ok: false, mis: 'M9', why: 'The output value is set, but a pin starts as an input. Until its output-enable bit is set, the chip does not drive it.' },
          { t: 'No, the pin is not an output yet', ok: true, why: 'Right. GPIO_OE bit 2 is still 0, so the pin floats and no current flows.' },
          { t: 'No, the LED is wired backwards', ok: false, mis: 'M10', why: 'The wiring is fine here. The checklist under the board shows which condition is missing.' },
        ],
      },
      task: 'Make GP2 an output so the LED lights. GPIO_OE_SET is at offset 0x24.',
      hint: ['Two registers matter: one says what value to drive, the other says whether to drive at all.', 'Store the same bit mask to offset 0x24 before or after the existing store.', 'Add: str r1, [r0, #0x24]'],
      fix: s => s.replace('  bkpt', '  str r1, [r0, #0x24]   @ GPIO_OE_SET: make GP2 an output\n  bkpt'),
      tests: [
        { id: 'oe', label: 'GP2 is configured as an output', check: m => (m.io.oe & 4) !== 0, fail: () => 'GPIO_OE bit 2 is 0, so the pin is still an input.' },
        { id: 'out', label: 'GP2 is driven high', check: m => (m.io.out & 4) !== 0, fail: () => 'GPIO_OUT bit 2 is 0.' },
      ],
    },
    {
      id: 'borrow', track: 'rs', num: '4.1', title: 'Borrowing is passing an address', minutes: 12, kind: 'rust',
      goal: 'See that a Rust reference is an address in a register, and that the compiler checks who may write through it.',
      intro: [
        'This is lesson 1.3 again, written in Rust. swap exchanges x and y, and main still sees a = 1 and b = 2.',
        'Rust follows the same rule as C here: an i32 argument is a copy. To let swap change a and b, main has to lend them with &mut. Edit the code and read what the compiler says on the way.',
      ],
      src: `fn swap(mut x: i32, mut y: i32) {
    let t = x;
    x = y;
    y = t;
}

fn main() {
    let mut a = 1;
    let mut b = 2;
    swap(a, b);
    let r = a * 10 + b;
}`,
      fix: `fn swap(x: &mut i32, y: &mut i32) {
    let t = *x;
    *x = *y;
    *y = t;
}

fn main() {
    let mut a = 1;
    let mut b = 2;
    swap(&mut a, &mut b);
    let r = a * 10 + b;
}`,
      predict: {
        beforeLine: 2,
        q: 'swap(a, b) has just been called. What does register r0 hold?',
        options: [
          { t: 'The address of a', ok: false, mis: 'M1', why: 'Rust copies an i32 argument, as C does. Only a reference, written &a or &mut a, carries an address.' },
          { t: '1, a copy of the value in a', ok: true, why: 'Right. The first four arguments travel in r0 to r3, and an i32 argument is a copy. swap has no way to reach a.' },
          { t: 'Nothing yet. Arguments are passed on the stack', ok: false, mis: 'M11', why: 'On ARM the first four arguments travel in registers r0 to r3. swap then stores them in its own frame, which is the copy you see on the stack.' },
        ],
      },
      task: 'Change swap to take &mut i32, and lend it a and b, so that r holds 21.',
      hint: ['The parameters need a type that carries an address: x: &mut i32.', 'Inside swap, *x reads or writes the i32 that x points at.', 'At the call, write swap(&mut a, &mut b).'],
      tests: [
        { id: 'r', label: 'r holds 21 when main ends', check: (m, r, x) => r.exit && x.vars.main && x.vars.main.r === 21, fail: (m, r, x) => (x.vars.main && 'r' in x.vars.main ? `r holds ${x.vars.main.r}. 12 means a and b were never exchanged.` : 'main has no variable r, or did not finish.') },
        { id: 'frame', label: 'swap writes into main’s frame through its references', check: (m, r, x) => x.callerWrites > 0, fail: () => 'swap made 0 writes to main’s frame. Every write landed in swap’s own frame.' },
      ],
    },
    {
      id: 'check', track: 'rs', num: '4.2', title: 'The bounds check you can see', minutes: 10, kind: 'rust',
      goal: 'Find the two instructions Rust adds before an array access, and see what they prevent.',
      intro: [
        'This is the loop from lesson 1.4 in Rust. The range 0..=4 includes 4, and a has four slots.',
        'In C the fifth write landed on a neighbouring variable and the program carried on. Look at the compiled assembly for line 5. Before the store there is a cmp and a bcs. Those two instructions are the difference.',
      ],
      src: `fn fill() -> usize {
    let mut seen = 0;
    let mut a = [0; 4];
    for i in 0..=4 {
        a[i] = i + 1;
    }
    seen = a[0] + a[1] + a[2] + a[3];
    seen
}

fn main() {
    let total = fill();
}`,
      fix: s => s.replace('0..=4', '0..4'),
      predict: {
        beforeLine: 5,
        q: 'The loop will reach i = 4. What happens at a[i] = i + 1 then?',
        options: [
          { t: 'The write lands on seen, as it did in C', ok: false, mis: 'M14', why: 'The frame is laid out as in C, but Rust compares the index with the length first. The store never runs.' },
          { t: 'The program stops at a check before the store', ok: true, why: 'Right. cmp compares the index with 4, and bcs jumps to a stop when it is 4 or more. Rust calls this a panic.' },
          { t: 'The compiler refuses to build the program', ok: false, mis: 'M15', why: 'The compiler rejects an index only when it can see a fixed number, such as a[4]. Here the index is a variable, so the check runs with the program.' },
        ],
      },
      task: 'Change the range so the loop stays inside a and total holds 10.',
      hint: ['0..=4 means 0, 1, 2, 3, 4. How many slots does a have?', 'Write 0..4, which stops before 4, or 0..a.len(), which follows the array if its size changes.'],
      tests: [
        { id: 'end', label: 'The program runs to the end', check: (m, r) => !!r.exit, fail: (m, r) => (r.fault && r.fault.panic ? `It stopped at Rust’s check: ${r.fault.msg}.` : 'It did not finish.') },
        { id: 'total', label: 'total holds 10 when main ends', check: (m, r, x) => r.exit && x.vars.main && x.vars.main.total === 10, fail: (m, r, x) => (x.vars.main && 'total' in x.vars.main ? `total holds ${x.vars.main.total}.` : 'main did not finish, so total was never written.') },
      ],
    },
  ];

  const tracks = [
    { id: 'c', name: 'C and memory', blurb: 'Variables, pointers, frames and the heap, seen as bytes at addresses.',
      items: [['1.1', 'Variables live at addresses'], ['1.2', 'Pointers are addresses'], ['1.3', '', 'swap'], ['1.4', '', 'bounds'], ['1.5', '', 'crash'], ['1.6', '', 'ret'], ['1.7', 'malloc, free and leaks'], ['1.8', 'Structs and padding']] },
    { id: 'asm', name: 'ARM assembly', blurb: 'Registers, loads and stores, flags, branches and the calling convention.',
      items: [['2.1', 'Registers and mov'], ['2.2', '', 'sum'], ['2.3', 'Flags and branches'], ['2.4', 'Calling a function'], ['2.5', 'From C to assembly, line by line']] },
    { id: 'hw', name: 'Talking to hardware', blurb: 'Pins, timers and interrupts on a virtual Raspberry Pi Pico.',
      items: [['3.1', '', 'blink'], ['3.2', 'Reading a button'], ['3.3', 'Timers and delays'], ['3.4', 'Interrupts'], ['3.5', 'Project: reaction timer']] },
    { id: 'rs', name: 'Rust on the same machine', blurb: 'The same chip and the same stack. See what the Rust compiler adds, and what it refuses.',
      items: [['4.1', '', 'borrow'], ['4.2', '', 'check'], ['4.3', 'Ownership and moves'], ['4.4', 'unsafe and raw pointers']] },
    { id: 'cpu', name: 'How a CPU works', blurb: 'Fetch, decode, execute, and what a clock cycle does.', soon: true,
      items: [['5.1', 'Fetch, decode, execute'], ['5.2', 'The ALU'], ['5.3', 'Pipelines'], ['5.4', 'Caches']] },
  ];

  const misconceptions = {
    M1: 'Arguments are the caller’s variables', M2: 'Assignment order without a temporary', M3: 'A caller’s frame is lost during a call',
    M4: '*p = v changes p itself', M5: 'A null pointer points at nothing', M6: 'Pointer arithmetic scales in assembly',
    M7: 'A register change has no effect on the next load', M8: 'Every bad access faults at once', M9: 'Output value alone drives a pin', M10: 'Wiring is the usual cause',
    M11: 'Arguments always travel on the stack', M12: 'C stops or ignores a write past the end of an array', M13: 'An array’s neighbour is always another variable',
    M14: 'Rust indexes arrays with no check', M15: 'Rust finds every bad index when it compiles',
  };

  root.LSContent = { lessons, tracks, misconceptions };
  if (typeof module !== 'undefined' && module.exports) module.exports = root.LSContent;
})(typeof window !== 'undefined' ? window : globalThis);

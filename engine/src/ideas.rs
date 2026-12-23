//! The wrong ideas people bring to low-level code. Each question computes what a person with one
//! of these ideas would answer, so a wrong answer says which idea is behind it.

use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Idea {
    pub id: &'static str,
    /// The idea, in the words of someone who holds it.
    pub says: &'static str,
    /// What the machine does instead.
    pub truth: &'static str,
}

pub const IDEAS: &[Idea] = &[
    Idea {
        id: "stays-linked",
        says: "After `b = a`, changing `a` changes `b` as well.",
        truth: "`=` copies the value once, at that moment. After that the two variables have nothing to do with each other.",
    },
    Idea {
        id: "all-at-once",
        says: "`a = b; b = a;` swaps the two.",
        truth: "The lines run one after the other. By the time the second one runs, the first has already overwritten what you wanted to keep.",
    },
    Idea {
        id: "arrow-copies-value",
        says: "`p = q` copies the value `q` points to.",
        truth: "It copies the address, so now `p` points where `q` does. To copy the value, write `*p = *q`.",
    },
    Idea {
        id: "by-reference",
        says: "A function can change the variables I pass to it.",
        truth: "C copies the values into new variables. The function changes its copies, and yours stay as they were. To let it change yours, pass their addresses.",
    },
    Idea {
        id: "never-reaches",
        says: "A function can never change its caller's variables.",
        truth: "It cannot when it is given values. When it is given an address, `*` reaches back to the original.",
    },
    Idea {
        id: "moves-pointer",
        says: "`*p = 5` changes `p`.",
        truth: "The star follows the arrow first. The thing `p` points to changes, and `p` keeps pointing at the same place.",
    },
    Idea {
        id: "address-for-value",
        says: "A pointer and the value it points to are the same thing.",
        truth: "The pointer holds an address. The value is what is stored at that address, and you need `*` to get it.",
    },
    Idea {
        id: "value-for-address",
        says: "`&x` and `x` are the same thing.",
        truth: "`&x` is where `x` is kept. `x` is what is kept there.",
    },
    Idea {
        id: "only-what-it-names",
        says: "A line can only change the variable it names.",
        truth: "Right after an array comes another variable. A write past the end goes there, and C lets it.",
    },
    Idea {
        id: "stays-inside",
        says: "Reading an array can only give me what is in the array.",
        truth: "C reads on past the end if you tell it to, and gives you whatever is stored there.",
    },
    Idea {
        id: "grows-in-place",
        says: "`realloc` makes the block I already have bigger.",
        truth: "It may find a bigger place and move everything there. Then the old address is dead, even though your pointer still holds it.",
    },
    Idea {
        id: "mine-after-free",
        says: "After `free`, my pointer still leads to my value.",
        truth: "The next `malloc` may get that block. Then your old pointer leads into somebody else's data.",
    },
    Idea {
        id: "free-clears",
        says: "`free(p)` sets `p` to `NULL`.",
        truth: "`free` gets a copy of the address, so it cannot change `p`. The pointer still holds the old address. Set it to `NULL` yourself.",
    },
    Idea {
        id: "locals-last",
        says: "A function's variables are still there after it returns.",
        truth: "Their memory is given up the moment the function returns, and the next call uses it for something else.",
    },
    Idea {
        id: "starts-over",
        says: "A function that calls itself starts over, like a loop.",
        truth: "The first call is still there, waiting at that line. When the inner call returns, the outer one carries on from where it stopped.",
    },
    Idea {
        id: "one-byte-step",
        says: "`p + 1` is the next address.",
        truth: "`p + 1` is the next element. For an `int` that is 4 bytes further on, because an `int` is 4 bytes wide.",
    },
    Idea {
        id: "counts-from-one",
        says: "`a[1]` is the first element.",
        truth: "The index says how far to go from the start, so the first element is `a[0]`, and `a[1]` is one step further.",
    },
    Idea {
        id: "one-too-many",
        says: "This loop goes round once more, or once less.",
        truth: "Write down the first and the last value of the counter. The condition is tested before every round, and once more when it ends the loop.",
    },
    Idea {
        id: "new-value-first",
        says: "`x++` gives back the new value.",
        truth: "`x++` gives back the old value and adds 1 afterwards. `++x` adds first.",
    },
    Idea {
        id: "keeps-fraction",
        says: "`7 / 2` is 3.5, and where only a whole number fits, it is 4.",
        truth: "Dividing two `int`s throws the fraction away, so `7 / 2` is 3. That happens before the result goes anywhere, even into a `double`. To keep the fraction, make one side a `double`, as in `7 / 2.0`.",
    },
    Idea {
        id: "cast-rounds",
        says: "Turning 2.7 into an `int` gives 3.",
        truth: "Everything after the point is cut off, so `(int)2.7` is 2. To get the nearest whole number, call `round` first.",
    },
    Idea {
        id: "tenth-is-exact",
        says: "A `double` holds 0.1 exactly.",
        truth: "Written in binary, 0.1 never ends, as 1/3 never ends in decimals. A `double` keeps the nearest number it has. So `0.1 + 0.2 == 0.3` is false, and `(int)(19.99 * 100)` is 1998.",
    },
    Idea {
        id: "left-to-right",
        says: "Expressions are worked out from left to right.",
        truth: "Multiplication and division come before addition and subtraction. Parentheses change that.",
    },
    Idea {
        id: "never-wraps",
        says: "A number that is too big still fits.",
        truth: "A `char` has 8 bits, a `short` has 16 and an `unsigned int` has 32. Whatever does not fit is cut off at the top, and the rest is what you get.",
    },
    Idea {
        id: "minus-is-small",
        says: "`-1` is less than any unsigned number.",
        truth: "Compared with an `unsigned int`, `-1` is read as unsigned too, and then it is 4294967295, the largest there is.",
    },
    Idea {
        id: "bits-are-logic",
        says: "`&` and `&&` do the same.",
        truth: "`&&` asks whether both sides are true and gives 0 or 1. `&` works on every bit, so `6 & 3` is 2.",
    },
    Idea {
        id: "hat-is-power",
        says: "`5 ^ 2` is 25.",
        truth: "`^` compares two numbers bit by bit and gives 1 where they differ, so `5 ^ 2` is 7. C has no operator for powers. Write `x * x`, or call `pow` from `math.h`.",
    },
    Idea {
        id: "and-gives-value",
        says: "`a && b` gives back one of its sides.",
        truth: "In C, `a && b` is 1 or 0 and nothing else.",
    },
    Idea {
        id: "digit-is-number",
        says: "`'5'` is 5.",
        truth: "`'5'` is a character, stored as the number 53. Subtract `'0'` to get 5.",
    },
    Idea {
        id: "remainder-is-quotient",
        says: "`17 % 5` is how many times 5 goes into 17.",
        truth: "`%` gives what is left over. `17 % 5` is 2, and `17 / 5` is 3.",
    },
    Idea {
        id: "adds-is-sets",
        says: "`x += 3` makes `x` 3.",
        truth: "`x += 3` adds 3 to what `x` already holds.",
    },
    Idea {
        id: "big-end-first",
        says: "The first byte of a number is the one written first.",
        truth: "This machine stores the lowest byte at the lowest address. `0x12345678` is kept as 78 56 34 12. That is called little-endian, and Intel and ARM machines do the same.",
    },
    Idea {
        id: "no-padding",
        says: "A struct is as big as its members added up.",
        truth: "Each member starts at a multiple of its own size, so there can be unused bytes between them and at the end.",
    },
    Idea {
        id: "one-call-only",
        says: "Only the call that is running exists.",
        truth: "Every call that has not returned is still there, waiting, with its own variables.",
    },
    Idea {
        id: "call-is-a-line",
        says: "After a call, the next line down runs.",
        truth: "The function's own lines run first. The line after the call has to wait for them.",
    },
    Idea {
        id: "equals-asks",
        says: "`if (x = 3)` asks whether `x` is 3.",
        truth: "A single `=` stores. `x` becomes 3, and because 3 is not 0, the test is true every time. To ask, write `==`.",
    },
    Idea {
        id: "between",
        says: "`0 < x < 5` is true when `x` lies between 0 and 5.",
        truth: "`0 < x` is worked out first and gives 0 or 1. That is what gets compared with 5, so the whole thing is always true. Write `0 < x && x < 5`.",
    },
    Idea {
        id: "every-else-runs",
        says: "Every `else if` whose test is true gets its turn.",
        truth: "The tests are tried from the top, and the first one that is true wins. The ones below it are not even looked at.",
    },
    Idea {
        id: "case-stops",
        says: "A `case` ends where the next one begins.",
        truth: "A `case` is only a place to jump to. From there the lines run on, straight into the next `case`, until they come to a `break`.",
    },
    Idea {
        id: "break-is-continue",
        says: "`break` goes on with the next round, and `continue` ends the loop.",
        truth: "It is the other way round. `break` leaves the loop for good. `continue` skips what is left of this round and starts the next one.",
    },
    Idea {
        id: "both-sides-run",
        says: "Both sides of `&&` are always worked out.",
        truth: "When the left side is false, the answer is known already, and C does not even look at the right side. With `||` it stops as soon as the left side is true.",
    },
    Idea {
        id: "bits-come-first",
        says: "`x & 4 == 0` asks whether that bit of `x` is off.",
        truth: "`==` is worked out before `&`, so this means `x & (4 == 0)`, and that is always 0. In the same way, `1 << n + 1` adds first. Put parentheses around the part with the bits.",
    },
    Idea {
        id: "starts-fresh",
        says: "A `static` variable starts over every time its function is called.",
        truth: "It is set once, before the program begins. After that it keeps whatever the last call left in it, just like a variable outside the function.",
    },
    Idea {
        id: "text-compares",
        says: "`==` compares two texts letter by letter.",
        truth: "It compares two addresses, so it asks whether both are kept in the same place. To compare the letters, call `strcmp`. It gives 0 when they are all the same.",
    },
    Idea {
        id: "same-is-one",
        says: "`strcmp` gives 1 when the two texts are the same.",
        truth: "It gives 0, because there is no difference between them. So `if (strcmp(a, b))` runs when they are not the same. Write `if (strcmp(a, b) == 0)`.",
    },
    Idea {
        id: "counts-the-zero",
        says: "`strlen` counts the zero at the end.",
        truth: "It counts the letters in front of the zero. The text still takes up one byte more than that, so an array to hold it has to be `strlen(s) + 1` long.",
    },
    Idea {
        id: "star-plus",
        says: "`*p++` adds one to what `p` points to.",
        truth: "The `++` belongs to `p`. You get the value `p` points to now, and then `p` moves on. To add one to the value, write `(*p)++`.",
    },
    Idea {
        id: "columns-first",
        says: "In `a[2][5]`, the 2 says how far across.",
        truth: "The first number picks the row, and the second one the place in that row. The rows lie behind one another in memory, so `a[2][5]` and `a[5][2]` are far apart.",
    },
    Idea {
        id: "bytes-are-positive",
        says: "A byte is always a number from 0 to 255.",
        truth: "An `unsigned char` is. A plain `char` uses its top bit as a sign here and on a PC, so the byte 0xff is -1. `lb` and `lbu` differ in the same way.",
    },
    Idea {
        id: "load-gives-address",
        says: "`lw` puts the address in the register.",
        truth: "`lw` goes to the address and brings back what is stored there. `la` is the one that gives you the address.",
    },
    Idea {
        id: "la-gives-value",
        says: "`la` puts the value in the register.",
        truth: "`la` gives you the address of the label. To get what is stored there, follow it with `lw`.",
    },
    Idea {
        id: "offset-is-index",
        says: "`4(a0)` is element 4.",
        truth: "The offset is in bytes. With words of 4 bytes, `4(a0)` is element 1.",
    },
    Idea {
        id: "store-is-load",
        says: "`sw t0, 0(a0)` changes `t0`.",
        truth: "`sw` copies from the register to memory, so memory changes. It is the one instruction whose first operand is not the destination.",
    },
    Idea {
        id: "sub-backwards",
        says: "`sub d, a, b` takes `a` away from `b`.",
        truth: "Read it in the order it is written: `d = a - b`.",
    },
    Idea {
        id: "t-survives",
        says: "What I keep in a `t` register is still there after a call.",
        truth: "The `t` and `a` registers belong to everybody, and any function may overwrite them. What you need after a call goes into an `s` register or onto the stack.",
    },
    Idea {
        id: "ret-knows",
        says: "`ret` always finds its way back to the caller.",
        truth: "`ret` jumps to the address in `ra`, whatever that is. Every call overwrites `ra`, so a function that calls another has to save it first.",
    },
    Idea {
        id: "shift-multiplies",
        says: "Shifting left by 3 multiplies by 3.",
        truth: "Every place multiplies by 2, so shifting by 3 multiplies by 8.",
    },
    Idea {
        id: "branch-inverted",
        says: "The branch is taken when its test fails.",
        truth: "`beq` jumps when the two are equal, and `blt` jumps when the first is smaller. When the test fails, the next line runs.",
    },
];

pub fn idea(id: &str) -> Option<&'static Idea> {
    IDEAS.iter().find(|i| i.id == id)
}

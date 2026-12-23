//! Checks a solution. The browser and the server run this same code, so a mark given on the
//! server is the one the student saw.

use crate::findings::{Finding, Level};
use crate::float::show_real;
use crate::isa::FA0;
use crate::lexer::{lex, Tok};
use crate::machine::{Arg, Call, End, Event, Inputs, Limits, Run};
use crate::program::{SCREEN, SCREEN_END, SCREEN_SIDE};
use crate::types::Ty;
use crate::{build_for, Lang, Problem};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Exercise {
    pub lang: Lang,
    pub checks: Vec<Check>,
    /// How to run the student's own program: input to type, buttons to press.
    #[serde(default)]
    pub inputs: Inputs,
    /// Stop a board program after this long. 0 keeps the usual limit.
    #[serde(default)]
    pub millis: u32,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Check {
    /// What passing it means, as the student reads it.
    pub name: String,
    #[serde(flatten)]
    pub test: Test,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Test {
    /// The program prints this.
    Prints {
        #[serde(default)]
        stdin: String,
        text: String,
    },
    /// A function gives this back.
    Returns { call: Call, value: Arg },
    /// A function leaves an argument like this.
    Leaves { call: Call, arg: usize, want: Arg },
    /// Nothing the machine calls an error, in any of the other runs either.
    Clean,
    /// A name, a keyword or a sign such as `+` that has to be there.
    Uses { word: String },
    /// Several of them, with spaces in between, that must not be there.
    Avoids { word: String },
    /// What the LEDs show at these moments, in milliseconds. With `events`, somebody presses other
    /// buttons than in the rest of the checks.
    Leds {
        at: Vec<(u32, u32)>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        events: Option<Vec<Event>>,
    },
    /// What the screen shows at this moment. A row has a hexadecimal digit for every dot, `.` for a
    /// black one, and `?` for one that does not matter. So do dots that are left out.
    Screen {
        ms: u32,
        rows: Vec<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        events: Option<Vec<Event>>,
    },
    /// It gets by with this much work.
    Work {
        #[serde(default)]
        stdin: String,
        #[serde(default)]
        call: Option<Call>,
        #[serde(default)]
        instructions: Option<u64>,
        #[serde(default)]
        misses: Option<u32>,
    },
    /// What the sensor measures stays between two values, from one moment to another.
    Keeps { from: u32, to: u32, low: i32, high: i32 },
    /// The LEDs change no more often than this.
    Switches { most: usize },
    /// All of these calls take the same number of instructions, so a stopwatch learns nothing.
    Even { calls: Vec<Call> },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub passed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<Problem>,
    /// What the compiler finds odd. None of it costs a mark.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub warnings: Vec<Problem>,
    pub results: Vec<Outcome>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Outcome {
    pub name: String,
    pub passed: bool,
    pub detail: String,
    /// Runs the machine exactly as this check did, to step through it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub open: Option<Inputs>,
}

const TEST_LIMITS: Limits =
    Limits { steps: 200_000, instructions: 5_000_000, millis: 60_000, output: 20_000, believes: "", forget: true };

pub fn grade(source: &str, ex: &Exercise) -> Report {
    let given = ex.given();
    let program = match build_for(source, ex.lang, &given) {
        Ok(p) => p,
        Err(e) => return Report { passed: false, problem: Some(e), warnings: vec![], results: vec![] },
    };
    let limits = Limits { millis: if ex.millis > 0 { ex.millis } else { TEST_LIMITS.millis }, ..TEST_LIMITS };
    let mut runs: Vec<(Inputs, Run)> = vec![];
    let go = |runs: &mut Vec<(Inputs, Run)>, inputs: Inputs| -> usize {
        let r = Run::new(program.clone(), Inputs { wait: false, ..inputs.clone() }, limits, false);
        runs.push((inputs, r));
        runs.len() - 1
    };
    let words = words(source, ex.lang);
    let mut results: Vec<Outcome> = vec![];
    let mut clean: Vec<usize> = vec![];
    for c in &ex.checks {
        let (passed, detail, open) = match &c.test {
            Test::Prints { stdin, text } => {
                let i = go(&mut runs, Inputs { stdin: stdin.clone(), ..given.clone() });
                let r = &runs[i].1;
                let got = String::from_utf8_lossy(&r.out).into_owned();
                let (ok, detail) = match stopped(r) {
                    Some(why) => (false, why),
                    None => compare_text(text, &got),
                };
                (ok, detail, Some(i))
            }
            Test::Returns { call, value } => {
                let i = go(&mut runs, Inputs { call: Some(call.clone()), ..given.clone() });
                let r = &runs[i].1;
                let shown = show_call(call);
                let (ok, detail) = match (&r.end, stopped(r)) {
                    (End::Exit { code }, None) => {
                        let got = r.gave_back(*code, value);
                        let (w, g) = (show_arg(value), show_arg(&got));
                        if alike(value, &got) {
                            (true, format!("{shown} gives {w}."))
                        } else {
                            (false, format!("{shown} should give {w}, and gives {g}."))
                        }
                    }
                    (_, why) => (false, format!("{shown}: {}", why.unwrap_or_default())),
                };
                (ok, detail, Some(i))
            }
            Test::Leaves { call, arg, want } => {
                let i = go(&mut runs, Inputs { call: Some(call.clone()), ..given.clone() });
                let r = &runs[i].1;
                let shown = show_call(call);
                let got = r.given(*arg, want);
                let (ok, detail) = match (stopped(r), got) {
                    (Some(why), _) => (false, format!("{shown}: {why}")),
                    (None, Some(got)) => {
                        let (w, g) = (show_arg(want), show_arg(&got));
                        let name = variables(call).get(*arg).cloned().flatten().map(|v| v.0);
                        let bare = |s: &str| s.trim_matches(['{', '}']).to_string();
                        match name {
                            _ if alike(want, &got) => (true, format!("{shown} leaves what it should.")),
                            Some(n) => {
                                let (w, g) = (bare(&w), bare(&g));
                                (false, format!("{shown} should leave {n} at {w}, and leaves it at {g}."))
                            }
                            None => (false, format!("{shown} should leave {w}, and leaves {g}.")),
                        }
                    }
                    (None, None) => (false, "There is no such argument.".into()),
                };
                (ok, detail, Some(i))
            }
            Test::Leds { at, events } => {
                let i = go(&mut runs, pressing(&given, events));
                let r = &runs[i].1;
                let shown = |ms: u32| r.pins.iter().rev().find(|p| p.0 <= ms as u64 * 1000).map_or(0, |p| p.1);
                let miss = at.iter().find(|(ms, v)| shown(*ms) != *v);
                match (stopped(r), miss) {
                    (Some(why), _) => (false, why, Some(i)),
                    (None, Some((ms, v))) => (
                        false,
                        format!(
                            "After {ms} ms the LEDs should be {}, and they are {}.",
                            show_leds(*v),
                            show_leds(shown(*ms))
                        ),
                        Some(i),
                    ),
                    (None, None) => (true, "The LEDs change when they should.".into(), Some(i)),
                }
            }
            Test::Screen { ms, rows, events } => {
                let i = go(&mut runs, pressing(&given, events));
                let r = &runs[i].1;
                let wanted = rows.iter().enumerate().flat_map(|(y, row)| {
                    row.chars()
                        .enumerate()
                        .filter(|(_, c)| *c != '?')
                        .map(move |(x, c)| (x, y, c.to_digit(16).unwrap_or(0)))
                });
                let seen = r.screen_at(*ms);
                let side = SCREEN_SIDE as usize;
                let miss = wanted.map(|(x, y, c)| (x, y, c, seen[y * side + x] as u32 & 15)).find(|d| d.2 != d.3);
                match (stopped(r), miss) {
                    (Some(why), _) => (false, why, Some(i)),
                    (None, Some((x, y, want, got))) => (
                        false,
                        format!(
                            "After {ms} ms the dot at SCREEN[{y}][{x}] should be {want}, which is {}, and it is {got}, which is {}.",
                            COLOURS[want as usize], COLOURS[got as usize]
                        ),
                        Some(i),
                    ),
                    (None, None) => (true, format!("After {ms} ms the picture is right."), Some(i)),
                }
            }
            Test::Work { stdin, call, instructions, misses } => {
                let i = go(&mut runs, Inputs { stdin: stdin.clone(), call: call.clone(), ..given.clone() });
                let r = &runs[i].1;
                let counts = [
                    (instructions.unwrap_or(u64::MAX), r.work.instructions, "instructions"),
                    (misses.map_or(u64::MAX, u64::from), r.work.misses as u64, "trips to memory"),
                ];
                let used: Vec<_> = counts.iter().filter(|c| c.0 != u64::MAX).collect();
                match (stopped(r), used.iter().find(|c| c.1 > c.0)) {
                    (Some(why), _) => (false, why, Some(i)),
                    (None, Some((most, took, what))) => (
                        false,
                        format!("It takes {} {what}, and it should get by with {}.", grouped(*took), grouped(*most)),
                        Some(i),
                    ),
                    (None, None) => {
                        let took: Vec<_> = used.iter().map(|c| format!("{} {}", grouped(c.1), c.2)).collect();
                        (true, format!("It takes {}.", took.join(" and ")), Some(i))
                    }
                }
            }
            Test::Keeps { from, to, low, high } => {
                let i = go(&mut runs, given.clone());
                let r = &runs[i].1;
                // Every value that held at some moment in between, and the one it came in with.
                let first = r.levels.iter().rposition(|l| l.0 <= *from).unwrap_or(0);
                let out = r.levels[first.min(r.levels.len())..]
                    .iter()
                    .take_while(|l| l.0 <= *to)
                    .find(|l| !(*low..=*high).contains(&l.1));
                match (stopped(r), out) {
                    (Some(why), _) => (false, why, Some(i)),
                    (None, Some((ms, v))) => (
                        false,
                        format!(
                            "After {} ms the sensor is at {v}, and it should be between {low} and {high}.",
                            ms.max(from)
                        ),
                        Some(i),
                    ),
                    (None, None) => (true, format!("It stays between {low} and {high}."), Some(i)),
                }
            }
            Test::Switches { most } => {
                let i = go(&mut runs, given.clone());
                let r = &runs[i].1;
                let n = r.pins.len();
                let detail = match stopped(r) {
                    Some(why) => why,
                    None => format!("The lights change {n} times, and {most} should be enough."),
                };
                (n <= *most && stopped(r).is_none(), detail, Some(i))
            }
            Test::Uses { word } => (
                words.contains(word),
                if words.contains(word) { String::new() } else { format!("Your code does not use {word}.") },
                None,
            ),
            Test::Avoids { word } => {
                let found = word.split(' ').find(|w| words.iter().any(|x| x == w));
                (found.is_none(), found.map(|w| format!("Your code uses {w}.")).unwrap_or_default(), None)
            }
            Test::Even { calls } => {
                let took: Vec<_> = calls
                    .iter()
                    .map(|call| go(&mut runs, Inputs { call: Some(call.clone()), ..given.clone() }))
                    .collect();
                let n = |i: usize| runs[took[i]].1.work.instructions;
                let hung = took.iter().find_map(|i| Some((*i, stopped(&runs[*i].1)?)));
                let other = (1..took.len()).find(|i| n(*i) != n(0));
                match (hung, other) {
                    (Some((i, why)), _) => (false, why, Some(i)),
                    (None, Some(i)) => (
                        false,
                        format!(
                            "{} takes {} instructions, and {} takes {}.",
                            show_call(&calls[0]),
                            grouped(n(0)),
                            show_call(&calls[i]),
                            grouped(n(i))
                        ),
                        Some(took[i]),
                    ),
                    (None, None) => {
                        (true, format!("Each of them takes {} instructions.", grouped(n(0))), took.last().copied())
                    }
                }
            }
            Test::Clean => {
                clean.push(results.len());
                (true, String::new(), None)
            }
        };
        results.push(Outcome { name: c.name.clone(), passed, detail, open: open.map(|i| runs[i].0.clone()) });
    }
    if !clean.is_empty() {
        if runs.is_empty() {
            go(&mut runs, given.clone());
        }
        let worst = runs.iter().find_map(|(i, r)| r.findings.iter().find(|f| f.level != Level::Note).map(|f| (i, f)));
        for i in clean {
            if let Some((inputs, f)) = worst {
                results[i].passed = false;
                results[i].detail = say(f);
                results[i].open = Some(inputs.clone());
            } else {
                results[i].detail = "The machine found nothing wrong.".into();
            }
        }
    }
    let warnings = program.warnings.clone();
    Report { passed: results.iter().all(|r| r.passed), problem: None, warnings, results }
}

fn pressing(given: &Inputs, events: &Option<Vec<Event>>) -> Inputs {
    let mut inputs = given.clone();
    inputs.events = events.clone().unwrap_or(inputs.events);
    inputs
}

impl Exercise {
    /// What a run of the program is given outside of the checks, and what the questions are about.
    /// A program that is only functions gets the first call from the checks.
    pub fn given(&self) -> Inputs {
        Inputs { trial: self.inputs.trial.clone().or_else(|| self.first_call()), ..self.inputs.clone() }
    }

    /// The first call the checks make: what to run when the program has no main.
    pub fn first_call(&self) -> Option<Call> {
        self.checks.iter().find_map(|c| match &c.test {
            Test::Returns { call, .. } | Test::Leaves { call, .. } | Test::Work { call: Some(call), .. } => {
                Some(call.clone())
            }
            Test::Even { calls } => calls.first().cloned(),
            _ => None,
        })
    }
}

/// The colours of the screen. The number is four bits: 1 for blue, 2 for green, 4 for red, 8 for bright.
const COLOURS: [&str; 16] = [
    "black",
    "blue",
    "green",
    "cyan",
    "red",
    "purple",
    "brown",
    "light gray",
    "dark gray",
    "bright blue",
    "bright green",
    "bright cyan",
    "bright red",
    "pink",
    "yellow",
    "white",
];

/// 12345 as 12,345.
fn grouped(n: u64) -> String {
    let s = n.to_string();
    let parts: Vec<&str> = s.as_bytes().rchunks(3).rev().map(|c| std::str::from_utf8(c).expect("digits")).collect();
    parts.join(",")
}

impl Run {
    /// Every dot of the screen as it is after so many milliseconds.
    pub fn screen_at(&self, ms: u32) -> Vec<u8> {
        let mut dots = vec![0; (SCREEN_END - SCREEN) as usize];
        self.dots.iter().take_while(|d| d.0 <= ms as u64 * 1000).for_each(|d| dots[d.1 as usize] = d.2);
        dots
    }

    /// An array or text argument as the call left it, read the way `like` is written.
    fn given(&self, arg: usize, like: &Arg) -> Option<Arg> {
        let lists = |a: &&Arg| !matches!(a, Arg::Int(_) | Arg::Real(_));
        let args = &self.inputs.call.as_ref()?.args;
        let b = self.blocks.get(args.iter().take(arg).filter(lists).count()).filter(|_| args.get(arg).is_some())?;
        Some(match like {
            Arg::Text(_) => Arg::Text(
                (0..b.size)
                    .map(|k| self.peek(b.start + k, 1) as u8)
                    .take_while(|c| *c != 0)
                    .map(|c| c as char)
                    .collect(),
            ),
            _ => {
                let ty = self.element(arg, like);
                let n = ty.size(&[]);
                let at = (0..b.size / n).map(|k| b.start + n * k);
                match ty {
                    Ty::Double => Arg::Reals(at.map(|a| f64::from_bits(self.peek_wide(a))).collect()),
                    Ty::Float => Arg::Reals(at.map(|a| f32::from_bits(self.peek(a, 4))).map(plain).collect()),
                    _ => Arg::Ints(at.map(|a| self.peek(a, n) as i32).collect()),
                }
            }
        })
    }

    /// What the function under test gave back. Numbers with a fraction come in a register of their own.
    fn gave_back(&self, code: i32, like: &Arg) -> Arg {
        let real = self.under_test().map_or(matches!(like, Arg::Real(_)), |t| t.ret.is_real());
        match self.real(FA0) {
            _ if !real => Arg::Int(code),
            (v, true) => Arg::Real(plain(v as f32)),
            (v, false) => Arg::Real(v),
        }
    }
}

fn say(f: &Finding) -> String {
    if f.line > 0 {
        format!("Line {}: {}", f.line, f.message)
    } else {
        f.message.clone()
    }
}

/// A `float` as the shortest number that stands for it, so 0.1f is 0.1.
fn plain(v: f32) -> f64 {
    v.to_string().parse().unwrap_or(v as f64)
}

/// Whether an answer is the wanted one. The order in which numbers with a fraction are added changes
/// their last digits, so those need not agree.
fn alike(want: &Arg, got: &Arg) -> bool {
    let (Some(w), Some(g)) = (want.numbers(), got.numbers()) else { return show_arg(want) == show_arg(got) };
    let near = |a: f64, b: f64| a == b || (a - b).abs() <= 1e-6 * a.abs().max(b.abs());
    w.len() == g.len() && w.iter().zip(&g).all(|(a, b)| near(*a, *b))
}

/// Why a run did not reach its end, if it did not.
fn stopped(r: &Run) -> Option<String> {
    match r.end {
        End::Exit { .. } | End::Idle => None,
        End::Time if r.board => None,
        End::Fault | End::Loop => r.findings.last().map(say),
        End::Steps | End::Time => Some("It was still running after 200,000 steps, so it was stopped.".into()),
        End::Output => Some("It printed far more than it should, so it was stopped.".into()),
        End::Input => Some("It asked for more input than there was.".into()),
    }
}

fn compare_text(want: &str, got: &str) -> (bool, String) {
    let lines = |s: &str| s.trim_end().lines().map(|l| l.trim_end().to_string()).collect::<Vec<_>>();
    let (w, g) = (lines(want), lines(got));
    if w == g {
        return (true, "It prints exactly that.".into());
    }
    if got.trim().is_empty() {
        return (
            false,
            format!("It should print {:?}, and it prints nothing.", w.first().cloned().unwrap_or_default()),
        );
    }
    let i = (0..w.len().max(g.len())).find(|i| w.get(*i) != g.get(*i)).unwrap_or(0);
    let detail = match (w.get(i), g.get(i)) {
        (Some(a), Some(b)) if w.len() == 1 && g.len() == 1 => format!("It should print {a:?}, and it prints {b:?}."),
        (Some(a), Some(b)) => format!("Line {} of the output should be {a:?}, and it is {b:?}.", i + 1),
        (Some(a), None) => format!("The output stops too early. Line {} should be {a:?}.", i + 1),
        (None, Some(b)) => format!("There is a line too many in the output: {b:?}."),
        (None, None) => String::new(),
    };
    (false, detail)
}

fn show_arg(a: &Arg) -> String {
    match a {
        Arg::Int(v) => v.to_string(),
        Arg::Real(v) => show_real(*v, false),
        Arg::Ints(v) => format!("{{{}}}", v.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")),
        Arg::Reals(v) => format!("{{{}}}", v.iter().map(|v| show_real(*v, false)).collect::<Vec<_>>().join(", ")),
        Arg::Text(s) => format!("{s:?}"),
    }
}

/// A block of one number is a variable that somebody points to, unless its length comes after it.
fn variables(c: &Call) -> Vec<Option<(char, String)>> {
    let mut names = "xyzuvw".chars();
    let alone = |i: usize| match (&c.args[i], c.args.get(i + 1)) {
        (_, Some(Arg::Int(1))) => None,
        (Arg::Ints(v), _) if v.len() == 1 => Some(v[0].to_string()),
        (Arg::Reals(v), _) if v.len() == 1 => Some(show_real(v[0], false)),
        _ => None,
    };
    (0..c.args.len()).map(|i| alone(i).and_then(|v| Some((names.next()?, v)))).collect()
}

/// The call as a program would write it.
pub fn show_call(c: &Call) -> String {
    let vars = variables(c);
    let args: Vec<String> = c
        .args
        .iter()
        .zip(&vars)
        .map(|(a, v)| v.as_ref().map_or_else(|| show_arg(a), |v| format!("&{}", v.0)))
        .collect();
    let with: Vec<String> = vars.iter().flatten().map(|(n, v)| format!("{n} = {v}")).collect();
    let call = format!("{}({})", c.name, args.join(", "));
    match with.split_last() {
        None => call,
        Some((one, [])) => format!("{call} with {one}"),
        Some((last, rest)) => format!("{call} with {} and {last}", rest.join(", ")),
    }
}

fn show_leds(v: u32) -> String {
    if v == 0 {
        return "all off".into();
    }
    let on: Vec<String> = (0..8).filter(|b| v >> b & 1 == 1).map(|b| b.to_string()).collect();
    format!("on at {}", on.join(", "))
}

/// The names and instructions a program uses, comments and text left out.
fn words(source: &str, lang: Lang) -> Vec<String> {
    match lang {
        Lang::C => lex(source).map_or(vec![], |l| {
            let word = |t: Tok| match t {
                Tok::Ident(w) => Some(w),
                Tok::Punct(p) => Some(p.to_string()),
                _ => None,
            };
            l.tokens.into_iter().filter_map(|t| word(t.tok)).collect()
        }),
        Lang::Asm => source
            .lines()
            .flat_map(|l| {
                l.split('#')
                    .next()
                    .unwrap_or("")
                    .split(|c: char| !c.is_alphanumeric() && c != '_' && c != '.')
                    .map(str::to_string)
            })
            .filter(|w| !w.is_empty())
            .collect(),
    }
}

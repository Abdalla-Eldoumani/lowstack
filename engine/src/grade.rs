//! Checks a solution. The browser and the server run this same code, so a mark given on the
//! server is the one the student saw.

use crate::findings::{Finding, Level};
use crate::lexer::{lex, Tok};
use crate::machine::{Arg, Call, End, Inputs, Limits, Run};
use crate::{build, Lang, Problem};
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
    Returns {
        call: Call,
        value: i32,
    },
    /// A function leaves an argument like this.
    Leaves {
        call: Call,
        arg: usize,
        want: Arg,
    },
    /// Nothing the machine calls an error, in any of the other runs either.
    Clean,
    Uses {
        word: String,
    },
    Avoids {
        word: String,
    },
    /// What the LEDs show at these moments, in milliseconds.
    Leds {
        at: Vec<(u32, u32)>,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Report {
    pub passed: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub problem: Option<Problem>,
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
    Limits { steps: 200_000, instructions: 5_000_000, millis: 60_000, output: 20_000, believes: "" };

pub fn grade(source: &str, ex: &Exercise) -> Report {
    let program = match build(source, ex.lang) {
        Ok(p) => p,
        Err(e) => return Report { passed: false, problem: Some(e), results: vec![] },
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
                let i = go(&mut runs, Inputs { stdin: stdin.clone(), ..ex.inputs.clone() });
                let r = &runs[i].1;
                let got = String::from_utf8_lossy(&r.out).into_owned();
                let (ok, detail) = match stopped(r) {
                    Some(why) => (false, why),
                    None => compare_text(text, &got),
                };
                (ok, detail, Some(i))
            }
            Test::Returns { call, value } => {
                let i = go(&mut runs, Inputs { call: Some(call.clone()), ..ex.inputs.clone() });
                let r = &runs[i].1;
                let shown = show_call(call);
                let (ok, detail) = match (&r.end, stopped(r)) {
                    (End::Exit { code }, None) if code == value => (true, format!("{shown} gives {value}.")),
                    (End::Exit { code }, None) => (false, format!("{shown} should give {value}, and gives {code}.")),
                    (_, why) => (false, format!("{shown}: {}", why.unwrap_or_default())),
                };
                (ok, detail, Some(i))
            }
            Test::Leaves { call, arg, want } => {
                let i = go(&mut runs, Inputs { call: Some(call.clone()), ..ex.inputs.clone() });
                let r = &runs[i].1;
                let shown = show_call(call);
                let got = r.given(*arg, want);
                let (ok, detail) = match (stopped(r), got) {
                    (Some(why), _) => (false, format!("{shown}: {why}")),
                    (None, Some(got)) => {
                        let (w, g) = (show_arg(want), show_arg(&got));
                        let name = variables(call).get(*arg).copied().flatten().map(|v| v.0);
                        let bare = |s: &str| s.trim_matches(['{', '}']).to_string();
                        match name {
                            _ if w == g => (true, format!("{shown} leaves what it should.")),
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
            Test::Leds { at } => {
                let i = go(&mut runs, ex.inputs.clone());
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
            Test::Uses { word } => (
                words.contains(word),
                if words.contains(word) { String::new() } else { format!("Your code does not use {word}.") },
                None,
            ),
            Test::Avoids { word } => (
                !words.contains(word),
                if words.contains(word) { format!("Your code uses {word}.") } else { String::new() },
                None,
            ),
            Test::Clean => {
                clean.push(results.len());
                (true, String::new(), None)
            }
        };
        results.push(Outcome { name: c.name.clone(), passed, detail, open: open.map(|i| runs[i].0.clone()) });
    }
    if !clean.is_empty() {
        if runs.is_empty() {
            go(&mut runs, ex.inputs.clone());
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
    Report { passed: results.iter().all(|r| r.passed), problem: None, results }
}

impl Exercise {
    /// The first call the checks make: what to run when the program has no main.
    pub fn first_call(&self) -> Option<Call> {
        self.checks.iter().find_map(|c| match &c.test {
            Test::Returns { call, .. } | Test::Leaves { call, .. } => Some(call.clone()),
            _ => None,
        })
    }
}

impl Run {
    /// An array or text argument as the call left it, read the way `like` is written.
    fn given(&self, arg: usize, like: &Arg) -> Option<Arg> {
        let b = self.blocks.iter().find(|b| b.given.as_ref().is_some_and(|g| g.ends_with(&format!(" a{arg}"))))?;
        Some(match like {
            Arg::Text(_) => Arg::Text(
                (0..b.size)
                    .map(|k| self.peek(b.start + k, 1) as u8)
                    .take_while(|c| *c != 0)
                    .map(|c| c as char)
                    .collect(),
            ),
            _ => {
                let n = self.element(arg);
                Arg::Ints((0..b.size / n).map(|k| self.peek(b.start + n * k, n) as i32).collect())
            }
        })
    }
}

fn say(f: &Finding) -> String {
    if f.line > 0 {
        format!("Line {}: {}", f.line, f.message)
    } else {
        f.message.clone()
    }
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
        Arg::Ints(v) => format!("{{{}}}", v.iter().map(|v| v.to_string()).collect::<Vec<_>>().join(", ")),
        Arg::Text(s) => format!("{s:?}"),
    }
}

/// A block of one int is a variable that somebody points to, unless its length comes after it.
fn variables(c: &Call) -> Vec<Option<(char, i32)>> {
    let mut names = "xyzuvw".chars();
    let alone = |i: usize| match (&c.args[i], c.args.get(i + 1)) {
        (Arg::Ints(v), next) if v.len() == 1 && !matches!(next, Some(Arg::Int(1))) => Some(v[0]),
        _ => None,
    };
    (0..c.args.len()).map(|i| alone(i).and_then(|v| Some((names.next()?, v)))).collect()
}

/// The call as a program would write it.
pub fn show_call(c: &Call) -> String {
    let vars = variables(c);
    let args: Vec<String> =
        c.args.iter().zip(&vars).map(|(a, v)| v.map_or_else(|| show_arg(a), |(n, _)| format!("&{n}"))).collect();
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
            l.tokens.into_iter().filter_map(|t| if let Tok::Ident(w) = t.tok { Some(w) } else { None }).collect()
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

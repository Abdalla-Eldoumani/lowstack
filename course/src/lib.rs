//! The course as data. Nothing in it is taken on trust: `check` runs every program, works out
//! every answer on the machine, and refuses a lesson whose own solution does not pass.

use lowstack_engine::grade::{grade, Exercise};
use lowstack_engine::ideas::idea;
use lowstack_engine::machine::{Inputs, Limits, Run};
use lowstack_engine::questions::{Ask, Form, Question};
use lowstack_engine::{build_for, Lang};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Clone, Debug, Serialize)]
pub struct Course {
    pub units: Vec<Unit>,
    pub lessons: Vec<Lesson>,
    pub drills: Vec<Drill>,
    pub problems: Vec<Task>,
    pub sectors: Vec<Sector>,
    pub examples: Vec<Example>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Unit {
    pub id: String,
    pub title: String,
    pub intro: String,
    /// Everything else stands on it, so it comes first.
    #[serde(default)]
    pub ground: bool,
    pub lessons: Vec<String>,
}

fn c() -> Lang {
    Lang::C
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub id: String,
    pub title: String,
    pub minutes: u32,
    /// Ends the sentence "After this you can".
    pub can: String,
    /// What the same things are called in textbooks and course outlines.
    pub terms: Vec<String>,
    /// The wrong ideas it takes apart. Whoever is caught by one of them is sent here.
    #[serde(default)]
    pub ideas: Vec<String>,
    #[serde(default)]
    pub after: Vec<String>,
    #[serde(default = "c")]
    pub lang: Lang,
    #[serde(default)]
    pub programs: BTreeMap<String, String>,
    #[serde(rename = "step")]
    pub steps: Vec<Step>,
    /// Where the facts in it come from.
    #[serde(default, rename = "source")]
    pub sources: Vec<Source>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    pub fact: String,
    pub from: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase", deny_unknown_fields)]
pub enum Step {
    Read {
        title: String,
        text: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        program: Option<String>,
        /// Show the machine about to run this line.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        at: Option<Stop>,
        #[serde(default)]
        panel: Panel,
    },
    Predict {
        title: String,
        text: String,
        program: String,
        ask: Ask,
        /// Said after answering, on top of what the machine says.
        #[serde(default)]
        note: String,
        #[serde(default, skip_deserializing, skip_serializing_if = "Option::is_none")]
        question: Option<Box<Question>>,
    },
    Watch {
        title: String,
        text: String,
        program: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        from: Option<Stop>,
        until: Stop,
        notice: String,
        #[serde(default)]
        inputs: Inputs,
        #[serde(default)]
        millis: u32,
        #[serde(default)]
        panel: Panel,
        /// Found out by the machine, so that the page can name the task before the machine is there.
        #[serde(default, skip_deserializing)]
        eye: Eye,
    },
    Write {
        title: String,
        text: String,
        start: String,
        solution: String,
        exercise: Exercise,
        hints: Vec<String>,
        #[serde(default)]
        note: String,
        /// The starting code already passes: the task is to try things.
        #[serde(default)]
        open: bool,
    },
    Own {
        title: String,
        text: String,
        count: usize,
    },
}

/// What to show beside the code and the variables.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Panel {
    #[default]
    None,
    /// The instructions the compiler made of each line.
    Assembly,
    /// Every number switch by switch.
    Bits,
    /// The bytes themselves.
    Bytes,
    /// How much the whole run had to do.
    Work,
}

/// Where to look while a program runs. One that waits is watched by the clock, every other one
/// line by line.
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Eye {
    #[default]
    Lines,
    Lights,
    Screen,
}

impl Eye {
    fn on(run: &Run) -> Self {
        let o = run.overview();
        match (o.board && o.micros > 5000, o.screen) {
            (false, _) => Self::Lines,
            (true, false) => Self::Lights,
            (true, true) => Self::Screen,
        }
    }
}

/// The moment a line is about to run for the `time`th time. Line 0 is the end of the program.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stop {
    pub line: u32,
    #[serde(default = "one")]
    pub time: u32,
}
fn one() -> u32 {
    1
}

/// A small program with blanks. Every filling is checked before it is published.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Drill {
    pub id: String,
    pub topic: String,
    /// The idea it is after.
    pub idea: String,
    #[serde(default = "c")]
    pub lang: Lang,
    pub ask: Ask,
    pub code: String,
    pub fill: BTreeMap<String, Vec<String>>,
}

/// A small thing to write that stands on its own.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Task {
    pub id: String,
    /// The lesson after which you know everything that it takes.
    pub after: String,
    pub topic: String,
    /// 1 is a few lines, 2 takes some thought, 3 takes a good idea.
    pub level: u8,
    pub title: String,
    pub text: String,
    pub start: String,
    pub solution: String,
    pub exercise: Exercise,
    pub hints: Vec<String>,
}

/// A program to load on the page for people's own code.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Example {
    pub name: String,
    pub group: String,
    #[serde(default = "c")]
    pub lang: Lang,
    /// A lesson and one of its programs, such as `lists/three`, if it is not written out here.
    #[serde(default, skip_serializing)]
    pub from: String,
    #[serde(default)]
    pub code: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Examples {
    example: Vec<Example>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sector {
    pub id: String,
    pub title: String,
    pub short: String,
    /// 16 rows of 16 dots in the colours of the board's screen.
    pub picture: Vec<String>,
    pub what: String,
    pub day: Vec<String>,
    pub stages: Vec<Stage>,
    pub asked: Asked,
    pub honest: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stage {
    pub title: String,
    pub why: String,
    #[serde(default)]
    pub lessons: Vec<String>,
    /// Topics this site does not teach yet, and where to learn them.
    #[serde(default)]
    pub elsewhere: Vec<Link>,
    pub build: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Link {
    pub topic: String,
    pub source: String,
    #[serde(default)]
    pub url: String,
}

/// What employers ask for, counted from postings.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Asked {
    pub postings: u32,
    pub companies: u32,
    pub canada: u32,
    pub counted: String,
    /// What the numbers say that a list of them does not.
    pub reading: String,
    pub skills: Vec<(String, u32)>,
    /// The same few for every field, in the same order, so that fields can be compared.
    pub common: Vec<(String, u32)>,
    /// Openings for people without years of experience, as seen on that day.
    pub seen: Vec<Posting>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Posting {
    pub title: String,
    pub company: String,
    pub place: String,
    pub url: String,
}

pub type Trouble = Vec<String>;

fn read_all<T: serde::de::DeserializeOwned>(dir: &Path, trouble: &mut Trouble) -> Vec<T> {
    let mut files: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "toml"))
        .collect();
    files.sort();
    let mut out = vec![];
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap_or_default();
        match toml::from_str(&text) {
            Ok(v) => out.push(v),
            Err(e) => trouble.push(format!("{}: {e}", f.display())),
        }
    }
    out
}

#[derive(Deserialize)]
struct Units {
    unit: Vec<Unit>,
}
#[derive(Deserialize)]
struct Drills {
    #[serde(default)]
    drill: Vec<Drill>,
}

#[derive(Deserialize)]
struct Tasks {
    problem: Vec<Task>,
}

/// One file with a list in it.
fn read_one<T: serde::de::DeserializeOwned>(path: &Path, trouble: &mut Trouble) -> Option<T> {
    std::fs::read_to_string(path)
        .map_err(|e| e.to_string())
        .and_then(|t| toml::from_str(&t).map_err(|e| e.to_string()))
        .map_err(|e| trouble.push(format!("{}: {e}", path.display())))
        .ok()
}

pub fn load(root: &Path) -> (Course, Trouble) {
    let mut trouble = vec![];
    let units = read_one(&root.join("units.toml"), &mut trouble).map_or(vec![], |u: Units| u.unit);
    let examples = read_one(&root.join("examples.toml"), &mut trouble).map_or(vec![], |e: Examples| e.example);
    let lessons: Vec<Lesson> = read_all(&root.join("lessons"), &mut trouble);
    let drills = read_all::<Drills>(&root.join("drills"), &mut trouble).into_iter().flat_map(|d| d.drill).collect();
    let problems =
        read_all::<Tasks>(&root.join("problems"), &mut trouble).into_iter().flat_map(|p| p.problem).collect();
    let sectors = read_all(&root.join("sectors"), &mut trouble);
    (Course { units, lessons, drills, problems, sectors, examples }, trouble)
}

fn trimmed(code: &str) -> String {
    code.trim_start_matches('\n').trim_end().to_string() + "\n"
}

pub fn run(source: &str, lang: Lang, inputs: &Inputs, millis: u32) -> Result<Run, String> {
    let p = build_for(source, lang, inputs)
        .map_err(|e| format!("line {}: {} {}", e.line, e.message, e.hint.unwrap_or_default()))?;
    let limits = Limits { millis: if millis > 0 { millis } else { Limits::default().millis }, ..Limits::default() };
    Ok(Run::new(p, inputs.clone(), limits, true))
}

/// The step at which a stop is reached.
pub fn find(r: &Run, s: Stop) -> Option<usize> {
    if s.line == 0 {
        return Some(r.steps.len() - 1);
    }
    (0..r.steps.len() - 1).filter(|k| r.span_at(*k).line == s.line).nth(s.time as usize - 1)
}

/// A typed answer needs one trap. A list to choose from needs more.
fn traps(q: &Question) -> usize {
    if matches!(q.form, Form::Text | Form::Number) {
        1
    } else {
        2
    }
}

impl Course {
    /// Fills in the questions, and lists everything that is wrong.
    pub fn check(&mut self) -> Trouble {
        let mut t = vec![];
        let ids: Vec<String> = self.lessons.iter().map(|l| l.id.clone()).collect();
        for (i, id) in ids.iter().enumerate() {
            if ids[..i].contains(id) {
                t.push(format!("two lessons are called {id}"));
            }
            let n = self.units.iter().filter(|u| u.lessons.contains(id)).count();
            if n != 1 {
                t.push(format!("{id} is in {n} units"));
            }
        }
        for u in &self.units {
            t.extend(
                u.lessons.iter().filter(|l| !ids.contains(l)).map(|l| format!("unit {}: there is no lesson {l}", u.id)),
            );
        }
        let order: Vec<String> = self.units.iter().flat_map(|u| u.lessons.clone()).collect();
        let place = |id: &String| order.iter().position(|o| o == id);
        let mut taken: BTreeMap<String, String> = BTreeMap::new();
        for l in &mut self.lessons {
            let id = l.id.clone();
            if l.terms.is_empty() {
                t.push(format!("{id}: nobody who searches for a word from a textbook will find it"));
            }
            for i in &l.ideas {
                if idea(i).is_none() {
                    t.push(format!("{id}: there is no idea {i}"));
                }
                if let Some(other) = taken.insert(i.clone(), id.clone()) {
                    t.push(format!("{other} and {id} both take apart {i}"));
                }
            }
            t.extend(
                l.after
                    .iter()
                    .filter(|a| !ids.contains(a) || place(a) >= place(&id))
                    .map(|a| format!("{id}: there is no lesson {a} before it")),
            );
            t.extend(l.check().into_iter().map(|e| format!("{id}: {e}")));
        }
        for (i, p) in self.problems.iter_mut().enumerate() {
            let mut e = settle(&mut p.start, &mut p.solution, &mut p.exercise, &p.hints, false);
            if !ids.contains(&p.after) {
                e.push(format!("there is no lesson {} to come after", p.after));
            }
            t.extend(e.into_iter().map(|e| format!("problem {} (number {}): {e}", p.id, i + 1)));
        }
        let mut names: Vec<_> = self.problems.iter().map(|p| &p.id).collect();
        names.sort();
        t.extend(names.windows(2).filter(|w| w[0] == w[1]).map(|w| format!("two problems are called {}", w[0])));
        for d in &self.drills {
            t.extend(d.check().into_iter().map(|e| format!("drill {}: {e}", d.id)));
        }
        for e in &mut self.examples {
            if let Some((l, p)) = e.from.split_once('/') {
                let lesson = self.lessons.iter().find(|x| x.id == l);
                (e.lang, e.code) =
                    lesson.and_then(|l| Some((l.lang, l.programs.get(p)?.clone()))).unwrap_or((Lang::C, String::new()));
            }
            e.code = trimmed(&e.code);
            match run(&e.code, e.lang, &Inputs::default(), 2000) {
                Err(p) => t.push(format!("example {:?}: {p}", e.name)),
                // Those from the lessons may be there because something is wrong with them.
                Ok(r) if e.from.is_empty() => {
                    t.extend(
                        r.findings.iter().map(|f| format!("example {:?}, line {}: {}", e.name, f.line, f.message)),
                    );
                }
                Ok(_) => {}
            }
        }
        for s in &self.sectors {
            let dot = |c: char| c == '.' || c.is_ascii_hexdigit();
            if s.picture.len() != 16 || !s.picture.iter().all(|r| r.len() == 16 && r.chars().all(dot)) {
                t.push(format!("sector {}: the picture is not 16 by 16 dots", s.id));
            }
            for l in s.stages.iter().flat_map(|g| &g.lessons).filter(|l| !ids.contains(l)) {
                t.push(format!("sector {}: there is no lesson {l}", s.id));
            }
        }
        t
    }
}

/// Tidies something to write, and says what is wrong with it: its own solution has to pass, and
/// what the student starts with must not, unless the task is only to try things.
fn settle(start: &mut String, solution: &mut String, exercise: &mut Exercise, hints: &[String], open: bool) -> Trouble {
    let mut t = vec![];
    (*start, *solution) = (trimmed(start), trimmed(solution));
    exercise.inputs.trial = exercise.first_call();
    let good = grade(solution, exercise);
    if let Some(p) = &good.problem {
        t.push(format!("the solution does not build: line {}: {}", p.line, p.message));
    }
    for r in good.results.iter().filter(|r| !r.passed) {
        t.push(format!("the solution fails {:?}: {}", r.name, r.detail));
    }
    let first = grade(start, exercise);
    if let Some(p) = &first.problem {
        t.push(format!("the starting code does not build: line {}: {}", p.line, p.message));
    }
    if first.passed && !open {
        t.push("the starting code already passes".into());
    }
    if !first.passed && open {
        t.push("the open task's starting code should pass".into());
    }
    if hints.is_empty() && !open {
        t.push("it has no hints".into());
    }
    t
}

impl Lesson {
    fn check(&mut self) -> Trouble {
        let mut t = vec![];
        for code in self.programs.values_mut() {
            *code = trimmed(code);
        }
        let mut last_solution: Option<(String, Lang, Inputs)> = None;
        let programs = self.programs.clone();
        let lang = self.lang;
        let get = |name: &str| programs.get(name).cloned().ok_or(format!("there is no program {name}"));
        for (n, s) in self.steps.iter_mut().enumerate() {
            let n = n + 1;
            let mut say = |e: String| t.push(format!("step {n}: {e}"));
            match s {
                Step::Read { program, at, .. } => {
                    let Some(name) = program else { continue };
                    match get(name).and_then(|c| run(&c, lang, &Inputs::default(), 0)) {
                        Err(e) => say(e),
                        Ok(r) => {
                            if at.is_some_and(|s| find(&r, s).is_none()) {
                                say(format!("line {} is never reached", at.map_or(0, |a| a.line)));
                            }
                        }
                    }
                }
                Step::Predict { program, ask, question, .. } => {
                    match get(program).and_then(|c| run(&c, lang, &Inputs::default(), 0)) {
                        Err(e) => say(e),
                        Ok(mut r) => match r.ask(ask) {
                            None => say(format!("the machine has no {:?} question about line {}", ask.kind, ask.line)),
                            Some(q) => {
                                // A typed answer needs one trap. A list to choose from needs more.
                                let need = if matches!(q.form, Form::Text | Form::Number) { 1 } else { 2 };
                                if q.wrong.len() < need {
                                    say(format!("only {} wrong options for: {}", q.wrong.len(), q.prompt));
                                }
                                *question = Some(Box::new(q));
                            }
                        },
                    }
                }
                Step::Watch { program, from, until, inputs, millis, eye, .. } => {
                    match get(program).and_then(|c| run(&c, lang, inputs, *millis)) {
                        Err(e) => say(e),
                        Ok(r) => {
                            let (a, b) = (from.map_or(Some(0), |f| find(&r, f)), find(&r, *until));
                            match (a, b) {
                                (Some(a), Some(b)) if a < b => {}
                                (a, b) => say(format!("cannot go from {a:?} to {b:?}")),
                            }
                            *eye = Eye::on(&r);
                        }
                    }
                }
                Step::Write { start, solution, exercise, hints, open, .. } => {
                    settle(start, solution, exercise, hints, *open).into_iter().for_each(&mut say);
                    last_solution = Some((solution.clone(), exercise.lang, exercise.inputs.clone()));
                }
                Step::Own { count, .. } => match &last_solution {
                    None => say("there is no program of the student's own before this".into()),
                    Some((c, lang, inputs)) => match run(c, *lang, inputs, 0) {
                        Err(e) => say(e),
                        Ok(mut r) => {
                            let k = (0..4).map(|s| r.quiz(s, *count).len()).min().unwrap_or(0);
                            if k < *count {
                                say(format!("the solution gives only {k} questions"));
                            }
                        }
                    },
                },
            }
        }
        t
    }
}

impl Drill {
    /// Every way to fill the blanks.
    pub fn all(&self) -> Vec<String> {
        let mut out = vec![trimmed(&self.code)];
        for (name, values) in &self.fill {
            let hole = format!("{{{{{name}}}}}");
            out = out.iter().flat_map(|c| values.iter().map(|v| c.replace(&hole, v))).collect();
        }
        out
    }

    fn check(&self) -> Trouble {
        let mut t = vec![];
        if idea(&self.idea).is_none() {
            t.push(format!("there is no idea {}", self.idea));
        }
        let all = self.all();
        let mut hits = 0;
        for code in &all {
            if code.contains("{{") {
                t.push("a blank is never filled".into());
                break;
            }
            match run(code, self.lang, &Inputs::default(), 0).map(|mut r| (r.ask(&self.ask), r)) {
                Err(e) => t.push(e),
                Ok((None, _)) => t.push(format!("no question from:\n{code}")),
                Ok((Some(q), _)) => {
                    hits += q.wrong.iter().any(|w| w.idea.as_deref() == Some(&self.idea)) as usize;
                    if q.wrong.len() < traps(&q) {
                        t.push(format!("too few wrong options from:\n{code}"));
                    }
                }
            }
            if t.len() > 3 {
                break;
            }
        }
        // Now and then the wrong idea happens to give the right answer. Not often.
        if t.is_empty() && hits * 10 < all.len() * 8 {
            t.push(format!("only {hits} of {} fillings can catch {}", all.len(), self.idea));
        }
        t
    }
}

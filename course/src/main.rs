//! `cargo run -p lowstack-course -- web/content` checks the course and writes it as JSON.
//! With `--show lesson` it prints that lesson's questions and answers for a person to read, and
//! with `--notes` whatever the compiler remarks on in the programs of the course.

use lowstack_course::{find, load, run, Lesson, Step, Stop};
use lowstack_engine::build;
use lowstack_engine::machine::Inputs;
use std::path::Path;

/// What a student sees at the end of a watch step.
fn watch(l: &Lesson, program: &str, from: Stop, until: Stop, inputs: &Inputs, millis: u32) {
    let Ok(mut r) = run(&l.programs[program], l.lang, inputs, millis) else { return };
    let a = if from.time == 0 { Some(0) } else { find(&r, from) };
    let (Some(a), Some(b)) = (a, find(&r, until)) else { return };
    let s = r.state(b);
    println!("    steps {a} to {b} of {}, {:?}, {} us", r.steps.len() - 1, r.end, s.micros);
    for f in &s.frames {
        let vars: Vec<String> = f
            .vars
            .iter()
            .map(|v| format!("{}={}@{:x}", v.name, v.cells.first().map_or("", |c| c.value.as_str()), v.addr))
            .collect();
        println!("    {}: {}", f.name, vars.join(" "));
    }
    let marks: Vec<String> = r.pins.iter().map(|(t, v)| format!("{}ms:{v:b}", t / 1000)).collect();
    println!("    leds {}", marks.join(" "));
    println!("    printed {:?}", String::from_utf8_lossy(&r.out[..s.printed as usize]));
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let (mut course, mut trouble) = load(Path::new(env!("CARGO_MANIFEST_DIR")));
    trouble.extend(course.check());
    if let Some(i) = args.iter().position(|a| a == "--show") {
        for l in course.lessons.iter().filter(|l| args.get(i + 1).is_none_or(|a| *a == l.id)) {
            println!("== {} ({})", l.title, l.id);
            for s in &l.steps {
                if let Step::Predict { title, question: Some(q), .. } = s {
                    println!("  {title}\n    {}\n    = {}", q.prompt, q.answer);
                    for w in &q.wrong {
                        println!("    x {}  {}", w.text, w.idea.as_deref().unwrap_or(""));
                    }
                    println!("    {}", q.why);
                }
                if let Step::Watch { title, program, from, until, inputs, millis, .. } = s {
                    println!("  {title}");
                    let start = from.unwrap_or(Stop { line: until.line, time: 0 });
                    watch(l, program, start, *until, inputs, *millis);
                }
            }
        }
    }
    if args.iter().any(|a| a == "--notes") {
        let write = |s: &Step| if let Step::Write { solution, .. } = s { Some(solution.clone()) } else { None };
        let lessons = course.lessons.iter().flat_map(|l| {
            l.programs.values().cloned().chain(l.steps.iter().filter_map(write)).map(|c| (l.id.as_str(), l.lang, c))
        });
        let drills = course.drills.iter().flat_map(|d| d.all().into_iter().map(|c| (d.id.as_str(), d.lang, c)));
        let problems = course.problems.iter().map(|p| (p.id.as_str(), p.exercise.lang, p.solution.clone()));
        for (id, lang, code) in lessons.chain(drills).chain(problems) {
            for w in build(&code, lang).map_or(vec![], |p| p.warnings) {
                println!(
                    "{id}, line {}: {}\n    {}",
                    w.line,
                    w.message,
                    code.lines().nth(w.line as usize - 1).unwrap_or("")
                );
            }
        }
    }
    for t in &trouble {
        eprintln!("{t}");
    }
    let fillings: usize = course.drills.iter().map(|d| d.all().len()).sum();
    eprintln!(
        "{} lessons, {} drills with {fillings} fillings, {} problems to write, {} roadmaps, {} mistake{}",
        course.lessons.len(),
        course.drills.len(),
        course.problems.len(),
        course.sectors.len(),
        trouble.len(),
        if trouble.len() == 1 { "" } else { "s" }
    );
    if !trouble.is_empty() {
        std::process::exit(1);
    }
    if let Some(dir) = args.first().filter(|a| !a.starts_with("--")) {
        std::fs::create_dir_all(dir).expect("a folder to write in");
        let write =
            |name: &str, text: String| std::fs::write(Path::new(dir).join(name), text + "\n").expect("writable");
        write("course.json", serde_json::to_string_pretty(&course).expect("serialises"));
        write("ideas.json", serde_json::to_string_pretty(lowstack_engine::ideas::IDEAS).expect("serialises"));
    }
}

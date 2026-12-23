//! `cargo run -p lowstack-course -- web/content` checks the course and writes it as JSON.
//! With `--show lesson` it prints that lesson's questions and answers for a person to read.

use lowstack_course::{load, Step};
use std::path::Path;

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
            }
        }
    }
    for t in &trouble {
        eprintln!("{t}");
    }
    let fillings: usize = course.drills.iter().map(|d| d.all().len()).sum();
    eprintln!(
        "{} lessons, {} drills with {fillings} fillings, {} roadmaps, {} problems",
        course.lessons.len(),
        course.drills.len(),
        course.sectors.len(),
        trouble.len()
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

//! Runs a C or assembly file and prints what it prints: `cargo run --example run file.c`.

use lowstack_engine::machine::{Inputs, Limits, Run};
use lowstack_engine::{build, Lang};
use std::io::{Read, Write};

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    let mut flag = |f: &str| args.iter().position(|a| a == f).map(|i| args.remove(i)).is_some();
    let (listing, story, quiz, wires) = (flag("-S"), flag("-v"), flag("-q"), flag("-w"));
    let file = args.first().expect("a file to run");
    let source = std::fs::read_to_string(file).expect("the file to be readable");
    let lang = if file.ends_with(".s") { Lang::Asm } else { Lang::C };
    let program = match build(&source, lang) {
        Ok(p) => p,
        Err(e) => {
            eprintln!("{file}:{}:{}: {}\n  {}", e.line, e.col, e.message, e.hint.unwrap_or_default());
            std::process::exit(120);
        }
    };
    for w in &program.warnings {
        eprintln!("warning: line {}: {} {}", w.line, w.message, w.hint.as_deref().unwrap_or(""));
    }
    if listing {
        for l in &program.listing {
            println!("{}{}", if l.label { "" } else { "    " }, l.text);
        }
        return;
    }
    let mut stdin = String::new();
    if args.len() > 1 {
        std::io::stdin().read_to_string(&mut stdin).expect("readable input");
    }
    let mut run = Run::new(program, Inputs { stdin, ..Inputs::default() }, Limits::default(), true);
    if story {
        for k in 0..run.steps.len() {
            let s = run.state(k);
            if k > 0 {
                println!("      {}", s.story);
            }
            let text = source.lines().nth((s.line as usize).wrapping_sub(1)).unwrap_or("").trim();
            println!("{k:4} {:3} | {text}", s.line);
        }
    }
    if wires {
        for l in run.lanes(0, 200) {
            println!("{} {} in {:?}, steps {} to {}", l.id, l.name, l.func, l.from, l.to);
            for c in &l.changes {
                println!("    {:3} {} {:?} {:?}", c.0, if c.2 { &c.1 } else { "?" }, c.3, c.4);
            }
        }
        return;
    }
    if quiz {
        for q in run.quiz(7, 12) {
            println!("[{:?}] {}\n    = {}", q.kind, q.prompt, q.answer);
            for w in &q.wrong {
                println!("    x {}  {}", w.text, w.idea.as_deref().unwrap_or(""));
            }
            println!("    {}", q.why);
        }
        return;
    }
    std::io::stdout().write_all(&run.out).expect("writable output");
    for f in &run.findings {
        eprintln!("line {}: {} {}", f.line, f.message, f.detail);
    }
    eprintln!("{:?} after {} steps", run.end, run.steps.len() - 1);
    if let lowstack_engine::machine::End::Exit { code } = run.end {
        std::process::exit(code & 255);
    }
}

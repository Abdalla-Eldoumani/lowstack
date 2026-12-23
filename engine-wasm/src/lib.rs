//! The engine as the browser sees it. Everything crosses as JSON, which keeps the types in one
//! place: `web/lib/engine.ts`.

use lowstack_engine::grade::{grade as run_checks, Exercise};
use lowstack_engine::ideas::IDEAS;
use lowstack_engine::machine::{End, Inputs, Limits, Run};
use lowstack_engine::questions::{Ask, Question};
use lowstack_engine::view::Overview;
use lowstack_engine::{build_for, Lang};
use serde::Serialize;
use wasm_bindgen::prelude::*;

fn json<T: Serialize + ?Sized>(v: &T) -> String {
    serde_json::to_string(v).expect("engine types serialise")
}

fn read<'a, T: serde::Deserialize<'a>>(s: &'a str) -> Result<T, JsError> {
    serde_json::from_str(s).map_err(|e| JsError::new(&e.to_string()))
}

fn lang(s: &str) -> Lang {
    if s == "asm" {
        Lang::Asm
    } else {
        Lang::C
    }
}

/// A board that is switched on, with somebody at its buttons.
#[wasm_bindgen]
pub struct Live {
    run: Run,
    told: usize,
}

#[wasm_bindgen]
impl Live {
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str, language: &str, inputs: &str) -> Result<Live, JsError> {
        let inputs: Inputs = read(inputs)?;
        let program = build_for(source, lang(language), &inputs).map_err(|p| JsError::new(&p.message))?;
        Ok(Live { run: Run::live(program, inputs), told: 0 })
    }

    /// Goes on until so many microseconds after the start. False once the program has stopped.
    pub fn advance(&mut self, micros: f64, buttons: u32) -> bool {
        self.run.advance(micros as u64, buttons)
    }

    /// How the lights changed since the last time this was asked: microseconds, lights, and so on.
    pub fn pins(&mut self) -> Vec<f64> {
        let news = self.run.pins.iter().skip(self.told).flat_map(|p| [p.0 as f64, p.1 as f64]).collect();
        // The machine compares the next change with the last one, so that one stays.
        let last = self.run.pins.pop();
        self.run.pins.clear();
        self.run.pins.extend(last);
        self.told = self.run.pins.len();
        news
    }

    /// The dots that changed since the last time: dot, colour, and so on.
    pub fn dots(&mut self) -> Vec<u32> {
        std::mem::take(&mut self.run.dots).iter().flat_map(|d| [d.1, d.2 as u32]).collect()
    }

    /// What there is to measure right now, if the program can change it.
    pub fn level(&self) -> Option<i32> {
        self.run.levels.last().map(|l| l.1)
    }

    /// What it printed since the last time.
    pub fn printed(&mut self) -> String {
        String::from_utf8_lossy(&std::mem::take(&mut self.run.out)).into_owned()
    }
}

/// A program that has been run and can be stepped through.
#[wasm_bindgen]
pub struct Machine {
    run: Run,
    /// What a busy board did after its log was full. Its lights need no log.
    whole: Option<Run>,
}

#[wasm_bindgen]
impl Machine {
    /// Builds and runs. If it does not build, the error is the problem as JSON.
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str, language: &str, inputs: &str, millis: u32) -> Result<Machine, JsValue> {
        let inputs: Inputs = if inputs.is_empty() { Inputs::default() } else { read(inputs)? };
        let program = build_for(source, lang(language), &inputs).map_err(|p| JsValue::from_str(&json(&p)))?;
        let limits = Limits { millis: if millis > 0 { millis } else { Limits::default().millis }, ..Limits::default() };
        let run = Run::new(program.clone(), inputs.clone(), limits, true);
        let busy = run.end == End::Steps && run.overview().board && millis > 0;
        let whole = busy.then(|| Run::new(program, inputs, Limits { forget: true, ..limits }, false));
        Ok(Machine { run, whole })
    }

    fn seen(&self) -> &Run {
        self.whole.as_ref().unwrap_or(&self.run)
    }

    pub fn overview(&self) -> String {
        json(&Overview { steps: self.run.steps.len() - 1, ..self.seen().overview() })
    }
    pub fn warnings(&self) -> String {
        json(&self.run.p.warnings)
    }
    pub fn state(&mut self, step: usize) -> String {
        json(&self.run.state(step))
    }
    pub fn lanes(&mut self, from: usize, to: usize) -> String {
        json(&self.run.lanes(from, to))
    }
    pub fn stack_bytes(&mut self, step: usize) -> String {
        json(&self.run.stack_bytes(step))
    }
    /// Every change on the screen: microseconds, dot, colour, and so on.
    pub fn dots(&self) -> Vec<u32> {
        self.seen().dots.iter().flat_map(|d| [d.0 as u32, d.1, d.2 as u32]).collect()
    }
    /// The source line of every step, for finding the next stop without asking for each state.
    pub fn lines(&self) -> Vec<u32> {
        (0..self.run.steps.len()).map(|k| self.run.span_at(k).line).collect()
    }
    /// How many calls deep every step is.
    pub fn depths(&self) -> Vec<u32> {
        self.run.steps.iter().map(|s| self.run.frames.get(s.frame as usize).map_or(0, |f| f.depth)).collect()
    }
    /// The assembly this C became: address, text, source line, and whether it is a label.
    pub fn listing(&self) -> String {
        json(&self.run.p.listing.iter().map(|l| (l.addr, &l.text, l.line, l.label)).collect::<Vec<_>>())
    }
    pub fn ask(&mut self, ask: &str) -> Result<Option<String>, JsError> {
        let ask: Ask = read(ask)?;
        Ok(self.run.ask(&ask).map(|q| json(&q)))
    }
    pub fn quiz(&mut self, seed: u32, count: usize) -> String {
        json(&self.run.quiz(seed as u64, count))
    }
}

#[wasm_bindgen]
pub fn grade(source: &str, exercise: &str) -> Result<String, JsError> {
    let ex: Exercise = read(exercise)?;
    Ok(json(&run_checks(source, &ex)))
}

/// Marks an answer to a question the browser holds. Graded checks are marked on the server.
#[wasm_bindgen]
pub fn mark(question: &str, given: &str) -> Result<String, JsError> {
    let q: Question = read(question)?;
    Ok(json(&q.mark(given)))
}

#[wasm_bindgen]
pub fn options(question: &str, seed: u32) -> Result<String, JsError> {
    let q: Question = read(question)?;
    Ok(json(&q.options(seed as u64)))
}

#[wasm_bindgen]
pub fn ideas() -> String {
    json(IDEAS)
}

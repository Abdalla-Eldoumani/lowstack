//! The engine as the browser sees it. Everything crosses as JSON, which keeps the types in one
//! place: `web/lib/engine.ts`.

use lowstack_engine::grade::{grade as run_checks, Exercise};
use lowstack_engine::ideas::IDEAS;
use lowstack_engine::machine::{Inputs, Limits, Run};
use lowstack_engine::questions::{Ask, Question};
use lowstack_engine::{build, Lang};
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

/// The first problem with a program as JSON, or nothing. Cheap enough to call while typing.
#[wasm_bindgen]
pub fn check(source: &str, language: &str) -> Option<String> {
    build(source, lang(language)).err().map(|p| json(&p))
}

/// Only what the lights of the board show, for a run that somebody is pressing buttons in. Nothing is
/// kept for stepping back, so it can be asked for again at every press.
#[wasm_bindgen]
pub fn lights(source: &str, language: &str, inputs: &str, millis: u32) -> Result<String, JsError> {
    let program = build(source, lang(language)).map_err(|p| JsError::new(&p.message))?;
    let limits = Limits { steps: 1_000_000, instructions: 100_000_000, millis, ..Limits::default() };
    let run = Run::new(program, read(inputs)?, limits, false);
    let seen = run.overview();
    Ok(json(&(seen.pins, seen.micros, seen.end)))
}

/// A program that has been run and can be stepped through.
#[wasm_bindgen]
pub struct Machine {
    run: Run,
}

#[wasm_bindgen]
impl Machine {
    /// Builds and runs. If it does not build, the error is the problem as JSON.
    #[wasm_bindgen(constructor)]
    pub fn new(source: &str, language: &str, inputs: &str, millis: u32) -> Result<Machine, JsValue> {
        let program = build(source, lang(language)).map_err(|p| JsValue::from_str(&json(&p)))?;
        let inputs: Inputs = if inputs.is_empty() { Inputs::default() } else { read(inputs)? };
        let limits = Limits { millis: if millis > 0 { millis } else { Limits::default().millis }, ..Limits::default() };
        Ok(Machine { run: Run::new(program, inputs, limits, true) })
    }

    pub fn overview(&self) -> String {
        json(&self.run.overview())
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

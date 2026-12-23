//! Lowstack's engine: compile C or RISC-V assembly, run it on a small machine that
//! remembers every change, explain what went wrong, and ask questions about the run.
//!
//! The same crate runs in the browser (as WebAssembly) and on the server, so a grade is
//! computed by the code the student saw.

pub mod asm;
pub mod ast;
pub mod codegen;
mod elsewhere;
pub mod findings;
pub mod float;
mod flow;
pub mod grade;
pub mod ideas;
pub mod isa;
pub mod lanes;
pub mod lexer;
pub mod libc;
pub mod library;
pub mod machine;
mod order;
pub mod parser;
pub mod program;
pub mod questions;
pub mod story;
pub mod twist;
pub mod types;
pub mod view;

use serde::{Deserialize, Serialize};

/// Something wrong with the source, pointed at the place that caused it.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
pub struct Problem {
    pub line: u32,
    pub col: u32,
    pub len: u32,
    pub message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hint: Option<String>,
}

impl Problem {
    pub fn new(line: u32, col: u32, len: u32, message: impl Into<String>) -> Self {
        Problem { line, col, len, message: message.into(), hint: None }
    }
    pub fn hint(mut self, h: impl Into<String>) -> Self {
        self.hint = Some(h.into());
        self
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Lang {
    C,
    Asm,
}

/// Compile C or assemble RISC-V, ready to run.
pub fn build(source: &str, lang: Lang) -> Result<program::Program, Problem> {
    build_for(source, lang, &machine::Inputs::default())
}

/// The same for a run with these inputs. When they call a function, the program needs no main.
pub fn build_for(source: &str, lang: Lang, inputs: &machine::Inputs) -> Result<program::Program, Problem> {
    match lang {
        Lang::C => {
            let (unit, warnings) = parser::parse(source, inputs.call.is_none() && inputs.trial.is_none())?;
            codegen::generate(source, unit, warnings)
        }
        Lang::Asm => asm::assemble_program(source).map_err(|p| match asm::foreign(source) {
            Some(h) => p.hint(h),
            None => p,
        }),
    }
}

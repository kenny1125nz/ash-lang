//! Ash Next — conformance-driven implementation of the Ash language spec.
//!
//! Golden fixtures live under `tests/golden/`; they define the target
//! behaviour before the language implementation is written.

pub mod ast;
pub mod checker;
pub mod diag;
pub mod eval;
pub mod graph;
mod llm;
pub mod lexer;
pub mod parser;
pub mod telemetry;
pub mod token;

pub use ast::File;
pub use diag::Diagnostic;
pub use eval::{run_file, run_file_with_inputs, run_file_with_options, run_parsed, run_source, Failure, RunOptions, RunReport, Value};
pub use telemetry::{TelemetryConfig, TelemetryEmitter, TelemetryEvent, SpanContext, EventKind};
pub use graph::{build_graph, graph_file, Graph};

pub fn parse_source(source: &str) -> Result<File, Diagnostic> {
    parser::parse_file(source)
}

pub fn check_source(source: &str) -> Result<File, Vec<Diagnostic>> {
    checker::check_source(source, None)
}

pub fn check_file(path: &std::path::Path) -> Result<File, Vec<Diagnostic>> {
    checker::check_file(path)
}

pub fn run_path(path: &std::path::Path) -> Result<RunReport, Vec<Diagnostic>> {
    run_file(path)
}

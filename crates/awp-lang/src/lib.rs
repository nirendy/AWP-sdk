mod analyze;
mod check;
mod compile;
mod compose;
mod diagnostics;
mod glossary;
mod graph;
mod lexer;
mod parser;
mod project;
mod rating;
mod resolve;
mod tenet_span;

use awp_core::*;

pub use analyze::analyze;
pub use check::{approved, approved_with};
pub use compile::compile_skill;
pub use diagnostics::diagnostic_message;
pub use glossary::whole_word_ranges;
pub use graph::{compile_graph_json, dependency_edges, what_if_false};
pub use parser::{declaration_fields, keywords};
pub use rating::rate_skill;

pub trait AttachmentResolver {
    fn resolve(&self, owner: &SourceFile, path: &str) -> Option<String>;
}

pub struct NoAttachments;

impl AttachmentResolver for NoAttachments {
    fn resolve(&self, _owner: &SourceFile, _path: &str) -> Option<String> {
        None
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParsedFile {
    pub file: FileId,
    pub module: Option<ModuleId>,
    pub diagnostics: Vec<Diagnostic>,
}

pub fn parse(source: &SourceFile) -> ParsedFile {
    parser::parse_file(source).0
}

pub fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4)
}

use crate::FileId;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Span {
    pub file: FileId,
    pub start_byte: usize,
    pub end_byte: usize,
    pub start_line: usize,
    pub start_col: usize,
    pub end_line: usize,
    pub end_col: usize,
}

impl Span {
    pub fn contains_line_col(&self, line: usize, col: usize) -> bool {
        line > 0
            && col > 0
            && ((self.start_line, self.start_col)..(self.end_line, self.end_col))
                .contains(&(line, col))
    }

    pub fn contains_byte(&self, byte: usize) -> bool {
        (self.start_byte..self.end_byte).contains(&byte)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceFile {
    pub id: FileId,
    pub path: String,
    pub content: String,
    pub version: u64,
}

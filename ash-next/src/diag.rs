#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub code: String,
    pub message: String,
    pub line: usize,
    pub column: usize,
}

impl Diagnostic {
    pub fn new(code: &str, message: impl Into<String>, line: usize, column: usize) -> Self {
        Self {
            code: code.to_string(),
            message: message.into(),
            line,
            column,
        }
    }

    pub fn parse(line: usize, column: usize, message: impl Into<String>) -> Self {
        Self::new("E_PARSE", message, line, column)
    }
}

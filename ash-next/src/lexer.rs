use crate::diag::Diagnostic;
use crate::token::{Token, TokenKind};

pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
    line: usize,
    column: usize,
}

impl Lexer {
    pub fn new(source: &str) -> Self {
        Self {
            chars: source.chars().collect(),
            pos: 0,
            line: 1,
            column: 1,
        }
    }

    pub fn lex(mut self) -> Result<Vec<Token>, Diagnostic> {
        let mut tokens = Vec::new();
        loop {
            let Some(token) = self.next_token()? else {
                break;
            };
            tokens.push(token);
        }
        let eof_line = self.line;
        let eof_col = self.column;
        tokens.push(Token {
            kind: TokenKind::Eof,
            line: eof_line,
            column: eof_col,
        });
        Ok(tokens)
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn peek_n(&self, n: usize) -> Option<char> {
        self.chars.get(self.pos + n).copied()
    }

    fn advance(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        if ch == '\n' {
            self.line += 1;
            self.column = 1;
        } else {
            self.column += 1;
        }
        Some(ch)
    }

    fn starts_with(&self, text: &str) -> bool {
        let target: Vec<char> = text.chars().collect();
        self.chars
            .get(self.pos..self.pos + target.len())
            .map(|slice| slice == target.as_slice())
            .unwrap_or(false)
    }

    fn next_token(&mut self) -> Result<Option<Token>, Diagnostic> {
        loop {
            match self.peek() {
                None => return Ok(None),
                Some(ch) if ch.is_whitespace() => {
                    self.advance();
                }
                Some('#') => {
                    let comment_line = self.line;
                    let comment_col = self.column;
                    let (is_regex, content) = self.lex_comment_or_regex()?;
                    if is_regex {
                        return Ok(Some(Token {
                            kind: TokenKind::RegexRule(content),
                            line: comment_line,
                            column: comment_col,
                        }));
                    }
                }
                _ => break,
            }
        }

        let line = self.line;
        let column = self.column;
        let ch = self.peek().unwrap();

        if ch == '"' {
            let kind = self.lex_string()?;
            return Ok(Some(Token {
                kind,
                line,
                column,
            }));
        }
        if ch == '@' {
            let kind = self.lex_fileref();
            return Ok(Some(Token {
                kind,
                line,
                column,
            }));
        }
        if ch.is_ascii_digit() {
            let kind = self.lex_number_or_duration();
            return Ok(Some(Token {
                kind,
                line,
                column,
            }));
        }
        if is_ident_start(ch) {
            let kind = self.lex_ident();
            return Ok(Some(Token {
                kind,
                line,
                column,
            }));
        }

        let kind = match ch {
            '(' => {
                self.advance();
                TokenKind::LParen
            }
            ')' => {
                self.advance();
                TokenKind::RParen
            }
            '{' => {
                self.advance();
                TokenKind::LBrace
            }
            '}' => {
                self.advance();
                TokenKind::RBrace
            }
            '[' => {
                self.advance();
                TokenKind::LBracket
            }
            ']' => {
                self.advance();
                TokenKind::RBracket
            }
            ',' => {
                self.advance();
                TokenKind::Comma
            }
            ':' => {
                self.advance();
                TokenKind::Colon
            }
            ';' => {
                self.advance();
                TokenKind::Semicolon
            }
            '.' => {
                self.advance();
                TokenKind::Dot
            }
            '|' => {
                self.advance();
                TokenKind::Pipe
            }
            '?' => {
                self.advance();
                TokenKind::Question
            }
            '=' => {
                self.advance();
                TokenKind::Eq
            }
            '-' if self.peek_n(1) == Some('>') => {
                self.advance();
                self.advance();
                TokenKind::Arrow
            }
            '<' => {
                self.advance();
                if self.peek() == Some('=') {
                    self.advance();
                    TokenKind::Le
                } else {
                    TokenKind::Lt
                }
            }
            '>' => {
                self.advance();
                if self.peek() == Some('=') {
                    self.advance();
                    TokenKind::Ge
                } else {
                    TokenKind::Gt
                }
            }
            other => {
                return Err(Diagnostic::parse(
                    line,
                    column,
                    format!("unexpected character `{other}`"),
                ));
            }
        };

        Ok(Some(Token {
            kind,
            line,
            column,
        }))
    }

    fn lex_comment_or_regex(&mut self) -> Result<(bool, String), Diagnostic> {
        self.advance(); // '#'
        let mut content = String::new();
        while let Some(ch) = self.peek() {
            if ch == '\n' {
                break;
            }
            content.push(ch);
            self.advance();
        }
        let trimmed = content.trim();
        if trimmed.len() >= 2 && trimmed.starts_with('/') && trimmed.ends_with('/') {
            let inner = &trimmed[1..trimmed.len() - 1];
            Ok((true, inner.to_string()))
        } else {
            Ok((false, content))
        }
    }

    fn lex_string(&mut self) -> Result<TokenKind, Diagnostic> {
        let start_line = self.line;
        let start_col = self.column;
        if self.starts_with("\"\"\"") {
            self.advance();
            self.advance();
            self.advance();
            let mut out = String::new();
            loop {
                if self.starts_with("\"\"\"") {
                    self.advance();
                    self.advance();
                    self.advance();
                    break;
                }
                match self.advance() {
                    Some(ch) => out.push(ch),
                    None => {
                        return Err(Diagnostic::parse(
                            start_line,
                            start_col,
                            "unterminated multi-line string",
                        ))
                    }
                }
            }
            return Ok(TokenKind::String(out));
        }

        self.advance(); // opening quote
        let mut out = String::new();
        loop {
            match self.advance() {
                None => {
                    return Err(Diagnostic::parse(
                        start_line,
                        start_col,
                        "unterminated string",
                    ))
                }
                Some('"') => break,
                Some('\\') => match self.advance() {
                    Some('"') => out.push('"'),
                    Some('\\') => out.push('\\'),
                    Some('n') => out.push('\n'),
                    Some('t') => out.push('\t'),
                    Some('r') => out.push('\r'),
                    Some(other) => {
                        out.push('\\');
                        out.push(other);
                    }
                    None => {
                        return Err(Diagnostic::parse(
                            start_line,
                            start_col,
                            "unterminated string escape",
                        ))
                    }
                },
                Some(ch) => out.push(ch),
            }
        }
        Ok(TokenKind::String(out))
    }

    fn lex_fileref(&mut self) -> TokenKind {
        self.advance(); // '@'
        let mut path = String::new();
        while let Some(ch) = self.peek() {
            if ch.is_whitespace() || "()[]{},:;|".contains(ch) {
                break;
            }
            path.push(ch);
            self.advance();
        }
        TokenKind::Fileref(path)
    }

    fn lex_number_or_duration(&mut self) -> TokenKind {
        let mut digits = String::new();
        while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
            digits.push(self.advance().unwrap());
        }
        if let Some(ch) = self.peek() {
            if matches!(ch, 's' | 'm' | 'h') {
                let ch = self.advance().unwrap();
                digits.push(ch);
                return TokenKind::Duration(digits);
            }
        }
        if self.peek() == Some('.') && matches!(self.peek_n(1), Some(ch) if ch.is_ascii_digit()) {
            digits.push(self.advance().unwrap());
            while matches!(self.peek(), Some(ch) if ch.is_ascii_digit()) {
                digits.push(self.advance().unwrap());
            }
        }
        TokenKind::Number(digits)
    }

    fn lex_ident(&mut self) -> TokenKind {
        let mut name = String::new();
        while let Some(ch) = self.peek() {
            if is_ident_continue(ch) {
                if ch == '-' && self.peek_n(1) == Some('>') {
                    break;
                }
                name.push(ch);
                self.advance();
            } else {
                break;
            }
        }
        TokenKind::Ident(name)
    }
}

fn is_ident_start(ch: char) -> bool {
    ch.is_ascii_alphabetic() || ch == '_'
}

fn is_ident_continue(ch: char) -> bool {
    ch.is_ascii_alphanumeric() || ch == '_' || ch == '-'
}

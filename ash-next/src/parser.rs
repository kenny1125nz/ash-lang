use crate::ast::*;
use crate::diag::Diagnostic;
use crate::lexer::Lexer;
use crate::token::{Token, TokenKind};

type PResult<T> = Result<T, Diagnostic>;

pub fn parse_file(source: &str) -> PResult<File> {
    let tokens = Lexer::new(source).lex()?;
    let mut parser = Parser::new(tokens, 1);
    parser.parse_file()
}

pub struct Parser {
    tokens: Vec<Token>,
    pos: usize,
    prev_line: usize,
}

impl Parser {
    pub fn new(tokens: Vec<Token>, start_line: usize) -> Self {
        Self {
            tokens,
            pos: 0,
            prev_line: start_line,
        }
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.pos.min(self.tokens.len() - 1)]
    }

    fn peek_n(&self, n: usize) -> &Token {
        let idx = (self.pos + n).min(self.tokens.len() - 1);
        &self.tokens[idx]
    }

    fn at_eof(&self) -> bool {
        matches!(self.peek().kind, TokenKind::Eof)
    }

    fn advance(&mut self) -> Token {
        let token = self.peek().clone();
        if !matches!(token.kind, TokenKind::Eof) {
            self.pos += 1;
            self.prev_line = token.line;
        }
        token
    }

    fn error<T>(&self, message: impl Into<String>) -> PResult<T> {
        let token = self.peek();
        Err(Diagnostic::parse(token.line, token.column, message))
    }

    fn at_kw(&self, kw: &str) -> bool {
        matches!(&self.peek().kind, TokenKind::Ident(s) if s == kw)
    }

    fn at_kw_at(&self, n: usize, kw: &str) -> bool {
        matches!(&self.peek_n(n).kind, TokenKind::Ident(s) if s == kw)
    }

    fn eat_kw(&mut self, kw: &str) -> bool {
        if self.at_kw(kw) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_kw(&mut self, kw: &str) -> PResult<()> {
        if self.eat_kw(kw) {
            Ok(())
        } else {
            self.error(format!("expected `{kw}`"))
        }
    }

    fn at_kind(&self, kind: &TokenKind) -> bool {
        std::mem::discriminant(&self.peek().kind) == std::mem::discriminant(kind)
    }

    fn eat_kind(&mut self, kind: &TokenKind) -> bool {
        if self.at_kind(kind) {
            self.advance();
            true
        } else {
            false
        }
    }

    fn expect_kind(&mut self, kind: TokenKind, label: &str) -> PResult<Token> {
        if self.at_kind(&kind) {
            Ok(self.advance())
        } else {
            self.error(format!("expected {label}"))
        }
    }

    fn take_name(&mut self) -> PResult<(String, usize)> {
        let token = self.peek().clone();
        match token.kind {
            TokenKind::Ident(name) => {
                self.advance();
                Ok((name, token.line))
            }
            _ => self.error("expected name"),
        }
    }

    fn take_string_raw(&mut self) -> PResult<String> {
        let token = self.peek().clone();
        match token.kind {
            TokenKind::String(value) => {
                self.advance();
                Ok(value)
            }
            _ => self.error("expected string"),
        }
    }

    fn take_string_or_ident(&mut self) -> PResult<String> {
        let token = self.peek().clone();
        match token.kind {
            TokenKind::String(value) => {
                self.advance();
                Ok(value)
            }
            TokenKind::Ident(value) => {
                self.advance();
                Ok(value)
            }
            _ => self.error("expected string or name"),
        }
    }

    fn parse_file(&mut self) -> PResult<File> {
        let mut file = File {
            uses: Vec::new(),
            inputs: Vec::new(),
            types: Vec::new(),
            interfaces: Vec::new(),
            agents: Vec::new(),
            llms: Vec::new(),
            units: Vec::new(),
            main_stmts: Vec::new(),
        };

        while !self.at_eof() {
            if self.at_kw("use") {
                let line = self.advance().line;
                let path = self.take_string_raw()?;
                file.uses.push(UseDecl { path, line });
            } else if self.at_kw("input") {
                file.inputs.push(self.parse_input()?);
            } else if self.at_kw("type") {
                file.types.push(self.parse_type_decl()?);
            } else if self.at_kw("interface") {
                file.interfaces.push(self.parse_interface()?);
            } else if self.at_kw("agent") {
                file.agents.push(self.parse_agent()?);
            } else if self.at_kw("llm") {
                file.llms.push(self.parse_llm()?);
            } else if self.at_kw("code") || self.at_kw("task") || self.at_kw("flow") {
                file.units.push(self.parse_unit()?);
            } else {
                let stmt = self.parse_statement()?;
                self.check_after_statement()?;
                file.main_stmts.push(stmt);
            }
        }
        Ok(file)
    }

    fn check_after_statement(&self) -> PResult<()> {
        let peek = self.peek();
        if !matches!(peek.kind, TokenKind::Eof | TokenKind::RBrace) && peek.line == self.prev_line {
            return Err(Diagnostic::parse(
                peek.line,
                peek.column,
                "unexpected token; expected a new line",
            ));
        }
        Ok(())
    }

    fn parse_input(&mut self) -> PResult<InputDecl> {
        let line = self.peek().line;
        self.expect_kw("input")?;
        let (name, _) = self.take_name()?;
        self.expect_kind(TokenKind::Colon, "`:`")?;
        let ty = self.parse_type()?;
        let default = if self.eat_kind(&TokenKind::Eq) {
            Some(self.parse_expr()?)
        } else {
            None
        };
        Ok(InputDecl {
            name,
            ty,
            default,
            line,
        })
    }

    fn parse_type_decl(&mut self) -> PResult<TypeDecl> {
        let line = self.peek().line;
        self.expect_kw("type")?;
        let (name, _) = self.take_name()?;
        self.expect_kind(TokenKind::Eq, "`=`")?;
        if self.eat_kw("like") {
            let token = self.peek().clone();
            match token.kind {
                TokenKind::Fileref(path) => {
                    self.advance();
                    Ok(TypeDecl::Like {
                        name,
                        fileref: path,
                        line,
                    })
                }
                _ => self.error("expected file reference after `like`"),
            }
        } else {
            let ty = self.parse_type()?;
            Ok(TypeDecl::Alias { name, ty, line })
        }
    }

    fn parse_interface(&mut self) -> PResult<InterfaceDecl> {
        let line = self.peek().line;
        self.expect_kw("interface")?;
        let (name, _) = self.take_name()?;
        self.expect_kind(TokenKind::LBrace, "`{`")?;
        let mut fields = Vec::new();
        while !self.at_kind(&TokenKind::RBrace) && !self.at_eof() {
            fields.push(self.parse_field()?);
        }
        self.expect_kind(TokenKind::RBrace, "`}`")?;
        Ok(InterfaceDecl {
            name,
            fields,
            line,
        })
    }

    fn parse_field(&mut self) -> PResult<Field> {
        let (name, line) = self.take_name()?;
        let optional = self.eat_kind(&TokenKind::Question);
        self.expect_kind(TokenKind::Colon, "`:`")?;
        let ty = self.parse_type()?;
        let regex = match self.peek().kind.clone() {
            TokenKind::RegexRule(pattern) => {
                self.advance();
                Some(pattern)
            }
            _ => None,
        };
        Ok(Field {
            name,
            optional,
            ty,
            regex,
            line,
        })
    }

    fn parse_type(&mut self) -> PResult<Type> {
        let first = self.parse_type_atom()?;
        if !self.at_kind(&TokenKind::Pipe) {
            return Ok(first);
        }
        let mut members = vec![first];
        while self.eat_kind(&TokenKind::Pipe) {
            members.push(self.parse_type_atom()?);
        }
        Ok(Type::Union(members))
    }

    fn parse_type_atom(&mut self) -> PResult<Type> {
        let mut ty = if self.at_kind(&TokenKind::LBrace) {
            self.advance();
            let mut fields = Vec::new();
            while !self.at_kind(&TokenKind::RBrace) && !self.at_eof() {
                fields.push(self.parse_field()?);
                if self.eat_kind(&TokenKind::Semicolon) || self.eat_kind(&TokenKind::Comma) {
                    continue;
                }
                if self.at_kind(&TokenKind::RBrace) {
                    break;
                }
            }
            self.expect_kind(TokenKind::RBrace, "`}`")?;
            Type::Object(fields)
        } else {
            let token = self.peek().clone();
            if let TokenKind::String(raw) = &token.kind {
                let literal = raw.clone();
                self.advance();
                Type::Word(literal)
            } else {
                let token_line = token.line;
                let token_column = token.column;
                let name = match token.kind {
                    TokenKind::Ident(name) => {
                        self.advance();
                        name
                    }
                    TokenKind::RegexRule(_) => return self.error("unexpected regex rule"),
                    _ => return self.error("expected type"),
                };

                match name.as_str() {
                    "text" => Type::Text,
                    "number" => Type::Number,
                    "bool" => Type::Bool,
                    "file" => Type::File,
                    "dir" => Type::Dir,
                    "nothing" => Type::Nothing,
                    "list" => {
                        return Err(Diagnostic::parse(
                            token_line,
                            token_column,
                            "use `T[]` for list types",
                        ))
                    }
                    other => {
                        let first = other.chars().next().unwrap_or('a');
                        if first.is_uppercase() {
                            Type::Named(other.to_string())
                        } else {
                            return Err(Diagnostic::parse(
                                token_line,
                                token_column,
                                "closed-set members must be quoted strings",
                            ));
                        }
                    }
                }
            }
        };

        while self.at_kind(&TokenKind::LBracket) {
            self.advance();
            self.expect_kind(TokenKind::RBracket, "`]`")?;
            ty = Type::List(Box::new(ty));
        }
        Ok(ty)
    }

    fn parse_agent(&mut self) -> PResult<AgentDecl> {
        let line = self.peek().line;
        self.expect_kw("agent")?;
        let (name, _) = self.take_name()?;
        self.expect_kind(TokenKind::LBrace, "`{`")?;
        let mut clauses = Vec::new();
        while !self.at_kind(&TokenKind::RBrace) && !self.at_eof() {
            let (kw, kw_line) = self.take_name()?;
            match kw.as_str() {
                "cli" => {
                    let value = self.take_string_raw()?;
                    clauses.push(AgentClause::Cli(value));
                }
                "args" => {
                    self.expect_kind(TokenKind::LBracket, "`[`")?;
                    let mut values = Vec::new();
                    if !self.at_kind(&TokenKind::RBracket) {
                        loop {
                            values.push(self.take_string_raw()?);
                            if !self.eat_kind(&TokenKind::Comma) {
                                break;
                            }
                            if self.at_kind(&TokenKind::RBracket) {
                                break;
                            }
                        }
                    }
                    self.expect_kind(TokenKind::RBracket, "`]`")?;
                    clauses.push(AgentClause::Args(values));
                }
                "model" => {
                    let value = self.take_string_raw()?;
                    clauses.push(AgentClause::Model(value));
                }
                "think" => {
                    let value = self.take_string_raw()?;
                    clauses.push(AgentClause::Think(value));
                }
                _ => {
                    return Err(Diagnostic::parse(
                        kw_line,
                        self.peek().column,
                        format!("unexpected agent clause `{kw}`"),
                    ))
                }
            }
        }
        self.expect_kind(TokenKind::RBrace, "`}`")?;
        Ok(AgentDecl {
            name,
            clauses,
            line,
        })
    }

    fn parse_llm(&mut self) -> PResult<LlmDecl> {
        let line = self.peek().line;
        self.expect_kw("llm")?;
        let (name, _) = self.take_name()?;
        self.expect_kind(TokenKind::LBrace, "`{`")?;
        let mut provider: Option<String> = None;
        let mut model = None;
        let mut think = None;
        while !self.at_kind(&TokenKind::RBrace) && !self.at_eof() {
            let (kw, kw_line) = self.take_name()?;
            match kw.as_str() {
                "provider" => {
                    provider = Some(self.take_string_or_ident()?);
                }
                "model" => {
                    model = Some(self.take_string_raw()?);
                }
                "think" => {
                    think = Some(self.take_string_raw()?);
                }
                _ => {
                    return Err(Diagnostic::parse(
                        kw_line,
                        self.peek().column,
                        format!("unexpected llm clause `{kw}`"),
                    ))
                }
            }
        }
        self.expect_kind(TokenKind::RBrace, "`}`")?;
        Ok(LlmDecl {
            name,
            provider: provider.unwrap_or_default(),
            model,
            think,
            line,
        })
    }

    fn parse_unit(&mut self) -> PResult<UnitDecl> {
        let line = self.peek().line;
        let kind = if self.eat_kw("code") {
            UnitKind::Code
        } else if self.eat_kw("task") {
            UnitKind::Task
        } else {
            self.expect_kw("flow")?;
            UnitKind::Flow
        };

        let (name, _) = self.take_name()?;
        self.expect_kind(TokenKind::LParen, "`(`")?;
        let mut params = Vec::new();
        if !self.at_kind(&TokenKind::RParen) {
            loop {
                let (param_name, param_line) = self.take_name()?;
                self.expect_kind(TokenKind::Colon, "`:`")?;
                let ty = self.parse_type()?;
                params.push(Param {
                    name: param_name,
                    ty,
                    line: param_line,
                });
                if !self.eat_kind(&TokenKind::Comma) {
                    break;
                }
                if self.at_kind(&TokenKind::RParen) {
                    break;
                }
            }
        }
        self.expect_kind(TokenKind::RParen, "`)`")?;
        let result = if self.eat_kind(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        self.expect_kind(TokenKind::LBrace, "`{`")?;

        let mut unit = UnitDecl {
            kind,
            name,
            params,
            result,
            contracts: Vec::new(),
            fallback: None,
            fallback_line: None,
            retry: None,
            run: None,
            output: None,
            instruct: None,
            with: None,
            with_line: None,
            model: None,
            think: None,
            statements: Vec::new(),
            handler: None,
            line,
        };

        if kind == UnitKind::Flow {
            while !self.at_kind(&TokenKind::RBrace) && !self.at_eof() {
                if self.at_kw("purpose") || self.at_kw("within") {
                    let clause = self.parse_contract_clause()?;
                    unit.contracts.push(clause);
                } else {
                    let stmt = self.parse_statement()?;
                    self.check_after_statement()?;
                    unit.statements.push(stmt);
                }
            }
            self.expect_kind(TokenKind::RBrace, "`}`")?;
        } else {
            while !self.at_kind(&TokenKind::RBrace) && !self.at_eof() {
                let (kw, kw_line) = self.take_name()?;
                match kw.as_str() {
                    "purpose" | "within" => {
                        let clause = self.parse_contract_clause_after_keyword(kw.as_str(), kw_line)?;
                        unit.contracts.push(clause);
                    }
                    "fallback" => {
                        let (fallback_name, _) = self.take_name()?;
                        unit.fallback = Some(fallback_name);
                        unit.fallback_line = Some(kw_line);
                    }
                    "run" => {
                        if kind != UnitKind::Code {
                            return Err(Diagnostic::parse(
                                kw_line,
                                self.peek().column,
                                "`run` is only valid in code units",
                            ));
                        }
                        let token = self.peek().clone();
                        let value = self.take_string_raw()?;
                        let template = self.parse_template(&value, token.line)?;
                        unit.run = Some(template);
                    }
                    "output" => {
                        if kind != UnitKind::Code {
                            return Err(Diagnostic::parse(
                                kw_line,
                                self.peek().column,
                                "`output` is only valid in code units",
                            ));
                        }
                        if self.eat_kw("stdout") {
                            unit.output = Some(OutputMode::Stdout);
                        } else if self.eat_kw("file") {
                            let path = self.take_string_raw()?;
                            unit.output = Some(OutputMode::File(path));
                        } else {
                            return self.error("expected `stdout` or `file`");
                        }
                    }
                    "instruct" => {
                        if kind != UnitKind::Task {
                            return Err(Diagnostic::parse(
                                kw_line,
                                self.peek().column,
                                "`instruct` is only valid in task units",
                            ));
                        }
                        let token = self.peek().clone();
                        unit.instruct = Some(match token.kind {
                            TokenKind::String(value) => {
                                self.advance();
                                let template = self.parse_template(&value, token.line)?;
                                Instruct::Text(template)
                            }
                            TokenKind::Fileref(path) => {
                                self.advance();
                                Instruct::File(path)
                            }
                            _ => return self.error("expected string or file reference"),
                        });
                    }
                    "with" => {
                        if kind != UnitKind::Task {
                            return Err(Diagnostic::parse(
                                kw_line,
                                self.peek().column,
                                "`with` is only valid in task units",
                            ));
                        }
                        let (agent, _) = self.take_name()?;
                        unit.with = Some(agent);
                        unit.with_line = Some(kw_line);
                    }
                    "model" => {
                        if kind != UnitKind::Task {
                            return Err(Diagnostic::parse(
                                kw_line,
                                self.peek().column,
                                "`model` is only valid in task units",
                            ));
                        }
                        let value = self.take_string_raw()?;
                        unit.model = Some(value);
                    }
                    "think" => {
                        if kind != UnitKind::Task {
                            return Err(Diagnostic::parse(
                                kw_line,
                                self.peek().column,
                                "`think` is only valid in task units",
                            ));
                        }
                        let value = self.take_string_raw()?;
                        unit.think = Some(value);
                    }
                    _ => {
                        return Err(Diagnostic::parse(
                            kw_line,
                            self.peek().column,
                            format!("unexpected unit clause `{kw}`"),
                        ))
                    }
                }
            }
            self.expect_kind(TokenKind::RBrace, "`}`")?;
        }

        // Post-body clauses. `eval` and `retry` live outside the unit body.
        loop {
            if self.at_kw("eval") {
                let (kw, kw_line) = self.take_name()?;
                let clause = self.parse_contract_clause_after_keyword(&kw, kw_line)?;
                unit.contracts.push(clause);
                continue;
            }
            if self.at_kw("retry") {
                if kind == UnitKind::Flow {
                    return self.error("`retry` is not valid on flow units");
                }
                unit.retry = Some(self.parse_retry_clause(kind)?);
                continue;
            }
            if kind == UnitKind::Flow
                && self.at_kw("on")
                && self.at_kw_at(1, "failure")
                && unit.handler.is_none()
            {
                unit.handler = Some(self.parse_handler()?);
                continue;
            }
            break;
        }

        Ok(unit)
    }

    fn parse_retry_clause(&mut self, kind: UnitKind) -> PResult<Retry> {
        let (kw, kw_line) = self.take_name()?;
        if kw != "retry" {
            return Err(Diagnostic::parse(
                kw_line,
                1,
                format!("expected `retry`, found `{kw}`"),
            ));
        }
        let number_token = self.peek().clone();
        let count = match number_token.kind {
            TokenKind::Number(text) => {
                self.advance();
                text.parse::<u64>().map_err(|_| {
                    Diagnostic::parse(
                        number_token.line,
                        number_token.column,
                        "invalid retry count",
                    )
                })?
            }
            _ => return self.error("expected retry count"),
        };
        let feedback_file = if self.eat_kw("with") {
            let token = self.peek().clone();
            match token.kind {
                TokenKind::Fileref(path) => {
                    self.advance();
                    Some(path)
                }
                _ => return self.error("expected file reference after `with` in retry clause"),
            }
        } else {
            None
        };
        if kind == UnitKind::Code && feedback_file.is_some() {
            return Err(Diagnostic::parse(
                kw_line,
                1,
                "`with @file` is only valid on task retries",
            ));
        }
        Ok(Retry {
            count,
            feedback_file,
            line: kw_line,
        })
    }

    fn parse_contract_clause(&mut self) -> PResult<ContractClause> {
        let (kw, line) = self.take_name()?;
        self.parse_contract_clause_after_keyword(&kw, line)
    }

    fn parse_contract_clause_after_keyword(
        &mut self,
        kw: &str,
        line: usize,
    ) -> PResult<ContractClause> {
        match kw {
            "purpose" => {
                let token = self.peek().clone();
                let value = self.take_string_raw()?;
                let text = self.parse_template(&value, token.line)?;
                Ok(ContractClause::Purpose { text, line })
            }
            "eval" => {
                let result_name = if self.eat_kind(&TokenKind::LParen) {
                    let (name, _) = self.take_name()?;
                    self.expect_kind(TokenKind::RParen, "`)`")?;
                    name
                } else {
                    "result".to_string()
                };
                self.expect_kind(TokenKind::LBrace, "`{`")?;
                let mut conditions = Vec::new();
                while !self.at_kind(&TokenKind::RBrace) && !self.at_eof() {
                    let cond = self.parse_cond()?;
                    conditions.push(cond);
                    let peek = self.peek();
                    if !matches!(peek.kind, TokenKind::Eof | TokenKind::RBrace)
                        && peek.line == self.prev_line
                    {
                        return Err(Diagnostic::parse(
                            peek.line,
                            peek.column,
                            "unexpected token; expected a new line",
                        ));
                    }
                }
                self.expect_kind(TokenKind::RBrace, "`}`")?;
                Ok(ContractClause::Eval {
                    result_name,
                    conditions,
                    line,
                })
            }
            "within" => {
                let token = self.peek().clone();
                let duration = match token.kind {
                    TokenKind::Duration(d) => {
                        self.advance();
                        d
                    }
                    _ => return self.error("expected duration (for example `15m`)"),
                };
                Ok(ContractClause::Within { duration, line })
            }
            other => Err(Diagnostic::parse(
                line,
                self.peek().column,
                format!("unexpected contract clause `{other}`"),
            )),
        }
    }

    fn parse_body(&mut self) -> PResult<Body> {
        let line = self.peek().line;
        if self.eat_kind(&TokenKind::Colon) {
            let stmt = self.parse_statement()?;
            let peek = self.peek();
            if !matches!(peek.kind, TokenKind::Eof | TokenKind::RBrace)
                && peek.line == self.prev_line
                && !self.at_kw("else")
                && !self.at_kw("otherwise")
            {
                return Err(Diagnostic::parse(
                    peek.line,
                    peek.column,
                    "unexpected token; expected a new line",
                ));
            }
            Ok(Body {
                stmts: vec![stmt],
                line,
            })
        } else if self.eat_kind(&TokenKind::LBrace) {
            let mut stmts = Vec::new();
            while !self.at_kind(&TokenKind::RBrace) && !self.at_eof() {
                let stmt = self.parse_statement()?;
                self.check_after_statement()?;
                stmts.push(stmt);
            }
            self.expect_kind(TokenKind::RBrace, "`}`")?;
            Ok(Body { stmts, line })
        } else {
            self.error("expected `:` or `{` for body")
        }
    }

    fn parse_statement(&mut self) -> PResult<Stmt> {
        let line = self.peek().line;

        if self.at_kw("return") {
            self.advance();
            let bare = matches!(self.peek().kind, TokenKind::Eof | TokenKind::RBrace)
                || self.peek().line != line;
            let value = if bare {
                None
            } else {
                Some(self.parse_expr()?)
            };
            return Ok(Stmt {
                kind: StmtKind::Return(value),
                line,
            });
        }

        if matches!(self.peek().kind, TokenKind::Ident(_))
            && matches!(self.peek_n(1).kind, TokenKind::Eq)
        {
            let (name, _) = self.take_name()?;
            self.expect_kind(TokenKind::Eq, "`=`")?;
            if self.at_kw("for") && self.at_kw_at(1, "each") {
                return self.parse_for_each(Some(name), line);
            }
            let expr = self.parse_expr()?;
            let handler = self.maybe_parse_handler()?;
            return Ok(Stmt {
                kind: StmtKind::Bind {
                    name,
                    expr,
                    handler,
                },
                line,
            });
        }

        if self.at_kw("for") && self.at_kw_at(1, "each") {
            return self.parse_for_each(None, line);
        }
        if self.at_kw("if") {
            self.advance();
            let cond = self.parse_cond()?;
            let then_body = self.parse_body()?;
            let mut else_ifs = Vec::new();
            let mut else_body = None;
            while self.at_kw("else") {
                self.advance();
                if self.eat_kw("if") {
                    let cond = self.parse_cond()?;
                    let body = self.parse_body()?;
                    else_ifs.push((cond, body));
                } else {
                    else_body = Some(self.parse_body()?);
                    break;
                }
            }
            return Ok(Stmt {
                kind: StmtKind::If {
                    cond,
                    then_body,
                    else_ifs,
                    else_body,
                },
                line,
            });
        }
        if self.at_kw("when") {
            self.advance();
            let expr = self.parse_expr()?;
            self.expect_kind(TokenKind::LBrace, "`{`")?;
            let mut arms = Vec::new();
            let mut else_body = None;
            while !self.at_kind(&TokenKind::RBrace) && !self.at_eof() {
                if self.eat_kw("else") {
                    let body = self.parse_body()?;
                    else_body = Some(body);
                    break;
                }
                let label_token = self.peek().clone();
                let word = match label_token.kind {
                    TokenKind::String(raw) => {
                        self.advance();
                        raw
                    }
                    _ => {
                        return Err(Diagnostic::parse(
                            label_token.line,
                            label_token.column,
                            "expected quoted string label for `when` arm",
                        ))
                    }
                };
                let body = self.parse_body()?;
                let peek = self.peek();
                if !matches!(peek.kind, TokenKind::Eof | TokenKind::RBrace)
                    && peek.line == self.prev_line
                {
                    return Err(Diagnostic::parse(
                        peek.line,
                        peek.column,
                        "unexpected token; expected a new line",
                    ));
                }
                arms.push((word, body));
            }
            self.expect_kind(TokenKind::RBrace, "`}`")?;
            return Ok(Stmt {
                kind: StmtKind::When {
                    expr,
                    arms,
                    else_body,
                },
                line,
            });
        }
        if self.at_kw("up") && self.at_kw_at(1, "to") {
            self.advance();
            self.expect_kw("to")?;
            let number_token = self.peek().clone();
            let n = match number_token.kind {
                TokenKind::Number(text) => {
                    self.advance();
                    text.parse::<u64>().map_err(|_| {
                        Diagnostic::parse(number_token.line, number_token.column, "invalid count")
                    })?
                }
                _ => return self.error("expected loop bound"),
            };
            self.expect_kw("times")?;
            let body = self.parse_body()?;
            let otherwise = if self.eat_kw("otherwise") {
                Some(self.parse_body()?)
            } else {
                None
            };
            return Ok(Stmt {
                kind: StmtKind::UpTo {
                    n,
                    body,
                    otherwise,
                },
                line,
            });
        }
        if self.at_kw("print") {
            self.advance();
            let token = self.peek().clone();
            let value = self.take_string_raw()?;
            let template = self.parse_template(&value, token.line)?;
            return Ok(Stmt {
                kind: StmtKind::Print(template),
                line,
            });
        }
        if self.at_kw("fail") {
            self.advance();
            let token = self.peek().clone();
            let value = self.take_string_raw()?;
            let template = self.parse_template(&value, token.line)?;
            return Ok(Stmt {
                kind: StmtKind::Fail(template),
                line,
            });
        }
        if self.eat_kw("done") {
            return Ok(Stmt {
                kind: StmtKind::Done,
                line,
            });
        }
        if self.eat_kw("next") {
            return Ok(Stmt {
                kind: StmtKind::Next,
                line,
            });
        }
        if self.at_kw("recover") && self.at_kw_at(1, "with") {
            self.advance();
            self.expect_kw("with")?;
            let expr = self.parse_expr()?;
            return Ok(Stmt {
                kind: StmtKind::RecoverWith(expr),
                line,
            });
        }

        let expr = self.parse_expr()?;
        let handler = self.maybe_parse_handler()?;
        Ok(Stmt {
            kind: StmtKind::Expr { expr, handler },
            line,
        })
    }

    fn parse_for_each(&mut self, binding: Option<String>, line: usize) -> PResult<Stmt> {
        self.expect_kw("for")?;
        self.expect_kw("each")?;
        let (var, _) = self.take_name()?;
        self.expect_kw("in")?;
        let list = self.parse_expr()?;
        let body = self.parse_body()?;
        Ok(Stmt {
            kind: StmtKind::ForEach {
                binding,
                var,
                list,
                body,
            },
            line,
        })
    }

    fn maybe_parse_handler(&mut self) -> PResult<Option<Handler>> {
        if self.at_kw("on") && self.at_kw_at(1, "failure") {
            Ok(Some(self.parse_handler()?))
        } else {
            Ok(None)
        }
    }

    fn parse_handler(&mut self) -> PResult<Handler> {
        let line = self.peek().line;
        self.expect_kw("on")?;
        self.expect_kw("failure")?;
        let name = if self.at_kind(&TokenKind::Colon) || self.at_kind(&TokenKind::LBrace) {
            None
        } else {
            Some(self.take_name()?.0)
        };
        let body = self.parse_body()?;
        Ok(Handler { name, body, line })
    }

    fn parse_cond(&mut self) -> PResult<Cond> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> PResult<Cond> {
        let mut left = self.parse_and()?;
        while self.eat_kw("or") {
            let right = self.parse_and()?;
            left = Cond::Or(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> PResult<Cond> {
        let mut left = self.parse_not()?;
        while self.eat_kw("and") {
            let right = self.parse_not()?;
            left = Cond::And(Box::new(left), Box::new(right));
        }
        Ok(left)
    }

    fn parse_not(&mut self) -> PResult<Cond> {
        if self.eat_kw("not") {
            Ok(Cond::Not(Box::new(self.parse_not()?)))
        } else {
            self.parse_comparison()
        }
    }

    fn parse_comparison(&mut self) -> PResult<Cond> {
        if self.at_kind(&TokenKind::LParen) {
            self.advance();
            let cond = self.parse_cond()?;
            self.expect_kind(TokenKind::RParen, "`)`")?;
            return Ok(cond);
        }
        let line = self.peek().line;
        let left = self.parse_expr()?;

        if self.eat_kw("is") {
            if self.eat_kw("not") {
                if self.eat_kw("empty") {
                    return Ok(Cond::IsEmpty {
                        expr: left,
                        negated: true,
                        line,
                    });
                }
                let right = self.parse_expr()?;
                return Ok(Cond::Compare {
                    left,
                    op: CmpOp::IsNot,
                    right,
                    line,
                });
            }
            if self.eat_kw("empty") {
                return Ok(Cond::IsEmpty {
                    expr: left,
                    negated: false,
                    line,
                });
            }
            let right = self.parse_expr()?;
            return Ok(Cond::Compare {
                left,
                op: CmpOp::Is,
                right,
                line,
            });
        }
        if self.eat_kw("in") {
            let right = self.parse_expr()?;
            return Ok(Cond::Compare {
                left,
                op: CmpOp::In,
                right,
                line,
            });
        }
        let op = match self.peek().kind {
            TokenKind::Lt => Some(CmpOp::Lt),
            TokenKind::Le => Some(CmpOp::Le),
            TokenKind::Gt => Some(CmpOp::Gt),
            TokenKind::Ge => Some(CmpOp::Ge),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            let right = self.parse_expr()?;
            return Ok(Cond::Compare {
                left,
                op,
                right,
                line,
            });
        }
        Ok(Cond::Expr(left))
    }

    fn parse_expr(&mut self) -> PResult<Expr> {
        let line = self.peek().line;
        let token = self.peek().clone();
        let kind = match token.kind {
            TokenKind::String(raw) => {
                self.advance();
                ExprKind::String(self.parse_template(&raw, line)?)
            }
            TokenKind::Number(number) => {
                self.advance();
                ExprKind::Number(number)
            }
            TokenKind::Ident(name) => match name.as_str() {
                "true" => {
                    self.advance();
                    ExprKind::Bool(true)
                }
                "false" => {
                    self.advance();
                    ExprKind::Bool(false)
                }
                "do" => self.parse_inline_do()?,
                "ask" => self.parse_inline_ask()?,
                "run" => self.parse_inline_run()?,
                _ => {
                    self.advance();
                    if self.at_kind(&TokenKind::LParen) {
                        let args = self.parse_args()?;
                        ExprKind::Call { name, args }
                    } else {
                        ExprKind::Name(name)
                    }
                }
            },
            TokenKind::LBracket => self.parse_list_literal()?,
            TokenKind::LBrace => self.parse_record_literal()?,
            _ => return self.error("expected expression"),
        };

        let mut expr = Expr { kind, line };
        while self.eat_kind(&TokenKind::Dot) {
            let (field, _) = self.take_name()?;
            expr = Expr {
                kind: ExprKind::Field(Box::new(expr), field),
                line,
            };
        }
        Ok(expr)
    }

    fn parse_args(&mut self) -> PResult<Vec<Arg>> {
        self.expect_kind(TokenKind::LParen, "`(`")?;
        let mut args = Vec::new();
        if !self.at_kind(&TokenKind::RParen) {
            loop {
                let named = matches!(self.peek().kind, TokenKind::Ident(_))
                    && matches!(self.peek_n(1).kind, TokenKind::Colon);
                let name = if named {
                    let (name, _) = self.take_name()?;
                    self.expect_kind(TokenKind::Colon, "`:`")?;
                    Some(name)
                } else {
                    None
                };
                let value = self.parse_expr()?;
                args.push(Arg { name, value });
                if !self.eat_kind(&TokenKind::Comma) {
                    break;
                }
                if self.at_kind(&TokenKind::RParen) {
                    break;
                }
            }
        }
        self.expect_kind(TokenKind::RParen, "`)`")?;
        Ok(args)
    }

    fn parse_list_literal(&mut self) -> PResult<ExprKind> {
        self.expect_kind(TokenKind::LBracket, "`[`")?;
        let mut items = Vec::new();
        if !self.at_kind(&TokenKind::RBracket) {
            loop {
                items.push(self.parse_expr()?);
                if !self.eat_kind(&TokenKind::Comma) {
                    break;
                }
                if self.at_kind(&TokenKind::RBracket) {
                    break;
                }
            }
        }
        self.expect_kind(TokenKind::RBracket, "`]`")?;
        Ok(ExprKind::List(items))
    }

    fn parse_record_literal(&mut self) -> PResult<ExprKind> {
        self.expect_kind(TokenKind::LBrace, "`{`")?;
        let mut fields = Vec::new();
        if !self.at_kind(&TokenKind::RBrace) {
            loop {
                let (name, _) = self.take_name()?;
                self.expect_kind(TokenKind::Colon, "`:`")?;
                let value = self.parse_expr()?;
                fields.push((name, value));
                if !self.eat_kind(&TokenKind::Comma) {
                    break;
                }
                if self.at_kind(&TokenKind::RBrace) {
                    break;
                }
            }
        }
        self.expect_kind(TokenKind::RBrace, "`}`")?;
        Ok(ExprKind::Record(fields))
    }

    fn parse_inline_do(&mut self) -> PResult<ExprKind> {
        self.expect_kw("do")?;
        let token = self.peek().clone();
        let prompt = match token.kind {
            TokenKind::String(raw) => {
                self.advance();
                Prompt::Text(self.parse_template(&raw, token.line)?)
            }
            TokenKind::Fileref(path) => {
                self.advance();
                Prompt::File(path)
            }
            _ => return self.error("expected string or file reference after `do`"),
        };

        let mut with = None;
        let mut model = None;
        let mut think = None;
        loop {
            if self.eat_kw("with") {
                with = Some(self.take_name()?.0);
            } else if self.eat_kw("model") {
                model = Some(self.take_string_raw()?);
            } else if self.eat_kw("think") {
                think = Some(self.take_string_raw()?);
            } else {
                break;
            }
        }

        let result = if self.eat_kind(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        Ok(ExprKind::InlineDo {
            prompt,
            with,
            model,
            think,
            result,
        })
    }

    fn parse_inline_ask(&mut self) -> PResult<ExprKind> {
        self.expect_kw("ask")?;
        let token = self.peek().clone();
        let prompt = match token.kind {
            TokenKind::String(raw) => {
                self.advance();
                Prompt::Text(self.parse_template(&raw, token.line)?)
            }
            TokenKind::Fileref(path) => {
                self.advance();
                Prompt::File(path)
            }
            _ => return self.error("expected string or file reference after `ask`"),
        };

        let mut llm = None;
        let mut model = None;
        let mut think = None;
        loop {
            if self.eat_kw("with") {
                llm = Some(self.take_name()?.0);
            } else if self.eat_kw("model") {
                model = Some(self.take_string_raw()?);
            } else if self.eat_kw("think") {
                think = Some(self.take_string_raw()?);
            } else {
                break;
            }
        }

        let result = if self.eat_kind(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        Ok(ExprKind::Ask {
            prompt,
            llm,
            model,
            think,
            result,
        })
    }

    fn parse_inline_run(&mut self) -> PResult<ExprKind> {
        self.expect_kw("run")?;
        let token = self.peek().clone();
        let raw = self.take_string_raw()?;
        let command = self.parse_template(&raw, token.line)?;
        let result = if self.eat_kind(&TokenKind::Arrow) {
            Some(self.parse_type()?)
        } else {
            None
        };
        Ok(ExprKind::InlineRun { command, result })
    }

    fn parse_template(&mut self, raw: &str, line: usize) -> PResult<Template> {
        let chars: Vec<char> = raw.chars().collect();
        let len = chars.len();
        let mut parts = Vec::new();
        let mut text = String::new();
        let mut i = 0;

        while i < len {
            let ch = chars[i];
            if ch == '{' && i + 1 < len && chars[i + 1] == '{' {
                text.push('{');
                i += 2;
                continue;
            }
            if ch == '{' {
                let mut depth = 1usize;
                let mut j = i + 1;
                let mut in_string = false;
                let mut escaped = false;
                while j < len && depth > 0 {
                    let c = chars[j];
                    if in_string {
                        if escaped {
                            escaped = false;
                        } else if c == '\\' {
                            escaped = true;
                        } else if c == '"' {
                            in_string = false;
                        }
                    } else if c == '"' {
                        in_string = true;
                    } else if c == '{' {
                        depth += 1;
                    } else if c == '}' {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                    }
                    j += 1;
                }
                if depth != 0 {
                    return Err(Diagnostic::parse(
                        line,
                        1,
                        "unterminated interpolation in string",
                    ));
                }
                if !text.is_empty() {
                    parts.push(TemplatePart::Text(std::mem::take(&mut text)));
                }
                let inner: String = chars[i + 1..j].iter().collect();
                let expr = parse_expr_fragment(&inner, line)?;
                parts.push(TemplatePart::Expr(expr));
                i = j + 1;
            } else {
                text.push(ch);
                i += 1;
            }
        }
        if !text.is_empty() || parts.is_empty() {
            parts.push(TemplatePart::Text(text));
        }
        Ok(Template { parts })
    }
}

fn parse_expr_fragment(source: &str, line: usize) -> PResult<Expr> {
    let tokens = Lexer::new(source).lex()?;
    let mut parser = Parser::new(tokens, line);
    let mut expr = parser.parse_expr()?;
    expr.line = line;
    if !parser.at_eof() {
        return parser.error("unexpected token in interpolation");
    }
    Ok(expr)
}

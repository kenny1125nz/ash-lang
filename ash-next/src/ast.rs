#[derive(Debug, Clone, PartialEq)]
pub struct File {
    pub uses: Vec<UseDecl>,
    pub inputs: Vec<InputDecl>,
    pub types: Vec<TypeDecl>,
    pub interfaces: Vec<InterfaceDecl>,
    pub agents: Vec<AgentDecl>,
    pub llms: Vec<LlmDecl>,
    pub units: Vec<UnitDecl>,
    pub main_stmts: Vec<Stmt>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UseDecl {
    pub path: String,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct InputDecl {
    pub name: String,
    pub ty: Type,
    pub default: Option<Expr>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TypeDecl {
    Alias { name: String, ty: Type, line: usize },
    Like { name: String, fileref: String, line: usize },
}

impl TypeDecl {
    pub fn name(&self) -> &str {
        match self {
            TypeDecl::Alias { name, .. } | TypeDecl::Like { name, .. } => name,
        }
    }
    pub fn line(&self) -> usize {
        match self {
            TypeDecl::Alias { line, .. } | TypeDecl::Like { line, .. } => *line,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct InterfaceDecl {
    pub name: String,
    pub fields: Vec<Field>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Field {
    pub name: String,
    pub optional: bool,
    pub ty: Type,
    pub regex: Option<String>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Type {
    Text,
    Number,
    Bool,
    File,
    Dir,
    Nothing,
    List(Box<Type>),
    Object(Vec<Field>),
    Named(String),
    Word(String),
    Union(Vec<Type>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct AgentDecl {
    pub name: String,
    pub clauses: Vec<AgentClause>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AgentClause {
    Cli(String),
    Args(Vec<String>),
    Model(String),
    Think(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct LlmDecl {
    pub name: String,
    pub provider: String,
    pub model: Option<String>,
    pub think: Option<String>,
    pub line: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UnitKind {
    Code,
    Task,
    Flow,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Type,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ContractClause {
    Purpose { text: Template, line: usize },
    Eval {
        result_name: String,
        conditions: Vec<Cond>,
        line: usize,
    },
    Within { duration: String, line: usize },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Instruct {
    Text(Template),
    File(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Retry {
    pub count: u64,
    pub feedback_file: Option<String>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum OutputMode {
    Stdout,
    File(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct UnitDecl {
    pub kind: UnitKind,
    pub name: String,
    pub params: Vec<Param>,
    pub result: Option<Type>,
    pub contracts: Vec<ContractClause>,
    pub fallback: Option<String>,
    pub fallback_line: Option<usize>,
    pub retry: Option<Retry>,
    pub run: Option<Template>,
    pub output: Option<OutputMode>,
    pub instruct: Option<Instruct>,
    pub with: Option<String>,
    pub with_line: Option<usize>,
    pub model: Option<String>,
    pub think: Option<String>,
    pub statements: Vec<Stmt>,
    pub handler: Option<Handler>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Handler {
    pub name: Option<String>,
    pub body: Body,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Body {
    pub stmts: Vec<Stmt>,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Stmt {
    pub kind: StmtKind,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum StmtKind {
    Bind {
        name: String,
        expr: Expr,
        handler: Option<Handler>,
    },
    Return(Option<Expr>),
    Print(Template),
    Fail(Template),
    Done,
    Next,
    RecoverWith(Expr),
    If {
        cond: Cond,
        then_body: Body,
        else_ifs: Vec<(Cond, Body)>,
        else_body: Option<Body>,
    },
    When {
        expr: Expr,
        arms: Vec<(String, Body)>,
        else_body: Option<Body>,
    },
    ForEach {
        binding: Option<String>,
        var: String,
        list: Expr,
        body: Body,
    },
    UpTo {
        n: u64,
        body: Body,
        otherwise: Option<Body>,
    },
    Expr {
        expr: Expr,
        handler: Option<Handler>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Cond {
    Expr(Expr),
    Not(Box<Cond>),
    And(Box<Cond>, Box<Cond>),
    Or(Box<Cond>, Box<Cond>),
    Compare {
        left: Expr,
        op: CmpOp,
        right: Expr,
        line: usize,
    },
    IsEmpty {
        expr: Expr,
        negated: bool,
        line: usize,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CmpOp {
    Is,
    IsNot,
    Lt,
    Le,
    Gt,
    Ge,
    In,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Template {
    pub parts: Vec<TemplatePart>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TemplatePart {
    Text(String),
    Expr(Expr),
}

impl Template {
    pub fn plain_text(&self) -> Option<String> {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                TemplatePart::Text(text) => out.push_str(text),
                TemplatePart::Expr(_) => return None,
            }
        }
        Some(out)
    }

    pub fn raw_display(&self) -> String {
        let mut out = String::new();
        for part in &self.parts {
            match part {
                TemplatePart::Text(text) => out.push_str(text),
                TemplatePart::Expr(expr) => out.push_str(&format_expr(expr)),
            }
        }
        out
    }
}

fn format_expr(expr: &Expr) -> String {
    match &expr.kind {
        ExprKind::String(t) => format!("\"{}\"", t.raw_display()),
        ExprKind::Number(n) => n.clone(),
        ExprKind::Bool(b) => b.to_string(),
        ExprKind::Name(name) => name.clone(),
        ExprKind::Field(base, field) => format!("{}.{}", format_expr(base), field),
        ExprKind::Call { name, .. } => format!("{name}(...)"),
        ExprKind::InlineDo { .. } => "do ...".to_string(),
        ExprKind::Ask { .. } => "ask ...".to_string(),
        ExprKind::InlineRun { .. } => "run ...".to_string(),
        ExprKind::Record(_) => "{...}".to_string(),
        ExprKind::List(_) => "[...]".to_string(),
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Expr {
    pub kind: ExprKind,
    pub line: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ExprKind {
    String(Template),
    Number(String),
    Bool(bool),
    List(Vec<Expr>),
    Record(Vec<(String, Expr)>),
    Name(String),
    Field(Box<Expr>, String),
    Call {
        name: String,
        args: Vec<Arg>,
    },
    InlineDo {
        prompt: Prompt,
        with: Option<String>,
        model: Option<String>,
        think: Option<String>,
        result: Option<Type>,
    },
    Ask {
        prompt: Prompt,
        llm: Option<String>,
        model: Option<String>,
        think: Option<String>,
        result: Option<Type>,
    },
    InlineRun {
        command: Template,
        result: Option<Type>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub enum Prompt {
    Text(Template),
    File(String),
}

#[derive(Debug, Clone, PartialEq)]
pub struct Arg {
    pub name: Option<String>,
    pub value: Expr,
}

use crate::ast::*;
use crate::diag::Diagnostic;
use crate::parser::parse_file;
use regex::Regex;
use serde_json::Value;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq)]
pub enum Ty {
    Text,
    Number,
    Bool,
    File,
    Dir,
    Nothing,
    List(Box<Ty>),
    Record(Vec<RecField>),
    ClosedSet(Vec<String>),
    Union(Vec<Ty>),
    Optional(Box<Ty>),
    Unknown,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecField {
    pub name: String,
    pub ty: Ty,
    pub optional: bool,
}

#[derive(Debug, Clone)]
enum TypeDef {
    Alias(Type),
    Like(String),
    Interface(Vec<Field>),
}

#[derive(Debug, Clone)]
struct UnitSig {
    #[allow(dead_code)]
    kind: UnitKind,
    params: Vec<(String, Type)>,
    result: Option<Type>,
}

#[derive(Debug, Clone, Default)]
struct Env {
    scopes: Vec<HashMap<String, Ty>>,
    narrowed: HashSet<String>,
    collecting: bool,
    failed_binding: Option<String>,
}

impl Env {
    fn root() -> Self {
        Self {
            scopes: vec![HashMap::new()],
            narrowed: HashSet::new(),
            collecting: false,
            failed_binding: None,
        }
    }

    fn push(&mut self) {
        self.scopes.push(HashMap::new());
    }

    fn pop(&mut self) {
        if self.scopes.len() > 1 {
            self.scopes.pop();
        }
    }

    fn bind(&mut self, name: String, ty: Ty) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name, ty);
        }
    }

    fn declared_in_current(&self, name: &str) -> bool {
        self.scopes
            .last()
            .map(|scope| scope.contains_key(name))
            .unwrap_or(false)
    }

    fn lookup(&self, name: &str) -> Option<Ty> {
        for scope in self.scopes.iter().rev() {
            if let Some(ty) = scope.get(name) {
                return Some(ty.clone());
            }
        }
        None
    }
}

pub fn check_source(source: &str, base: Option<&Path>) -> Result<File, Vec<Diagnostic>> {
    let file = parse_file(source).map_err(|diag| vec![diag])?;
    check_parsed(file, base.map(|p| p.to_path_buf()))
}

pub fn check_file(path: &Path) -> Result<File, Vec<Diagnostic>> {
    let file = load_combined(path)?;
    let base = path.parent().map(|p| p.to_path_buf());
    check_parsed(file, base)
}

fn load_combined(path: &Path) -> Result<File, Vec<Diagnostic>> {
    let mut visited = HashSet::new();
    let mut diags = Vec::new();
    let file = load_one(path, true, &mut visited, &mut diags)?;
    if !diags.is_empty() {
        return Err(diags);
    }
    Ok(file)
}

fn empty_file() -> File {
    File {
        uses: Vec::new(),
        inputs: Vec::new(),
        types: Vec::new(),
        interfaces: Vec::new(),
        agents: Vec::new(),
        llms: Vec::new(),
        units: Vec::new(),
        main_stmts: Vec::new(),
    }
}

fn load_one(
    path: &Path,
    is_root: bool,
    visited: &mut HashSet<PathBuf>,
    diags: &mut Vec<Diagnostic>,
) -> Result<File, Vec<Diagnostic>> {
    let canonical = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if !visited.insert(canonical) {
        return Ok(empty_file());
    }
    let source = fs::read_to_string(path).map_err(|err| {
        vec![Diagnostic::new(
            "E_IO",
            format!("failed to read {}: {err}", path.display()),
            1,
            1,
        )]
    })?;
    let mut file = parse_file(&source).map_err(|diag| vec![diag])?;
    let base = path.parent().map(|p| p.to_path_buf());

    let mut type_names: HashSet<String> = file
        .types
        .iter()
        .map(|decl| decl.name().to_string())
        .chain(file.interfaces.iter().map(|decl| decl.name.clone()))
        .collect();
    let mut agent_names: HashSet<String> = file
        .agents
        .iter()
        .map(|agent| agent.name.clone())
        .collect();
    let mut llm_names: HashSet<String> = file
        .llms
        .iter()
        .map(|llm| llm.name.clone())
        .collect();
    let mut unit_names: HashSet<String> = file
        .units
        .iter()
        .map(|unit| unit.name.clone())
        .collect();

    let uses = file.uses.clone();
    for use_decl in uses {
        let full = match &base {
            Some(base) => base.join(&use_decl.path),
            None => PathBuf::from(&use_decl.path),
        };
        if !full.exists() {
            diags.push(Diagnostic::new(
                "E_IO",
                format!("use file not found: {}", full.display()),
                use_decl.line,
                1,
            ));
            continue;
        }
        let imported = load_one(&full, false, visited, diags)?;
        for decl in &imported.types {
            let name = decl.name().to_string();
            if !type_names.insert(name.clone()) {
                diags.push(Diagnostic::new(
                    "E_DUPLICATE_DECLARATION",
                    format!("duplicate type declaration `{name}`"),
                    use_decl.line,
                    1,
                ));
            }
        }
        for iface in &imported.interfaces {
            if !type_names.insert(iface.name.clone()) {
                diags.push(Diagnostic::new(
                    "E_DUPLICATE_DECLARATION",
                    format!("duplicate type declaration `{}`", iface.name),
                    use_decl.line,
                    1,
                ));
            }
        }
        for agent in &imported.agents {
            if !agent_names.insert(agent.name.clone()) || llm_names.contains(&agent.name) {
                diags.push(Diagnostic::new(
                    "E_DUPLICATE_DECLARATION",
                    format!("duplicate agent declaration `{}`", agent.name),
                    use_decl.line,
                    1,
                ));
            }
        }
        for llm in &imported.llms {
            if !llm_names.insert(llm.name.clone()) || agent_names.contains(&llm.name) {
                diags.push(Diagnostic::new(
                    "E_DUPLICATE_DECLARATION",
                    format!("duplicate llm declaration `{}`", llm.name),
                    use_decl.line,
                    1,
                ));
            }
        }
        for unit in &imported.units {
            if !unit_names.insert(unit.name.clone()) {
                diags.push(Diagnostic::new(
                    "E_DUPLICATE_DECLARATION",
                    format!("duplicate unit declaration `{}`", unit.name),
                    use_decl.line,
                    1,
                ));
            }
        }
        file.types.extend(imported.types);
        file.interfaces.extend(imported.interfaces);
        file.agents.extend(imported.agents);
        file.llms.extend(imported.llms);
        file.units.extend(imported.units);
    }

    if !is_root {
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("main")
            .to_string();
        if let Some(pos) = file
            .units
            .iter()
            .position(|unit| unit.kind == UnitKind::Flow && unit.name == "main")
        {
            let mut main_flow = file.units.remove(pos);
            main_flow.name = stem;
            for input in &file.inputs {
                if !main_flow.params.iter().any(|p| p.name == input.name) {
                    main_flow.params.push(Param {
                        name: input.name.clone(),
                        ty: input.ty.clone(),
                        line: input.line,
                    });
                }
            }
            file.units.push(main_flow);
        } else if !file.main_stmts.is_empty() {
            let params = file
                .inputs
                .iter()
                .map(|input| Param {
                    name: input.name.clone(),
                    ty: input.ty.clone(),
                    line: input.line,
                })
                .collect();
            file.units.push(UnitDecl {
                kind: UnitKind::Flow,
                name: stem,
                params,
                result: None,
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
                statements: file.main_stmts.clone(),
                handler: None,
                line: 1,
            });
            file.main_stmts.clear();
        }
    }

    Ok(file)
}

pub fn check_parsed(file: File, base: Option<PathBuf>) -> Result<File, Vec<Diagnostic>> {
    let mut checker = Checker::new(file, base);
    checker.run();
    if checker.diags.is_empty() {
        Ok(checker.file)
    } else {
        Err(checker.diags)
    }
}

struct Checker {
    file: File,
    base: Option<PathBuf>,
    diags: Vec<Diagnostic>,
    type_defs: HashMap<String, TypeDef>,
    agents: HashSet<String>,
    llms: HashSet<String>,
    unit_sigs: HashMap<String, UnitSig>,
    like_cache: HashMap<String, Ty>,
}

impl Checker {
    fn new(file: File, base: Option<PathBuf>) -> Self {
        let mut type_defs = HashMap::new();
        for decl in &file.types {
            match decl {
                TypeDecl::Alias { name, ty, .. } => {
                    type_defs.insert(name.clone(), TypeDef::Alias(ty.clone()));
                }
                TypeDecl::Like { name, fileref, .. } => {
                    type_defs.insert(name.clone(), TypeDef::Like(fileref.clone()));
                }
            }
        }
        for decl in &file.interfaces {
            type_defs.insert(
                decl.name.clone(),
                TypeDef::Interface(decl.fields.clone()),
            );
        }

        let mut agents = HashSet::new();
        agents.insert("echo".to_string());
        for agent in &file.agents {
            agents.insert(agent.name.clone());
        }

        let mut llms = HashSet::new();
        for llm in &file.llms {
            llms.insert(llm.name.clone());
        }

        let mut unit_sigs = HashMap::new();
        for unit in &file.units {
            unit_sigs.insert(
                unit.name.clone(),
                UnitSig {
                    kind: unit.kind,
                    params: unit
                        .params
                        .iter()
                        .map(|p| (p.name.clone(), p.ty.clone()))
                        .collect(),
                    result: unit.result.clone(),
                },
            );
        }

        Self {
            file,
            base,
            diags: Vec::new(),
            type_defs,
            agents,
            llms,
            unit_sigs,
            like_cache: HashMap::new(),
        }
    }

    fn emit(&mut self, code: &str, line: usize, message: impl Into<String>) {
        self.diags
            .push(Diagnostic::new(code, message, line.max(1), 1));
    }

    fn run(&mut self) {
        self.check_duplicate_declarations();
        self.validate_agents();
        self.validate_llms();
        self.validate_type_decls();
        self.check_inputs();
        self.check_units();
        self.check_main_stmts();
        self.check_fallbacks_and_cycles();
    }

    fn check_duplicate_declarations(&mut self) {
        let mut type_entries: Vec<(String, usize)> = Vec::new();
        for decl in &self.file.types {
            type_entries.push((decl.name().to_string(), decl.line()));
        }
        for decl in &self.file.interfaces {
            type_entries.push((decl.name.clone(), decl.line));
        }
        type_entries.sort_by_key(|(_, line)| *line);
        let mut seen = HashSet::new();
        for (name, line) in type_entries {
            if !seen.insert(name.clone()) {
                self.emit(
                    "E_DUPLICATE_DECLARATION",
                    line,
                    format!("duplicate type declaration `{name}`"),
                );
            }
        }

        let mut seen_units = HashSet::new();
        let units: Vec<(String, usize)> = self
            .file
            .units
            .iter()
            .map(|u| (u.name.clone(), u.line))
            .collect();
        for (name, line) in units {
            if !seen_units.insert(name.clone()) {
                self.emit(
                    "E_DUPLICATE_DECLARATION",
                    line,
                    format!("duplicate unit declaration `{name}`"),
                );
            }
        }

        let mut seen_agents = HashSet::new();
        let agents: Vec<(String, usize)> = self
            .file
            .agents
            .iter()
            .map(|a| (a.name.clone(), a.line))
            .collect();
        for (name, line) in agents {
            if !seen_agents.insert(name.clone()) {
                self.emit(
                    "E_DUPLICATE_DECLARATION",
                    line,
                    format!("duplicate agent declaration `{name}`"),
                );
            }
        }

        let mut seen_llms = HashSet::new();
        let llms: Vec<(String, usize)> = self
            .file
            .llms
            .iter()
            .map(|l| (l.name.clone(), l.line))
            .collect();
        for (name, line) in llms {
            if !seen_llms.insert(name.clone()) || seen_agents.contains(&name) {
                self.emit(
                    "E_DUPLICATE_DECLARATION",
                    line,
                    format!("duplicate llm declaration `{name}`"),
                );
            }
        }
    }

    fn validate_llms(&mut self) {
        let llms = self.file.llms.clone();
        for llm in llms {
            if llm.provider.trim().is_empty()
                || !llm.provider.chars().any(|ch| ch.is_ascii_alphanumeric())
            {
                self.emit(
                    "E_LLM_MISSING_PROVIDER",
                    llm.line,
                    format!("llm `{}` requires a valid `provider` clause", llm.name),
                );
            }
        }
    }

    fn validate_agents(&mut self) {
        let agents = self.file.agents.clone();
        for agent in agents {
            let has_cli = agent
                .clauses
                .iter()
                .any(|clause| matches!(clause, AgentClause::Cli(_)));
            if !has_cli {
                self.emit(
                    "E_AGENT_MISSING_CLI",
                    agent.line,
                    format!("agent `{}` requires a `cli` clause", agent.name),
                );
            }
        }
    }

    fn validate_type_decls(&mut self) {
        let types = self.file.types.clone();
        for decl in &types {
            match decl {
                TypeDecl::Alias { ty, line, .. } => self.validate_type_ast(ty, *line),
                TypeDecl::Like { fileref, line, .. } => {
                    let _ = self.resolve_like(fileref, *line);
                }
            }
        }
        let interfaces = self.file.interfaces.clone();
        for interface in &interfaces {
            for field in &interface.fields {
                self.validate_type_ast(&field.ty, field.line);
                self.validate_field_regex(field);
            }
        }
    }

    fn validate_type_ast(&mut self, ty: &Type, line: usize) {
        match ty {
            Type::Text | Type::Number | Type::Bool | Type::File | Type::Dir | Type::Nothing => {}
            Type::Word(_) => {}
            Type::Named(name) => {
                if !self.type_defs.contains_key(name) && name != "Failure" {
                    self.emit(
                        "E_UNKNOWN_TYPE",
                        line,
                        format!("unknown type `{name}`"),
                    );
                }
            }
            Type::List(inner) => self.validate_type_ast(inner, line),
            Type::Object(fields) => {
                for field in fields {
                    self.validate_type_ast(&field.ty, field.line.max(line));
                    self.validate_field_regex(field);
                }
            }
            Type::Union(members) => {
                for member in members {
                    self.validate_type_ast(member, line);
                }
            }
        }
    }

    fn validate_field_regex(&mut self, field: &Field) {
        let Some(pattern) = &field.regex else {
            return;
        };
        if !self.type_is_text_file_dir(&field.ty) {
            self.emit(
                "E_REGEX_FIELD_TYPE",
                field.line,
                format!(
                    "field validation regex is not allowed on field `{}` of this type",
                    field.name
                ),
            );
            return;
        }
        if let Err(err) = Regex::new(pattern) {
            self.emit(
                "E_REGEX_INVALID",
                field.line,
                format!("invalid regex on field `{}`: {err}", field.name),
            );
        }
    }

    fn type_is_text_file_dir(&self, ty: &Type) -> bool {
        match ty {
            Type::Text | Type::File | Type::Dir => true,
            Type::Named(name) => match self.type_defs.get(name) {
                Some(TypeDef::Alias(inner)) => self.type_is_text_file_dir(inner),
                Some(TypeDef::Interface(_)) => true,
                _ => false,
            },
            _ => false,
        }
    }

    fn check_inputs(&mut self) {
        let inputs = self.file.inputs.clone();
        for input in inputs {
            self.validate_type_ast(&input.ty, input.line);
            if let Some(default) = &input.default {
                let expected = self.resolve_ty(&input.ty);
                let env = Env::root();
                self.check_expr(default, &env, Some(&expected));
            }
        }
    }

    fn input_types(&mut self) -> Vec<(String, Ty)> {
        let inputs = self.file.inputs.clone();
        let mut result = Vec::new();
        for input in inputs {
            let ty = self.resolve_ty(&input.ty);
            result.push((input.name, ty));
        }
        result
    }

    fn check_units(&mut self) {
        let units = self.file.units.clone();
        let inputs = self.input_types();
        for unit in units {
            self.validate_unit_signature(&unit);
            let mut env = Env::root();
            for param in &unit.params {
                let ty = self.resolve_ty(&param.ty);
                env.bind(param.name.clone(), ty);
            }
            if unit.kind == UnitKind::Flow {
                for (name, ty) in &inputs {
                    if env.lookup(name).is_none() {
                        env.bind(name.clone(), ty.clone());
                    }
                }
            }

            self.check_contracts(&unit, &env);

            match unit.kind {
                UnitKind::Code => {
                    if let Some(run) = &unit.run {
                        self.check_template(run, &env);
                    }
                }
                UnitKind::Task => {
                    if unit.instruct.is_none() {
                        self.emit(
                            "E_TASK_MISSING_INSTRUCT",
                            unit.line,
                            format!("task `{}` requires an `instruct` clause", unit.name),
                        );
                    } else if let Some(Instruct::Text(template)) = &unit.instruct {
                        self.check_template(template, &env);
                    }
                    if let Some(agent_name) = &unit.with {
                        if !self.agents.contains(agent_name) {
                            self.emit(
                                "E_UNKNOWN_AGENT",
                                unit.with_line.unwrap_or(unit.line),
                                format!("unknown agent `{agent_name}`"),
                            );
                        }
                    }
                }
                UnitKind::Flow => {
                    let result_ty = unit
                        .result
                        .as_ref()
                        .map(|ty| self.resolve_ty(ty))
                        .unwrap_or(Ty::Nothing);
                    let mut flow_env = env.clone();
                    self.check_stmts(&unit.statements, &mut flow_env, &result_ty);
                    if let Some(handler) = &unit.handler {
                        self.check_handler(handler, flow_env.clone(), None, &result_ty);
                    }
                    if !matches!(result_ty, Ty::Nothing | Ty::Unknown)
                        && !always_returns_stmts(&unit.statements)
                    {
                        self.emit(
                            "E_MISSING_RETURN",
                            unit.line,
                            format!(
                                "flow `{}` can finish without returning a value",
                                unit.name
                            ),
                        );
                    }
                }
            }
        }
    }

    fn validate_unit_signature(&mut self, unit: &UnitDecl) {
        for param in &unit.params {
            self.validate_type_ast(&param.ty, param.line);
        }
        if let Some(result) = &unit.result {
            self.validate_type_ast(result, unit.line);
        }
    }

    fn check_contracts(&mut self, unit: &UnitDecl, env: &Env) {
        let contracts = unit.contracts.clone();
        for contract in contracts {
            match contract {
                ContractClause::Purpose { text, .. } => self.check_template(&text, env),
                ContractClause::Eval {
                    result_name,
                    conditions,
                    ..
                } => {
                    if let Some(line) = conditions.iter().find_map(cond_disallowed_line) {
                        self.emit(
                            "E_EVAL_NOT_DETERMINISTIC",
                            line,
                            "`eval` may contain only built-in logic",
                        );
                    }
                    let result_ty = unit
                        .result
                        .as_ref()
                        .map(|ty| self.resolve_ty(ty))
                        .unwrap_or(Ty::Nothing);
                    let mut eval_env = env.clone();
                    eval_env.push();
                    eval_env.bind(result_name.clone(), result_ty);
                    for cond in &conditions {
                        self.check_cond(cond, &eval_env);
                    }
                }
                ContractClause::Within { .. } => {}
            }
        }
    }

    fn check_main_stmts(&mut self) {
        let stmts = self.file.main_stmts.clone();
        let inputs = self.input_types();
        let mut env = Env::root();
        for (name, ty) in inputs {
            env.bind(name, ty);
        }
        self.check_stmts(&stmts, &mut env, &Ty::Nothing);
    }

    fn check_stmts(&mut self, stmts: &[Stmt], env: &mut Env, result_ty: &Ty) {
        for stmt in stmts {
            self.check_stmt(stmt, env, result_ty);
        }
    }

    fn check_stmt(&mut self, stmt: &Stmt, env: &mut Env, result_ty: &Ty) {
        match &stmt.kind {
            StmtKind::Bind {
                name,
                expr,
                handler,
            } => {
                let expr_ty = self.check_expr(expr, env, None);
                if let Some(handler) = handler {
                    self.check_handler(handler, env.clone(), Some(name.clone()), result_ty);
                }
                if env.declared_in_current(name) {
                    self.emit(
                        "E_DUPLICATE_BINDING",
                        stmt.line,
                        format!("`{name}` is already bound in this scope"),
                    );
                } else {
                    env.bind(name.clone(), expr_ty);
                }
            }
            StmtKind::Return(value) => {
                if let Some(expr) = value {
                    let expected = if matches!(result_ty, Ty::Nothing | Ty::Unknown) {
                        None
                    } else {
                        Some(result_ty)
                    };
                    self.check_expr(expr, env, expected);
                }
            }
            StmtKind::Print(template) => self.check_template(template, env),
            StmtKind::Fail(template) => self.check_template(template, env),
            StmtKind::Done => {}
            StmtKind::Next => {
                if env.collecting {
                    self.emit(
                        "E_NEXT_IN_COLLECT",
                        stmt.line,
                        "`next` cannot skip an element of a collecting loop",
                    );
                }
            }
            StmtKind::RecoverWith(expr) => {
                self.check_expr(expr, env, None);
            }
            StmtKind::If {
                cond,
                then_body,
                else_ifs,
                else_body,
            } => {
                self.check_cond(cond, env);
                let (then_narrow, else_narrow) = narrowing_for_cond(cond);
                let mut then_env = env.clone();
                for path in then_narrow {
                    then_env.narrowed.insert(path);
                }
                self.check_body(then_body, &mut then_env, result_ty);

                let mut current_else_env = env.clone();
                for path in &else_narrow {
                    current_else_env.narrowed.insert(path.clone());
                }
                for (else_cond, body) in else_ifs {
                    self.check_cond(else_cond, &current_else_env);
                    let (then_n, else_n) = narrowing_for_cond(else_cond);
                    let mut branch_env = current_else_env.clone();
                    for path in then_n {
                        branch_env.narrowed.insert(path);
                    }
                    self.check_body(body, &mut branch_env, result_ty);
                    for path in else_n {
                        current_else_env.narrowed.insert(path);
                    }
                }
                if let Some(body) = else_body {
                    self.check_body(body, &mut current_else_env, result_ty);
                }
            }
            StmtKind::When {
                expr,
                arms,
                else_body,
            } => {
                let expr_ty = self.check_expr(expr, env, None);
                if else_body.is_none() {
                    if let Ty::ClosedSet(members) = &expr_ty {
                        let covered: HashSet<&str> =
                            arms.iter().map(|(word, _)| word.as_str()).collect();
                        if members.iter().any(|m| !covered.contains(m.as_str())) {
                            self.emit(
                                "E_WHEN_NOT_EXHAUSTIVE",
                                stmt.line,
                                "`when` must cover every member or have an `else`",
                            );
                        }
                    }
                }
                for (_, body) in arms {
                    let mut arm_env = env.clone();
                    self.check_body(body, &mut arm_env, result_ty);
                }
                if let Some(body) = else_body {
                    let mut else_env = env.clone();
                    self.check_body(body, &mut else_env, result_ty);
                }
            }
            StmtKind::ForEach {
                binding,
                var,
                list,
                body,
            } => {
                let list_ty = self.check_expr(list, env, None);
                let elem_ty = match list_ty {
                    Ty::List(inner) => *inner,
                    _ => Ty::Unknown,
                };
                let collecting = binding.is_some();
                let mut body_env = env.clone();
                body_env.collecting = collecting || env.collecting;
                body_env.push();
                body_env.bind(var.clone(), elem_ty);
                let body_result = infer_body_hint(self, body, &body_env);
                self.check_body_with_env(body, &mut body_env, result_ty);
                body_env.pop();
                if let Some(binding) = binding {
                    let loop_ty = Ty::List(Box::new(body_result));
                    if env.declared_in_current(binding) {
                        self.emit(
                            "E_DUPLICATE_BINDING",
                            stmt.line,
                            format!("`{binding}` is already bound in this scope"),
                        );
                    } else {
                        env.bind(binding.clone(), loop_ty);
                    }
                }
            }
            StmtKind::UpTo {
                body, otherwise, ..
            } => {
                let mut body_env = env.clone();
                self.check_body(body, &mut body_env, result_ty);
                if let Some(otherwise) = otherwise {
                    let mut other_env = env.clone();
                    self.check_body(otherwise, &mut other_env, result_ty);
                }
            }
            StmtKind::Expr { expr, handler } => {
                self.check_expr(expr, env, None);
                if let Some(handler) = handler {
                    self.check_handler(handler, env.clone(), None, result_ty);
                }
            }
        }
    }

    fn check_body(&mut self, body: &Body, env: &mut Env, result_ty: &Ty) {
        let mut child = env.clone();
        child.push();
        self.check_stmts(&body.stmts, &mut child, result_ty);
        child.pop();
    }

    fn check_body_with_env(&mut self, body: &Body, env: &mut Env, result_ty: &Ty) {
        self.check_stmts(&body.stmts, env, result_ty);
    }

    fn check_handler(
        &mut self,
        handler: &Handler,
        mut env: Env,
        failed_binding: Option<String>,
        result_ty: &Ty,
    ) {
        env.push();
        if let Some(name) = &handler.name {
            env.bind(name.clone(), failure_ty());
        }
        if let Some(failed) = failed_binding {
            env.failed_binding = Some(failed);
        }
        self.check_stmts(&handler.body.stmts, &mut env, result_ty);
        env.pop();
    }

    fn check_cond(&mut self, cond: &Cond, env: &Env) {
        match cond {
            Cond::Expr(expr) => {
                self.check_expr(expr, env, Some(&Ty::Bool));
            }
            Cond::Not(inner) => self.check_cond(inner, env),
            Cond::And(left, right) | Cond::Or(left, right) => {
                self.check_cond(left, env);
                self.check_cond(right, env);
            }
            Cond::Compare {
                left, op, right, ..
            } => {
                let left_ty = self.check_expr(left, env, None);
                let expected = if matches!(op, CmpOp::Is | CmpOp::IsNot)
                    && matches!(left_ty, Ty::ClosedSet(_))
                {
                    Some(&left_ty)
                } else {
                    None
                };
                self.check_expr(right, env, expected);
            }
            Cond::IsEmpty { expr, .. } => {
                self.check_expr(expr, env, None);
            }
        }
    }

    fn check_template(&mut self, template: &Template, env: &Env) {
        for part in &template.parts {
            if let TemplatePart::Expr(expr) = part {
                self.check_expr(expr, env, None);
            }
        }
    }

    fn check_expr(&mut self, expr: &Expr, env: &Env, expected: Option<&Ty>) -> Ty {
        let ty = match &expr.kind {
            ExprKind::String(template) => {
                self.check_template(template, env);
                Ty::Text
            }
            ExprKind::Number(_) => Ty::Number,
            ExprKind::Bool(_) => Ty::Bool,
            ExprKind::List(items) => {
                let elem_expected = match expected {
                    Some(Ty::List(inner)) => Some(inner.as_ref()),
                    _ => None,
                };
                let mut elem_ty = None;
                for item in items {
                    let ty = self.check_expr(item, env, elem_expected);
                    if elem_ty.is_none() {
                        elem_ty = Some(ty);
                    }
                }
                Ty::List(Box::new(elem_ty.unwrap_or(Ty::Unknown)))
            }
            ExprKind::Record(fields) => {
                let expected_fields = match expected {
                    Some(Ty::Record(rec)) => Some(rec),
                    _ => None,
                };
                let mut out = Vec::new();
                for (name, value) in fields {
                    let field_expected = expected_fields
                        .and_then(|rec| rec.iter().find(|f| &f.name == name))
                        .map(|f| f.ty.clone());
                    let ty = self.check_expr(value, env, field_expected.as_ref());
                    out.push(RecField {
                        name: name.clone(),
                        ty,
                        optional: false,
                    });
                }
                Ty::Record(out)
            }
            ExprKind::Name(name) => {
                if let Some(ty) = env.lookup(name) {
                    ty
                } else if let Some(Ty::ClosedSet(words)) = expected {
                    if words.iter().any(|w| w == name) {
                        expected.cloned().unwrap()
                    } else {
                        self.emit_unknown_name_or_failed(expr, env, name);
                        Ty::Unknown
                    }
                } else {
                    self.emit_unknown_name_or_failed(expr, env, name);
                    Ty::Unknown
                }
            }
            ExprKind::Field(base, field) => {
                let base_ty = self.check_expr(base, env, None);
                match base_ty {
                    Ty::Record(fields) => {
                        if let Some(f) = fields.iter().find(|f| &f.name == field) {
                            if f.optional {
                                Ty::Optional(Box::new(f.ty.clone()))
                            } else {
                                f.ty.clone()
                            }
                        } else {
                            self.emit(
                                "E_UNKNOWN_FIELD",
                                expr.line,
                                format!("unknown field `{field}`"),
                            );
                            Ty::Unknown
                        }
                    }
                    Ty::Optional(inner) => match *inner {
                        Ty::Record(fields) => {
                            if let Some(f) = fields.iter().find(|f| &f.name == field) {
                                if f.optional {
                                    Ty::Optional(Box::new(f.ty.clone()))
                                } else {
                                    f.ty.clone()
                                }
                            } else {
                                self.emit(
                                    "E_UNKNOWN_FIELD",
                                    expr.line,
                                    format!("unknown field `{field}`"),
                                );
                                Ty::Unknown
                            }
                        }
                        _ => Ty::Unknown,
                    },
                    Ty::Unknown => Ty::Unknown,
                    _ => {
                        self.emit(
                            "E_UNKNOWN_FIELD",
                            expr.line,
                            format!("unknown field `{field}`"),
                        );
                        Ty::Unknown
                    }
                }
            }
            ExprKind::Call { name, args } => {
                if self.agents.contains(name) {
                    self.emit(
                        "E_AGENT_NOT_CALLABLE",
                        expr.line,
                        format!("agent `{name}` cannot be called as a unit"),
                    );
                    Ty::Unknown
                } else if self.llms.contains(name) {
                    self.emit(
                        "E_LLM_NOT_CALLABLE",
                        expr.line,
                        format!("llm `{name}` cannot be called as a unit"),
                    );
                    Ty::Unknown
                } else if let Some(sig) = self.unit_sigs.get(name).cloned() {
                    for (index, arg) in args.iter().enumerate() {
                        let param_ast = match &arg.name {
                            Some(named) => sig
                                .params
                                .iter()
                                .find(|(param, _)| param == named)
                                .map(|(_, ty)| ty.clone()),
                            None => sig.params.get(index).map(|(_, ty)| ty.clone()),
                        };
                        let param_ty = param_ast.map(|ty| self.resolve_ty(&ty));
                        self.check_expr(&arg.value, env, param_ty.as_ref());
                    }
                    match sig.result {
                        Some(result) => self.resolve_ty(&result),
                        None => Ty::Nothing,
                    }
                } else {
                    self.emit(
                        "E_UNKNOWN_NAME",
                        expr.line,
                        format!("unknown name `{name}`"),
                    );
                    Ty::Unknown
                }
            }
            ExprKind::InlineDo {
                prompt,
                with,
                result,
                ..
            } => {
                if let Prompt::Text(template) = prompt {
                    self.check_template(template, env);
                }
                if let Some(agent_name) = with {
                    if !self.agents.contains(agent_name) {
                        self.emit(
                            "E_UNKNOWN_AGENT",
                            expr.line,
                            format!("unknown agent `{agent_name}`"),
                        );
                    }
                }
                match result {
                    Some(ty) => {
                        self.validate_type_ast(ty, expr.line);
                        self.resolve_ty(ty)
                    }
                    None => Ty::Nothing,
                }
            }
            ExprKind::Ask {
                prompt,
                llm,
                result,
                ..
            } => {
                if let Prompt::Text(template) = prompt {
                    self.check_template(template, env);
                }
                match llm {
                    Some(name) => {
                        if !self.llms.contains(name) {
                            self.emit(
                                "E_UNKNOWN_LLM",
                                expr.line,
                                format!("unknown llm `{name}`"),
                            );
                        }
                    }
                    None => {
                        self.emit(
                            "E_ASK_MISSING_LLM",
                            expr.line,
                            "`ask` requires `with <llm>`",
                        );
                    }
                }
                match result {
                    Some(ty) => {
                        self.validate_type_ast(ty, expr.line);
                        self.resolve_ty(ty)
                    }
                    None => Ty::Text,
                }
            }
            ExprKind::InlineRun { command, result } => {
                self.check_template(command, env);
                match result {
                    Some(ty) => {
                        self.validate_type_ast(ty, expr.line);
                        self.resolve_ty(ty)
                    }
                    None => Ty::Nothing,
                }
            }
        };

        if let Ty::Optional(inner) = &ty {
            if let Some(expected) = expected {
                if !matches!(expected, Ty::Optional(_) | Ty::Unknown | Ty::Nothing) {
                    if let Some(path) = expr_path(expr) {
                        if env.narrowed.contains(&path) {
                            return (**inner).clone();
                        }
                    }
                    self.emit(
                        "E_OPTIONAL_NOT_CHECKED",
                        expr.line,
                        "optional value used where a non-empty value is required",
                    );
                    return (**inner).clone();
                }
            }
        }
        ty
    }

    fn emit_unknown_name_or_failed(&mut self, expr: &Expr, env: &Env, name: &str) {
        if env.failed_binding.as_deref() == Some(name) {
            self.emit(
                "E_FAILED_BINDING_SCOPE",
                expr.line,
                format!("failed binding `{name}` is not in scope in its handler"),
            );
        } else {
            self.emit(
                "E_UNKNOWN_NAME",
                expr.line,
                format!("unknown name `{name}`"),
            );
        }
    }

    fn resolve_ty(&mut self, ty: &Type) -> Ty {
        match ty {
            Type::Text => Ty::Text,
            Type::Number => Ty::Number,
            Type::Bool => Ty::Bool,
            Type::File => Ty::File,
            Type::Dir => Ty::Dir,
            Type::Nothing => Ty::Nothing,
            Type::Word(word) => Ty::ClosedSet(vec![word.clone()]),
            Type::List(inner) => Ty::List(Box::new(self.resolve_ty(inner))),
            Type::Object(fields) => {
                let mut rec = Vec::new();
                for field in fields {
                    rec.push(RecField {
                        name: field.name.clone(),
                        ty: self.resolve_ty(&field.ty),
                        optional: field.optional,
                    });
                }
                Ty::Record(rec)
            }
            Type::Named(name) => self.resolve_named(name),
            Type::Union(members) => {
                if members.iter().all(|m| matches!(m, Type::Word(_))) {
                    let words = members
                        .iter()
                        .filter_map(|m| match m {
                            Type::Word(w) => Some(w.clone()),
                            _ => None,
                        })
                        .collect();
                    Ty::ClosedSet(words)
                } else {
                    let resolved = members.iter().map(|m| self.resolve_ty(m)).collect();
                    Ty::Union(resolved)
                }
            }
        }
    }

    fn resolve_named(&mut self, name: &str) -> Ty {
        if name == "Failure" {
            return failure_ty();
        }
        match self.type_defs.get(name).cloned() {
            Some(TypeDef::Alias(ty)) => self.resolve_ty(&ty),
            Some(TypeDef::Like(path)) => self.resolve_like(&path, 1),
            Some(TypeDef::Interface(fields)) => {
                let mut rec = Vec::new();
                for field in fields {
                    rec.push(RecField {
                        name: field.name.clone(),
                        ty: self.resolve_ty(&field.ty),
                        optional: field.optional,
                    });
                }
                Ty::Record(rec)
            }
            None => Ty::Unknown,
        }
    }

    fn resolve_like(&mut self, path: &str, line: usize) -> Ty {
        if let Some(cached) = self.like_cache.get(path) {
            return cached.clone();
        }
        let full = match &self.base {
            Some(base) => base.join(path),
            None => PathBuf::from(path),
        };
        let content = match fs::read_to_string(&full) {
            Ok(content) => content,
            Err(err) => {
                self.emit(
                    "E_LIKE_ERROR",
                    line,
                    format!("failed to read sample `{}`: {err}", full.display()),
                );
                self.like_cache.insert(path.to_string(), Ty::Unknown);
                return Ty::Unknown;
            }
        };
        let value: Value = match serde_json::from_str(&content) {
            Ok(value) => value,
            Err(err) => {
                self.emit(
                    "E_LIKE_ERROR",
                    line,
                    format!("invalid sample JSON `{}`: {err}", full.display()),
                );
                self.like_cache.insert(path.to_string(), Ty::Unknown);
                return Ty::Unknown;
            }
        };
        match infer_json(&value) {
            Ok(ty) => {
                self.like_cache.insert(path.to_string(), ty.clone());
                ty
            }
            Err(message) => {
                self.emit(
                    "E_LIKE_ERROR",
                    line,
                    format!("cannot infer type from `{}`: {message}", full.display()),
                );
                self.like_cache.insert(path.to_string(), Ty::Unknown);
                Ty::Unknown
            }
        }
    }

    fn check_fallbacks_and_cycles(&mut self) {
        let units = self.file.units.clone();
        let code_task: HashMap<String, UnitDecl> = units
            .iter()
            .filter(|u| matches!(u.kind, UnitKind::Code | UnitKind::Task))
            .map(|u| (u.name.clone(), u.clone()))
            .collect();

        for unit in code_task.values() {
            let Some(fallback_name) = &unit.fallback else {
                continue;
            };
            let line = unit.fallback_line.unwrap_or(unit.line);
            let Some(target) = code_task.get(fallback_name) else {
                self.emit(
                    "E_UNKNOWN_NAME",
                    line,
                    format!("unknown fallback `{fallback_name}`"),
                );
                continue;
            };
            let mut compatible = unit.params.len() == target.params.len();
            if compatible {
                for (a, b) in unit.params.iter().zip(target.params.iter()) {
                    let ta = self.resolve_ty(&a.ty);
                    let tb = self.resolve_ty(&b.ty);
                    if ta != tb {
                        compatible = false;
                        break;
                    }
                }
            }
            if compatible {
                let ra = unit
                    .result
                    .as_ref()
                    .map(|t| self.resolve_ty(t))
                    .unwrap_or(Ty::Nothing);
                let rb = target
                    .result
                    .as_ref()
                    .map(|t| self.resolve_ty(t))
                    .unwrap_or(Ty::Nothing);
                if ra != rb {
                    compatible = false;
                }
            }
            if !compatible {
                self.emit(
                    "E_FALLBACK_INCOMPATIBLE",
                    line,
                    format!(
                        "fallback `{fallback_name}` does not match the contract of `{}`",
                        unit.name
                    ),
                );
            }
        }

        let mut edges: HashMap<String, (String, usize)> = HashMap::new();
        for (name, unit) in &code_task {
            if let Some(fallback) = &unit.fallback {
                if code_task.contains_key(fallback) {
                    edges.insert(
                        name.clone(),
                        (fallback.clone(), unit.fallback_line.unwrap_or(unit.line)),
                    );
                }
            }
        }
        if let Some((_, line)) = find_cycle(&edges) {
            self.emit(
                "E_FALLBACK_CYCLE",
                line,
                "fallback declarations form a cycle",
            );
        }
    }
}

fn failure_ty() -> Ty {
    Ty::Record(vec![
        RecField {
            name: "kind".to_string(),
            ty: Ty::ClosedSet(vec![
                "failed".to_string(),
                "invalid".to_string(),
                "timeout".to_string(),
            ]),
            optional: false,
        },
        RecField {
            name: "unit".to_string(),
            ty: Ty::Text,
            optional: false,
        },
        RecField {
            name: "step".to_string(),
            ty: Ty::Text,
            optional: false,
        },
        RecField {
            name: "reason".to_string(),
            ty: Ty::Text,
            optional: false,
        },
    ])
}

fn expr_path(expr: &Expr) -> Option<String> {
    match &expr.kind {
        ExprKind::Name(name) => Some(name.clone()),
        ExprKind::Field(base, field) => expr_path(base).map(|p| format!("{p}.{field}")),
        _ => None,
    }
}

fn narrowing_for_cond(cond: &Cond) -> (Vec<String>, Vec<String>) {
    match cond {
        Cond::IsEmpty { expr, negated, .. } => {
            if let Some(path) = expr_path(expr) {
                if *negated {
                    (vec![path], Vec::new())
                } else {
                    (Vec::new(), vec![path])
                }
            } else {
                (Vec::new(), Vec::new())
            }
        }
        Cond::Not(inner) => {
            let (then_n, else_n) = narrowing_for_cond(inner);
            (else_n, then_n)
        }
        _ => (Vec::new(), Vec::new()),
    }
}

fn always_returns_stmts(stmts: &[Stmt]) -> bool {
    stmts.iter().any(stmt_terminates)
}

fn stmt_terminates(stmt: &Stmt) -> bool {
    match &stmt.kind {
        StmtKind::Return(_) | StmtKind::Fail(_) => true,
        StmtKind::If {
            then_body,
            else_ifs,
            else_body,
            ..
        } => {
            let Some(else_body) = else_body else {
                return false;
            };
            always_returns_stmts(&then_body.stmts)
                && else_ifs
                    .iter()
                    .all(|(_, body)| always_returns_stmts(&body.stmts))
                && always_returns_stmts(&else_body.stmts)
        }
        StmtKind::When {
            arms, else_body, ..
        } => {
            if let Some(else_body) = else_body {
                arms.iter()
                    .all(|(_, body)| always_returns_stmts(&body.stmts))
                    && always_returns_stmts(&else_body.stmts)
            } else {
                !arms.is_empty()
                    && arms
                        .iter()
                        .all(|(_, body)| always_returns_stmts(&body.stmts))
            }
        }
        _ => false,
    }
}

fn cond_disallowed_line(cond: &Cond) -> Option<usize> {
    match cond {
        Cond::Expr(expr) => expr_disallowed_line(expr),
        Cond::Not(inner) => cond_disallowed_line(inner),
        Cond::And(a, b) | Cond::Or(a, b) => {
            cond_disallowed_line(a).or_else(|| cond_disallowed_line(b))
        }
        Cond::Compare { left, right, .. } => {
            expr_disallowed_line(left).or_else(|| expr_disallowed_line(right))
        }
        Cond::IsEmpty { expr, .. } => expr_disallowed_line(expr),
    }
}

fn expr_disallowed_line(expr: &Expr) -> Option<usize> {
    match &expr.kind {
        ExprKind::InlineDo { .. }
        | ExprKind::Ask { .. }
        | ExprKind::InlineRun { .. }
        | ExprKind::Call { .. } => Some(expr.line),
        ExprKind::Field(base, _) => expr_disallowed_line(base),
        ExprKind::List(items) => items.iter().find_map(expr_disallowed_line),
        ExprKind::Record(fields) => fields
            .iter()
            .find_map(|(_, value)| expr_disallowed_line(value)),
        ExprKind::String(template) => template.parts.iter().find_map(|part| match part {
            TemplatePart::Expr(e) => expr_disallowed_line(e),
            TemplatePart::Text(_) => None,
        }),
        _ => None,
    }
}

fn infer_body_hint(checker: &mut Checker, body: &Body, env: &Env) -> Ty {
    if body.stmts.len() == 1 {
        if let StmtKind::Expr { expr, .. } = &body.stmts[0].kind {
            return infer_expr_hint(checker, expr, env);
        }
    }
    Ty::Unknown
}

fn infer_expr_hint(checker: &mut Checker, expr: &Expr, env: &Env) -> Ty {
    match &expr.kind {
        ExprKind::String(_) => Ty::Text,
        ExprKind::Number(_) => Ty::Number,
        ExprKind::Bool(_) => Ty::Bool,
        ExprKind::Name(name) => env.lookup(name).unwrap_or(Ty::Unknown),
        ExprKind::Field(base, field) => match infer_expr_hint(checker, base, env) {
            Ty::Record(fields) => fields
                .iter()
                .find(|f| &f.name == field)
                .map(|f| f.ty.clone())
                .unwrap_or(Ty::Unknown),
            _ => Ty::Unknown,
        },
        ExprKind::Call { name, .. } => {
            if let Some(sig) = checker.unit_sigs.get(name).cloned() {
                sig.result
                    .map(|ty| checker.resolve_ty(&ty))
                    .unwrap_or(Ty::Nothing)
            } else {
                Ty::Unknown
            }
        }
        ExprKind::InlineDo { result, .. } | ExprKind::InlineRun { result, .. } => match result {
            Some(ty) => checker.resolve_ty(ty),
            None => Ty::Nothing,
        },
        ExprKind::Ask { result, .. } => match result {
            Some(ty) => checker.resolve_ty(ty),
            None => Ty::Text,
        },
        ExprKind::List(items) => {
            let elem = items
                .first()
                .map(|item| infer_expr_hint(checker, item, env))
                .unwrap_or(Ty::Unknown);
            Ty::List(Box::new(elem))
        }
        ExprKind::Record(_) => Ty::Unknown,
    }
}

fn find_cycle(edges: &HashMap<String, (String, usize)>) -> Option<(String, usize)> {
    let mut state: HashMap<String, u8> = HashMap::new();
    let mut nodes: Vec<&String> = edges.keys().collect();
    nodes.sort();
    for node in nodes {
        if state.get(node).copied().unwrap_or(0) == 0 {
            if let Some(found) = dfs_cycle(node, edges, &mut state) {
                return Some(found);
            }
        }
    }
    None
}

fn dfs_cycle(
    node: &str,
    edges: &HashMap<String, (String, usize)>,
    state: &mut HashMap<String, u8>,
) -> Option<(String, usize)> {
    state.insert(node.to_string(), 1);
    if let Some((next, line)) = edges.get(node) {
        match state.get(next).copied().unwrap_or(0) {
            0 => {
                if let Some(found) = dfs_cycle(next, edges, state) {
                    return Some(found);
                }
            }
            1 => return Some((next.clone(), *line)),
            _ => {}
        }
    }
    state.insert(node.to_string(), 2);
    None
}

fn infer_json(value: &Value) -> Result<Ty, String> {
    match value {
        Value::Null => Err("null is not inferred; write the type explicitly".to_string()),
        Value::Bool(_) => Ok(Ty::Bool),
        Value::Number(_) => Ok(Ty::Number),
        Value::String(_) => Ok(Ty::Text),
        Value::Array(items) => {
            if items.is_empty() {
                return Err("empty array is not inferred; write the type explicitly".to_string());
            }
            let first = infer_json(&items[0])?;
            for item in &items[1..] {
                let ty = infer_json(item)?;
                if ty != first {
                    return Err("mixed array is not inferred; write the type explicitly".to_string());
                }
            }
            Ok(Ty::List(Box::new(first)))
        }
        Value::Object(map) => {
            let mut fields = Vec::new();
            for (name, field_value) in map {
                let ty = infer_json(field_value)?;
                fields.push(RecField {
                    name: name.clone(),
                    ty,
                    optional: false,
                });
            }
            Ok(Ty::Record(fields))
        }
    }
}

use crate::ast::*;
use crate::checker::check_file;
use crate::diag::Diagnostic;
use serde_json::{json, Value as JsonValue};
use std::collections::{BTreeSet, HashSet};
use std::path::Path;

#[derive(Debug, Clone)]
pub struct Graph {
    pub nodes: Vec<GraphNode>,
    pub edges: Vec<GraphEdge>,
}

#[derive(Debug, Clone)]
pub struct GraphNode {
    pub id: String,
    pub kind: String,
    pub label: String,
}

#[derive(Debug, Clone)]
pub struct GraphEdge {
    pub from: String,
    pub to: String,
    pub label: String,
}

impl Graph {
    pub fn to_json(&self) -> JsonValue {
        json!({
            "nodes": self.nodes.iter().map(|n| json!({
                "id": n.id,
                "kind": n.kind,
                "label": n.label,
            })).collect::<Vec<_>>(),
            "edges": self.edges.iter().map(|e| json!({
                "from": e.from,
                "to": e.to,
                "label": e.label,
            })).collect::<Vec<_>>(),
        })
    }

    pub fn to_dot(&self) -> String {
        let mut out = String::from("digraph ash {\n");
        for node in &self.nodes {
            out.push_str(&format!(
                "  \"{}\" [label=\"{}\"];\n",
                node.id, node.label
            ));
        }
        for edge in &self.edges {
            out.push_str(&format!(
                "  \"{}\" -> \"{}\" [label=\"{}\"];\n",
                edge.from, edge.to, edge.label
            ));
        }
        out.push('}');
        out
    }
}

pub fn graph_file(path: &Path) -> Result<JsonValue, Vec<Diagnostic>> {
    let file = check_file(path)?;
    Ok(build_graph(&file).to_json())
}

pub fn build_graph(file: &File) -> Graph {
    let unit_names: HashSet<String> = file.units.iter().map(|u| u.name.clone()).collect();
    let mut builder = Builder {
        nodes: Vec::new(),
        edges: BTreeSet::new(),
        unit_names,
    };
    for unit in &file.units {
        let unit_id = format!("unit:{}", unit.name);
        builder.nodes.push(GraphNode {
            id: unit_id.clone(),
            kind: kind_name(unit.kind).to_string(),
            label: unit.name.clone(),
        });
        if unit.kind == UnitKind::Flow {
            let mut ord = 0usize;
            let entry = builder.walk_stmts(&unit.statements, &unit.name, &mut ord);
            if let Some((first, _)) = entry {
                builder.add_edge(&unit_id, &first, "entry");
            }
            if let Some(handler) = &unit.handler {
                if let Some((first, _)) = builder.walk_stmts(&handler.body.stmts, &unit.name, &mut ord) {
                    builder.add_edge(&unit_id, &first, "failure");
                }
            }
        }
    }
    builder.nodes.sort_by(|a, b| a.id.cmp(&b.id));
    let edges = builder
        .edges
        .into_iter()
        .map(|(from, to, label)| GraphEdge { from, to, label })
        .collect();
    Graph {
        nodes: builder.nodes,
        edges,
    }
}

fn kind_name(kind: UnitKind) -> &'static str {
    match kind {
        UnitKind::Code => "code",
        UnitKind::Task => "task",
        UnitKind::Flow => "flow",
    }
}

struct Builder {
    nodes: Vec<GraphNode>,
    edges: BTreeSet<(String, String, String)>,
    unit_names: HashSet<String>,
}

impl Builder {
    fn add_edge(&mut self, from: &str, to: &str, label: &str) {
        if from != to || label == "back" {
            self.edges
                .insert((from.to_string(), to.to_string(), label.to_string()));
        }
    }

    fn walk_stmts(
        &mut self,
        stmts: &[Stmt],
        unit_name: &str,
        ord: &mut usize,
    ) -> Option<(String, String)> {
        let mut first = None;
        let mut last: Option<String> = None;
        for stmt in stmts {
            let (stmt_first, stmt_last) = self.walk_stmt(stmt, unit_name, ord);
            if first.is_none() {
                first = Some(stmt_first.clone());
            }
            if let Some(prev) = &last {
                self.add_edge(prev, &stmt_first, "next");
            }
            last = Some(stmt_last);
        }
        first.map(|first| (first, last.unwrap_or_default()))
    }

    fn walk_stmt(&mut self, stmt: &Stmt, unit_name: &str, ord: &mut usize) -> (String, String) {
        *ord += 1;
        let id = format!("step:{}:{}:{}", unit_name, stmt.line, *ord);
        let (kind, label) = stmt_kind_label(stmt);
        self.nodes.push(GraphNode {
            id: id.clone(),
            kind: kind.to_string(),
            label: label.to_string(),
        });

        let mut calls = Vec::new();
        collect_statement_calls(stmt, &mut calls);
        for target in calls {
            if self.unit_names.contains(&target) {
                self.add_edge(&id, &format!("unit:{target}"), "call");
            }
        }

        match &stmt.kind {
            StmtKind::If {
                then_body,
                else_ifs,
                else_body,
                ..
            } => {
                let mut body_ord = *ord;
                if let Some((first, _)) = self.walk_stmts(&then_body.stmts, unit_name, &mut body_ord) {
                    self.add_edge(&id, &first, "then");
                }
                for (_, body) in else_ifs {
                    if let Some((first, _)) = self.walk_stmts(&body.stmts, unit_name, &mut body_ord) {
                        self.add_edge(&id, &first, "else if");
                    }
                }
                if let Some(body) = else_body {
                    if let Some((first, _)) = self.walk_stmts(&body.stmts, unit_name, &mut body_ord) {
                        self.add_edge(&id, &first, "else");
                    }
                }
                *ord = body_ord;
            }
            StmtKind::When { arms, else_body, .. } => {
                let mut body_ord = *ord;
                for (arm, body) in arms {
                    if let Some((first, _)) =
                        self.walk_stmts(&body.stmts, unit_name, &mut body_ord)
                    {
                        self.add_edge(&id, &first, arm);
                    }
                }
                if let Some(body) = else_body {
                    if let Some((first, _)) =
                        self.walk_stmts(&body.stmts, unit_name, &mut body_ord)
                    {
                        self.add_edge(&id, &first, "else");
                    }
                }
                *ord = body_ord;
            }
            StmtKind::ForEach { body, .. } => {
                let mut body_ord = *ord;
                if let Some((first, last)) =
                    self.walk_stmts(&body.stmts, unit_name, &mut body_ord)
                {
                    self.add_edge(&id, &first, "body");
                    self.add_edge(&last, &id, "back");
                }
                *ord = body_ord;
            }
            StmtKind::UpTo {
                body, otherwise, ..
            } => {
                let mut body_ord = *ord;
                if let Some((first, last)) =
                    self.walk_stmts(&body.stmts, unit_name, &mut body_ord)
                {
                    self.add_edge(&id, &first, "body");
                    self.add_edge(&last, &id, "back");
                }
                if let Some(otherwise) = otherwise {
                    if let Some((first, _)) =
                        self.walk_stmts(&otherwise.stmts, unit_name, &mut body_ord)
                    {
                        self.add_edge(&id, &first, "otherwise");
                    }
                }
                *ord = body_ord;
            }
            StmtKind::Bind { handler, .. } | StmtKind::Expr { handler, .. } => {
                if let Some(handler) = handler {
                    let mut handler_ord = *ord;
                    if let Some((first, _)) =
                        self.walk_stmts(&handler.body.stmts, unit_name, &mut handler_ord)
                    {
                        self.add_edge(&id, &first, "failure");
                    }
                    *ord = handler_ord;
                }
            }
            _ => {}
        }
        (id.clone(), id)
    }
}

fn stmt_kind_label(stmt: &Stmt) -> (&'static str, String) {
    match &stmt.kind {
        StmtKind::Bind { .. } => ("bind", "bind".to_string()),
        StmtKind::Return(_) => ("return", "return".to_string()),
        StmtKind::Print(_) => ("print", "print".to_string()),
        StmtKind::Fail(_) => ("fail", "fail".to_string()),
        StmtKind::Done => ("done", "done".to_string()),
        StmtKind::Next => ("next", "next".to_string()),
        StmtKind::RecoverWith(_) => ("recover", "recover".to_string()),
        StmtKind::If { .. } => ("if", "if".to_string()),
        StmtKind::When { .. } => ("when", "when".to_string()),
        StmtKind::ForEach { .. } => ("for_each", "for_each".to_string()),
        StmtKind::UpTo { .. } => ("up_to", "up_to".to_string()),
        StmtKind::Expr { expr, .. } => match &expr.kind {
            ExprKind::Call { name, .. } => ("call", name.clone()),
            _ => ("expr", "expr".to_string()),
        },
    }
}

fn collect_statement_calls(stmt: &Stmt, out: &mut Vec<String>) {
    match &stmt.kind {
        StmtKind::Bind { expr, .. } => collect_expr_calls(expr, out),
        StmtKind::Return(Some(expr)) => collect_expr_calls(expr, out),
        StmtKind::Print(template) | StmtKind::Fail(template) => collect_template_calls(template, out),
        StmtKind::RecoverWith(expr) => collect_expr_calls(expr, out),
        StmtKind::If { cond, .. } => collect_cond_calls(cond, out),
        StmtKind::When { expr, .. } => collect_expr_calls(expr, out),
        StmtKind::ForEach { list, .. } => collect_expr_calls(list, out),
        StmtKind::Expr { expr, .. } => collect_expr_calls(expr, out),
        _ => {}
    }
}

fn collect_cond_calls(cond: &Cond, out: &mut Vec<String>) {
    match cond {
        Cond::Expr(expr) => collect_expr_calls(expr, out),
        Cond::Not(inner) => collect_cond_calls(inner, out),
        Cond::And(a, b) | Cond::Or(a, b) => {
            collect_cond_calls(a, out);
            collect_cond_calls(b, out);
        }
        Cond::Compare { left, right, .. } => {
            collect_expr_calls(left, out);
            collect_expr_calls(right, out);
        }
        Cond::IsEmpty { expr, .. } => collect_expr_calls(expr, out),
    }
}

fn collect_template_calls(template: &Template, out: &mut Vec<String>) {
    for part in &template.parts {
        if let TemplatePart::Expr(expr) = part {
            collect_expr_calls(expr, out);
        }
    }
}

fn collect_expr_calls(expr: &Expr, out: &mut Vec<String>) {
    match &expr.kind {
        ExprKind::Call { name, args } => {
            out.push(name.clone());
            for arg in args {
                collect_expr_calls(&arg.value, out);
            }
        }
        ExprKind::Field(base, _) => collect_expr_calls(base, out),
        ExprKind::List(items) => {
            for item in items {
                collect_expr_calls(item, out);
            }
        }
        ExprKind::Record(fields) => {
            for (_, value) in fields {
                collect_expr_calls(value, out);
            }
        }
        ExprKind::String(template) => collect_template_calls(template, out),
        ExprKind::InlineDo {
            prompt: Prompt::Text(template),
            ..
        }
        | ExprKind::Ask {
            prompt: Prompt::Text(template),
            ..
        } => collect_template_calls(template, out),
        ExprKind::InlineRun { command, .. } => collect_template_calls(command, out),
        _ => {}
    }
}

//! `OG9120`: conservative static checker for undeclared `defineSystem` component,
//! resource, event and `commands` accesses.
//!
//! Reads each `defineSystem(name, desc, run)` with `oxc_parser`, expands module-scope
//! `const X = [...] as const` arrays, and walks the `run` body plus up to 2 direct same-file
//! helper function hops. Dynamic expressions are never flagged, a description this cannot read
//! whole flags nothing, and source code is never rewritten.

mod body;
#[cfg(test)]
mod tests;

use super::{Diagnostic, Report};
use body::BodyChecker;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, CallExpression, Expression, FunctionBody,
    ObjectExpression, ObjectPropertyKind, Statement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Diagnostic code for undeclared system component/resource/commands access.
pub const CODE: u32 = 9120;
/// Diagnostic code for non-deterministic host RNG / wall-clock calls inside `defineSystem`.
pub const DETERMINISM_CODE: u32 = 9121;

/// Maximum direct helper-function call depth walked inside the same module.
pub(super) const MAX_HELPER_HOPS: usize = 2;

/// One static `OG9120` / `OG9121` violation with 1-based `(line, col)` and fix guidance.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccessFinding {
    pub code: u32,
    pub line: u32,
    pub col: u32,
    pub system: String,
    pub message: String,
    pub fix: String,
}

/// Checks pre-read `.ts`/`.tsx` source files and pushes `OG9120` diagnostics onto `report`.
pub fn check_files(root: &Path, files: &[(PathBuf, String)], report: &mut Report) {
    for (path, src) in files {
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !(name.ends_with(".ts") || name.ends_with(".tsx"))
            || name.ends_with(".og.ts")
            || name.ends_with(".test.ts")
            || name.ends_with(".d.ts")
        {
            continue;
        }
        let rel = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .replace('\\', "/");
        for f in check_source(path, src) {
            let full_msg = format!("{} (fix: {})", f.message, f.fix);
            report.raw.push_str(&format!(
                "{rel}({},{}): error OG{}: {full_msg}\n",
                f.line, f.col, f.code
            ));
            report.diagnostics.push(Diagnostic {
                file: Some(rel.clone()),
                line: Some(f.line),
                col: Some(f.col),
                code: f.code,
                message: full_msg,
            });
        }
    }
}

/// Checks a single TypeScript/TSX source string and returns all `OG9120` findings.
pub fn check_source(path: &Path, source: &str) -> Vec<AccessFinding> {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::ts());
    let parsed = Parser::new(&allocator, source, source_type).parse();
    if parsed.diagnostics.has_errors() {
        return Vec::new();
    }

    let mut const_arrays: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut helpers: BTreeMap<String, HelperFn<'_>> = BTreeMap::new();
    for stmt in &parsed.program.body {
        collect_top_level(stmt, &mut const_arrays, &mut helpers);
    }

    let mut finder = SystemFinder {
        source,
        const_arrays: &const_arrays,
        helpers: &helpers,
        findings: Vec::new(),
    };
    finder.visit_program(&parsed.program);
    finder.findings
}

pub(super) enum HelperFn<'a> {
    Block(&'a FunctionBody<'a>, BTreeSet<String>),
    Expr(&'a Expression<'a>, BTreeSet<String>),
}

#[derive(Default)]
pub(super) struct DeclaredAccess {
    pub(super) system_name: String,
    pub(super) read_comps: BTreeSet<String>,
    pub(super) write_comps: BTreeSet<String>,
    pub(super) read_res: BTreeSet<String>,
    pub(super) write_res: BTreeSet<String>,
    pub(super) commands_allowed: bool,
}

fn collect_top_level<'a>(
    stmt: &'a Statement<'a>,
    const_arrays: &mut BTreeMap<String, Vec<String>>,
    helpers: &mut BTreeMap<String, HelperFn<'a>>,
) {
    match stmt {
        Statement::ExportDeclaration(exp) => {
            collect_decl(&exp.declaration, const_arrays, helpers);
        }
        Statement::FunctionDeclaration(f) => {
            if let (Some(id), Some(body)) = (&f.id, &f.body) {
                let params = param_names(&f.params);
                helpers.insert(id.name.to_string(), HelperFn::Block(body, params));
            }
        }
        Statement::VariableDeclaration(var) => {
            collect_var_decl(var, const_arrays, helpers);
        }
        _ => {}
    }
}

fn collect_decl<'a>(
    decl: &'a oxc_ast::ast::Declaration<'a>,
    const_arrays: &mut BTreeMap<String, Vec<String>>,
    helpers: &mut BTreeMap<String, HelperFn<'a>>,
) {
    match decl {
        oxc_ast::ast::Declaration::FunctionDeclaration(f) => {
            if let (Some(id), Some(body)) = (&f.id, &f.body) {
                let params = param_names(&f.params);
                helpers.insert(id.name.to_string(), HelperFn::Block(body, params));
            }
        }
        oxc_ast::ast::Declaration::VariableDeclaration(var) => {
            collect_var_decl(var, const_arrays, helpers);
        }
        _ => {}
    }
}

fn collect_var_decl<'a>(
    var: &'a oxc_ast::ast::VariableDeclaration<'a>,
    const_arrays: &mut BTreeMap<String, Vec<String>>,
    helpers: &mut BTreeMap<String, HelperFn<'a>>,
) {
    for d in &var.declarations {
        let BindingPattern::BindingIdentifier(id) = &d.id else {
            continue;
        };
        let Some(init) = &d.init else {
            continue;
        };
        match init.get_inner_expression() {
            Expression::ArrayExpression(arr) => {
                let mut names = Vec::new();
                collect_array_idents(arr, const_arrays, &mut names);
                if !names.is_empty() {
                    const_arrays.insert(id.name.to_string(), names);
                }
            }
            Expression::ArrowFunctionExpression(arrow) => {
                let params = param_names(&arrow.params);
                match &arrow.body {
                    oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) => {
                        helpers.insert(id.name.to_string(), HelperFn::Block(body, params));
                    }
                    other => {
                        if let Some(expr) = other.as_expression() {
                            helpers.insert(id.name.to_string(), HelperFn::Expr(expr, params));
                        }
                    }
                }
            }
            Expression::FunctionExpression(f) => {
                if let Some(body) = &f.body {
                    let params = param_names(&f.params);
                    helpers.insert(id.name.to_string(), HelperFn::Block(body, params));
                }
            }
            _ => {}
        }
    }
}

fn param_names(params: &oxc_ast::ast::FormalParameters<'_>) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for p in &params.items {
        collect_binding_idents(&p.pattern, &mut out);
    }
    if let Some(rest) = &params.rest {
        collect_binding_idents(&rest.rest.argument, &mut out);
    }
    out
}

fn collect_binding_idents(pat: &BindingPattern<'_>, out: &mut BTreeSet<String>) {
    match pat {
        BindingPattern::BindingIdentifier(id) => {
            out.insert(id.name.to_string());
        }
        BindingPattern::ObjectPattern(obj) => {
            for prop in &obj.properties {
                collect_binding_idents(&prop.value, out);
            }
            if let Some(rest) = &obj.rest {
                collect_binding_idents(&rest.argument, out);
            }
        }
        BindingPattern::ArrayPattern(arr) => {
            for el in arr.elements.iter().flatten() {
                collect_binding_idents(el, out);
            }
        }
        BindingPattern::AssignmentPattern(assign) => {
            collect_binding_idents(&assign.left, out);
        }
    }
}

struct SystemFinder<'a, 's> {
    source: &'s str,
    const_arrays: &'s BTreeMap<String, Vec<String>>,
    helpers: &'s BTreeMap<String, HelperFn<'a>>,
    findings: Vec<AccessFinding>,
}

impl<'a> Visit<'a> for SystemFinder<'a, '_> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if is_define_system(&call.callee) {
            self.inspect_define_system(call);
        }
        walk::walk_call_expression(self, call);
    }
}

impl<'a> SystemFinder<'a, '_> {
    /// `defineSystem(name, desc, run)`: the system's name, what it declares and its body.
    fn inspect_define_system(&mut self, call: &CallExpression<'a>) {
        let arg = |i: usize| {
            call.arguments
                .get(i)
                .and_then(|a| a.as_expression())
                .map(Expression::get_inner_expression)
        };
        let (Some(Expression::StringLiteral(name)), Some(Expression::ObjectExpression(desc))) =
            (arg(0), arg(1))
        else {
            return;
        };
        let Some(run_fn) = arg(2) else {
            return;
        };

        let mut declared = DeclaredAccess {
            system_name: name.value.as_str().unwrap_or("<anonymous>").to_string(),
            commands_allowed: true,
            ..Default::default()
        };

        for prop in &desc.properties {
            let ObjectPropertyKind::ObjectProperty(p) = prop else {
                // A spread description declares what this cannot read: nothing is flagged.
                return;
            };
            let Some(key_name) = p.key.static_name() else {
                return;
            };
            let Some(key) = key_name.as_str() else {
                return;
            };
            let val = p.value.get_inner_expression();
            match key {
                "commands" => {
                    if let Expression::BooleanLiteral(b) = val {
                        declared.commands_allowed = b.value;
                    }
                }
                "queries" => {
                    if let Expression::ObjectExpression(qobj) = val {
                        collect_queries(qobj, self.const_arrays, &mut declared);
                    }
                }
                "access" => {
                    if let Expression::ObjectExpression(aobj) = val {
                        collect_access_obj(aobj, self.const_arrays, &mut declared);
                    }
                }
                // Components, resources and events alike.
                "reads" | "changed" | "added" | "removed" | "without" => {
                    let Some(list) = static_list(val, self.const_arrays) else {
                        return;
                    };
                    for item in list {
                        declared.read_comps.insert(item.clone());
                        declared.read_res.insert(item);
                    }
                }
                "writes" => {
                    let Some(list) = static_list(val, self.const_arrays) else {
                        return;
                    };
                    for item in list {
                        declared.read_comps.insert(item.clone());
                        declared.write_comps.insert(item.clone());
                        declared.read_res.insert(item.clone());
                        declared.write_res.insert(item);
                    }
                }
                _ => {}
            }
        }

        let mut visited_helpers = BTreeSet::new();
        match run_fn {
            Expression::FunctionExpression(f) => {
                if let Some(body) = &f.body {
                    let params = param_names(&f.params);
                    let mut checker = BodyChecker::new(
                        self.source,
                        &declared,
                        self.helpers,
                        params,
                        0,
                        &mut visited_helpers,
                        &mut self.findings,
                    );
                    checker.visit_function_body(body);
                }
            }
            Expression::ArrowFunctionExpression(arrow) => {
                let params = param_names(&arrow.params);
                let mut checker = BodyChecker::new(
                    self.source,
                    &declared,
                    self.helpers,
                    params,
                    0,
                    &mut visited_helpers,
                    &mut self.findings,
                );
                checker.visit_arrow_function_body(&arrow.body);
            }
            _ => {}
        }
    }
}

fn is_define_system(callee: &Expression<'_>) -> bool {
    match callee.get_inner_expression() {
        Expression::Identifier(id) => id.name == "defineSystem",
        Expression::StaticMemberExpression(m) => m.property.name == "defineSystem",
        _ => false,
    }
}

fn collect_queries(
    queries: &ObjectExpression<'_>,
    const_arrays: &BTreeMap<String, Vec<String>>,
    declared: &mut DeclaredAccess,
) {
    for prop in &queries.properties {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            continue;
        };
        let Expression::ObjectExpression(q) = p.value.get_inner_expression() else {
            continue;
        };
        for qp in &q.properties {
            let ObjectPropertyKind::ObjectProperty(field) = qp else {
                continue;
            };
            let Some(k_name) = field.key.static_name() else {
                continue;
            };
            let Some(k) = k_name.as_str() else {
                continue;
            };
            let val = field.value.get_inner_expression();
            match k {
                "all" | "read" | "any" => {
                    let mut list = Vec::new();
                    collect_expr_ident_list(val, const_arrays, &mut list);
                    declared.read_comps.extend(list);
                }
                "write" => {
                    let mut list = Vec::new();
                    collect_expr_ident_list(val, const_arrays, &mut list);
                    for item in list {
                        declared.read_comps.insert(item.clone());
                        declared.write_comps.insert(item);
                    }
                }
                _ => {}
            }
        }
    }
}

fn collect_access_obj(
    access: &ObjectExpression<'_>,
    const_arrays: &BTreeMap<String, Vec<String>>,
    declared: &mut DeclaredAccess,
) {
    for prop in &access.properties {
        let ObjectPropertyKind::ObjectProperty(p) = prop else {
            continue;
        };
        let Some(k_name) = p.key.static_name() else {
            continue;
        };
        let Some(k) = k_name.as_str() else {
            continue;
        };
        let val = p.value.get_inner_expression();
        let mut list = Vec::new();
        collect_expr_ident_list(val, const_arrays, &mut list);
        match k {
            "read" => declared.read_comps.extend(list),
            "write" => {
                for item in list {
                    declared.read_comps.insert(item.clone());
                    declared.write_comps.insert(item);
                }
            }
            "resources" => declared.read_res.extend(list),
            "resourcesWrite" => {
                for item in list {
                    declared.read_res.insert(item.clone());
                    declared.write_res.insert(item);
                }
            }
            _ => {}
        }
    }
}

/// The names in a `reads` or `writes` list, or `None` when part of it is not written out here
/// (a call, a list from another module): the system then declares more than this can see.
fn static_list(
    expr: &Expression<'_>,
    const_arrays: &BTreeMap<String, Vec<String>>,
) -> Option<Vec<String>> {
    fn whole(expr: &Expression<'_>, const_arrays: &BTreeMap<String, Vec<String>>) -> bool {
        match expr.get_inner_expression() {
            Expression::ArrayExpression(arr) => arr.elements.iter().all(|el| match el {
                ArrayExpressionElement::SpreadElement(spread) => {
                    whole(&spread.argument, const_arrays)
                }
                _ => el.as_expression().and_then(static_dotted_ident).is_some(),
            }),
            Expression::Identifier(id) => const_arrays.contains_key(id.name.as_str()),
            _ => false,
        }
    }
    if !whole(expr, const_arrays) {
        return None;
    }
    let mut out = Vec::new();
    collect_expr_ident_list(expr, const_arrays, &mut out);
    Some(out)
}

fn collect_expr_ident_list(
    expr: &Expression<'_>,
    const_arrays: &BTreeMap<String, Vec<String>>,
    out: &mut Vec<String>,
) {
    match expr.get_inner_expression() {
        Expression::ArrayExpression(arr) => collect_array_idents(arr, const_arrays, out),
        Expression::Identifier(id) => {
            if let Some(items) = const_arrays.get(id.name.as_str()) {
                out.extend(items.iter().cloned());
            }
        }
        _ => {}
    }
}

fn collect_array_idents(
    arr: &oxc_ast::ast::ArrayExpression<'_>,
    const_arrays: &BTreeMap<String, Vec<String>>,
    out: &mut Vec<String>,
) {
    for el in &arr.elements {
        match el {
            ArrayExpressionElement::SpreadElement(spread) => {
                collect_expr_ident_list(&spread.argument, const_arrays, out);
            }
            _ => {
                if let Some(e) = el.as_expression()
                    && let Some(name) = static_dotted_ident(e)
                {
                    out.push(name);
                }
            }
        }
    }
}

pub(super) fn static_dotted_ident(expr: &Expression<'_>) -> Option<String> {
    match expr.get_inner_expression() {
        Expression::Identifier(id) => Some(id.name.to_string()),
        Expression::StaticMemberExpression(m) => {
            let head = static_dotted_ident(&m.object)?;
            Some(format!("{head}.{}", m.property.name))
        }
        _ => None,
    }
}

pub(super) fn line_col(source: &str, byte_offset: usize) -> (u32, u32) {
    let clamped = byte_offset.min(source.len());
    let prefix = &source[..clamped];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() as u32 + 1;
    let col = prefix
        .rsplit('\n')
        .next()
        .map_or(1, |s| s.chars().count() as u32 + 1);
    (line, col)
}

//! `OG9120`: conservative static checker for undeclared `defineSystem` component,
//! resource, event and `commands` accesses.
//!
//! Reads each `defineSystem(name, desc, run)` with `oxc_parser`, expands module-scope
//! `const X = [...] as const` arrays, and walks the `run` body plus up to 2 hops of the helper
//! functions it calls, in its own file or imported from another file of the project. A name a
//! helper of another file writes is read as the system's file names it. Dynamic expressions
//! are never flagged, a description this cannot read whole flags nothing, and source code is
//! never rewritten.

mod body;
#[cfg(test)]
mod tests;

use super::{Diagnostic, Report};
use body::BodyChecker;
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, CallExpression, Expression, FunctionBody,
    ImportDeclarationSpecifier, ObjectExpression, ObjectPropertyKind, Statement,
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

/// The clock: every system may read it and none may write it.
pub(super) const CLOCK: &str = "og.Time";
/// What a system that means to change the clock is told.
pub(super) const CLOCK_FIX: &str =
    "og.Time is read only: write og.TimeScale, or call og.time.hitStop, to slow or hold time";

/// Maximum helper-function call depth walked from a system's body.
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
    let sources: Vec<(&Path, &str)> = files
        .iter()
        .filter(|(path, _)| {
            path.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|name| {
                    (name.ends_with(".ts") || name.ends_with(".tsx"))
                        && !name.ends_with(".og.ts")
                        && !name.ends_with(".test.ts")
                        && !name.ends_with(".d.ts")
                })
        })
        .map(|(path, src)| (path.as_path(), src.as_str()))
        .collect();
    for (file, f) in check_sources(root, &sources) {
        let rel = display(root, sources[file].0);
        let full_msg = format!("{} (fix: {})", f.message, f.fix);
        report.raw.push_str(&format!(
            "{rel}({},{}): error OG{}: {full_msg}\n",
            f.line, f.col, f.code
        ));
        report.diagnostics.push(Diagnostic {
            file: Some(rel),
            line: Some(f.line),
            col: Some(f.col),
            code: f.code,
            message: full_msg,
        });
    }
}

fn display(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

/// A path without `.` and `..` segments, as an import specifier is resolved against a file.
fn normal(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for part in path.components() {
        match part {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                out.pop();
            }
            other => out.push(other),
        }
    }
    out
}

/// Checks the files of one project together, following a system's calls into the helpers it
/// imports from another of them. Each finding comes with the index of the file it is in.
pub fn check_sources(root: &Path, files: &[(&Path, &str)]) -> Vec<(usize, AccessFinding)> {
    let allocators: Vec<Allocator> = files.iter().map(|_| Allocator::default()).collect();
    let parsed: Vec<_> = files
        .iter()
        .zip(&allocators)
        .map(|((path, source), allocator)| {
            let source_type = SourceType::from_path(path).unwrap_or_else(|_| SourceType::ts());
            let parsed = Parser::new(allocator, source, source_type).parse();
            (!parsed.diagnostics.has_errors()).then_some(parsed)
        })
        .collect();
    let paths: Vec<PathBuf> = files.iter().map(|(path, _)| normal(path)).collect();
    let modules: Vec<Module<'_>> = files
        .iter()
        .zip(&parsed)
        .enumerate()
        .map(|(at, ((path, source), parsed))| {
            let mut module = Module {
                rel: display(root, path),
                source,
                const_arrays: BTreeMap::new(),
                helpers: BTreeMap::new(),
                imports: BTreeMap::new(),
                declared: BTreeSet::new(),
                screen_stacks: BTreeSet::new(),
            };
            let Some(parsed) = parsed else { return module };
            for stmt in &parsed.program.body {
                collect_top_level(stmt, &mut module);
                let Statement::ImportDeclaration(import) = stmt else {
                    continue;
                };
                // Only a file of this project, named relative to the importing one.
                let Some(from) = import
                    .source
                    .value
                    .as_str()
                    .filter(|spec| spec.starts_with('.'))
                    .and_then(|spec| {
                        let target =
                            normal(&paths[at].parent().unwrap_or(Path::new("")).join(spec));
                        ["", ".ts", ".tsx"].iter().find_map(|ext| {
                            let candidate = PathBuf::from(format!("{}{ext}", target.display()));
                            paths.iter().position(|p| *p == candidate)
                        })
                    })
                else {
                    continue;
                };
                for spec in import.specifiers.iter().flatten() {
                    if let ImportDeclarationSpecifier::ImportSpecifier(s) = spec {
                        module.imports.insert(
                            s.local.name.to_string(),
                            (from, s.imported.name().to_string()),
                        );
                    }
                }
            }
            module
        })
        .collect();

    let mut findings = Vec::new();
    for (at, parsed) in parsed.iter().enumerate() {
        let Some(parsed) = parsed else { continue };
        let mut finder = SystemFinder {
            modules: &modules,
            module: at,
            findings: &mut findings,
        };
        finder.visit_program(&parsed.program);
    }
    findings
}

/// One parsed file: what a system's calls and the names they write are followed through.
pub(super) struct Module<'a> {
    /// Its path as diagnostics show it.
    pub(super) rel: String,
    pub(super) source: &'a str,
    pub(super) const_arrays: BTreeMap<String, Vec<String>>,
    pub(super) helpers: BTreeMap<String, HelperFn<'a>>,
    /// What it imports from other files of the project: its name for it, then that file and
    /// the name it is exported under.
    pub(super) imports: BTreeMap<String, (usize, String)>,
    /// The names it declares at its top level.
    pub(super) declared: BTreeSet<String>,
    /// Those that are a `defineScreenStack(...)`, whose `request` sends its `Request` event.
    pub(super) screen_stacks: BTreeSet<String>,
}

/// Where a name written in a module is declared: the module, and its name there. A re-export
/// is not followed, and a name that is neither imported from the project nor declared at the
/// module's top level (a parameter, a local, a package's export) has none.
pub(super) fn origin(modules: &[Module<'_>], module: usize, name: &str) -> Option<(usize, String)> {
    let here = &modules[module];
    if let Some((from, original)) = here.imports.get(name) {
        return modules[*from]
            .declared
            .contains(original)
            .then(|| (*from, original.clone()));
    }
    here.declared
        .contains(name)
        .then(|| (module, name.to_string()))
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

fn collect_top_level<'a>(stmt: &'a Statement<'a>, module: &mut Module<'a>) {
    match stmt {
        Statement::ExportDeclaration(exp) => collect_decl(&exp.declaration, module),
        Statement::FunctionDeclaration(f) => collect_function(f, module),
        Statement::VariableDeclaration(var) => collect_var_decl(var, module),
        _ => {}
    }
}

fn collect_function<'a>(f: &'a oxc_ast::ast::Function<'a>, module: &mut Module<'a>) {
    let Some(id) = &f.id else { return };
    module.declared.insert(id.name.to_string());
    if let Some(body) = &f.body {
        let params = param_names(&f.params);
        module
            .helpers
            .insert(id.name.to_string(), HelperFn::Block(body, params));
    }
}

fn collect_decl<'a>(decl: &'a oxc_ast::ast::Declaration<'a>, module: &mut Module<'a>) {
    match decl {
        oxc_ast::ast::Declaration::FunctionDeclaration(f) => collect_function(f, module),
        oxc_ast::ast::Declaration::VariableDeclaration(var) => collect_var_decl(var, module),
        _ => {}
    }
}

fn collect_var_decl<'a>(var: &'a oxc_ast::ast::VariableDeclaration<'a>, module: &mut Module<'a>) {
    for d in &var.declarations {
        collect_binding_idents(&d.id, &mut module.declared);
        let (const_arrays, helpers) = (&mut module.const_arrays, &mut module.helpers);
        let BindingPattern::BindingIdentifier(id) = &d.id else {
            continue;
        };
        let Some(init) = &d.init else {
            continue;
        };
        match init.get_inner_expression() {
            Expression::CallExpression(call)
                if static_dotted_ident(&call.callee)
                    .is_some_and(|f| f.rsplit('.').next() == Some("defineScreenStack")) =>
            {
                module.screen_stacks.insert(id.name.to_string());
            }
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
    modules: &'s [Module<'a>],
    /// The file being read.
    module: usize,
    findings: &'s mut Vec<(usize, AccessFinding)>,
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

        let const_arrays = &self.modules[self.module].const_arrays;
        let mut declared = DeclaredAccess {
            system_name: name.value.as_str().unwrap_or("<anonymous>").to_string(),
            commands_allowed: true,
            ..Default::default()
        };
        // Where the description asks to write the clock, if it does.
        let mut clock_at = None;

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
                        collect_queries(qobj, const_arrays, &mut declared);
                    }
                }
                "access" => {
                    if let Expression::ObjectExpression(aobj) = val {
                        collect_access_obj(aobj, const_arrays, &mut declared);
                    }
                }
                // Components, resources and events alike.
                "reads" | "changed" | "added" | "removed" | "without" => {
                    let Some(list) = static_list(val, const_arrays) else {
                        return;
                    };
                    for item in list {
                        declared.read_comps.insert(item.clone());
                        declared.read_res.insert(item);
                    }
                }
                "writes" => {
                    let Some(list) = static_list(val, const_arrays) else {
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
            if clock_at.is_none() && declared.write_res.contains(CLOCK) {
                clock_at = Some(p.span.start);
            }
        }
        if let Some(offset) = clock_at {
            let (line, col) = line_col(self.modules[self.module].source, offset as usize);
            self.findings.push((
                self.module,
                AccessFinding {
                    code: CODE,
                    line,
                    col,
                    system: declared.system_name.clone(),
                    message: format!(
                        "system '{}' declares write access to {CLOCK}, which only the engine sets",
                        declared.system_name
                    ),
                    fix: CLOCK_FIX.into(),
                },
            ));
        }

        let mut visited_helpers = BTreeSet::new();
        match run_fn {
            Expression::FunctionExpression(f) => {
                if let Some(body) = &f.body {
                    let params = param_names(&f.params);
                    let mut checker = BodyChecker::new(
                        self.modules,
                        self.module,
                        self.module,
                        &declared,
                        params,
                        0,
                        &mut visited_helpers,
                        self.findings,
                    );
                    checker.visit_function_body(body);
                }
            }
            Expression::ArrowFunctionExpression(arrow) => {
                let params = param_names(&arrow.params);
                let mut checker = BodyChecker::new(
                    self.modules,
                    self.module,
                    self.module,
                    &declared,
                    params,
                    0,
                    &mut visited_helpers,
                    self.findings,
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

pub(crate) fn line_col(source: &str, byte_offset: usize) -> (u32, u32) {
    let clamped = byte_offset.min(source.len());
    let prefix = &source[..clamped];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() as u32 + 1;
    let col = prefix
        .rsplit('\n')
        .next()
        .map_or(1, |s| s.chars().count() as u32 + 1);
    (line, col)
}

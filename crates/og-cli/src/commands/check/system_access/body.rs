//! AST body walker for `OG9120` (`defineSystem` `run` body + 2-hop same-file helpers).

use super::{
    AccessFinding, CODE, DETERMINISM_CODE, DeclaredAccess, HelperFn, MAX_HELPER_HOPS, line_col,
    static_dotted_ident,
};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, CallExpression, Expression,
    NewExpression, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct BodyChecker<'a, 's> {
    source: &'s str,
    declared: &'s DeclaredAccess,
    helpers: &'s BTreeMap<String, HelperFn<'a>>,
    dynamic_locals: BTreeSet<String>,
    /// Local variables bound to `world.resource(R)` so subsequent mutations flag missing `resourcesWrite`.
    resource_vars: BTreeMap<String, String>,
    depth: usize,
    visited_helpers: &'s mut BTreeSet<String>,
    findings: &'s mut Vec<AccessFinding>,
}

impl<'a, 's> BodyChecker<'a, 's> {
    pub(super) fn new(
        source: &'s str,
        declared: &'s DeclaredAccess,
        helpers: &'s BTreeMap<String, HelperFn<'a>>,
        dynamic_locals: BTreeSet<String>,
        depth: usize,
        visited_helpers: &'s mut BTreeSet<String>,
        findings: &'s mut Vec<AccessFinding>,
    ) -> Self {
        Self {
            source,
            declared,
            helpers,
            dynamic_locals,
            resource_vars: BTreeMap::new(),
            depth,
            visited_helpers,
            findings,
        }
    }

    fn emit(&mut self, offset: u32, message: String, fix: String) {
        self.emit_code(CODE, offset, message, fix);
    }

    fn emit_code(&mut self, code: u32, offset: u32, message: String, fix: String) {
        let (line, col) = line_col(self.source, offset as usize);
        if self
            .findings
            .iter()
            .any(|f| f.code == code && f.line == line && f.col == col && f.message == message)
        {
            return;
        }
        self.findings.push(AccessFinding {
            code,
            line,
            col,
            system: self.declared.system_name.clone(),
            message,
            fix,
        });
    }

    fn static_schema(&self, expr: &Expression<'_>) -> Option<String> {
        let path = static_dotted_ident(expr)?;
        let root = path.split('.').next().unwrap_or("");
        if self.dynamic_locals.contains(root) {
            return None;
        }
        // Only treat PascalCase or dotted namespace paths (`og.Health`, `Knight`) as schemas.
        let leaf = path.rsplit('.').next().unwrap_or("");
        if !leaf.starts_with(|c: char| c.is_ascii_uppercase()) {
            return None;
        }
        Some(path)
    }

    fn check_world_call(&mut self, call: &CallExpression<'a>, method: &str) {
        let sys = &self.declared.system_name;
        match method {
            "get" | "has" => {
                if let Some(arg) = call.arguments.get(1).and_then(|a| a.as_expression())
                    && let Some(comp) = self.static_schema(arg)
                    && !self.declared.read_comps.contains(&comp)
                    && !self.declared.write_comps.contains(&comp)
                {
                    self.emit(
                        call.span.start,
                        format!("system '{sys}' calls world.{method}(..., {comp}) without declaring read access"),
                        format!("Add {comp} to the reads of system '{sys}'"),
                    );
                }
            }
            "set" | "insert" | "remove" => {
                if let Some(arg) = call.arguments.get(1).and_then(|a| a.as_expression())
                    && let Some(comp) = self.static_schema(arg)
                    && !self.declared.write_comps.contains(&comp)
                {
                    self.emit(
                        call.span.start,
                        format!("system '{sys}' calls world.{method}(..., {comp}) without declaring write access"),
                        format!("Add {comp} to the writes of system '{sys}'"),
                    );
                }
            }
            "resource" => {
                if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression())
                    && let Some(res) = self.static_schema(arg)
                    // Every system may read the clock.
                    && res != "og.Time"
                    && !self.declared.read_res.contains(&res)
                    && !self.declared.write_res.contains(&res)
                {
                    self.emit(
                        call.span.start,
                        format!("system '{sys}' reads resource {res} via world.resource({res}) without declaring access"),
                        format!("Add {res} to the reads of system '{sys}' (its writes if it changes it)"),
                    );
                }
            }
            "events" | "removed" => {
                if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression())
                    && let Some(name) = self.static_schema(arg)
                    && !self.declared.read_comps.contains(&name)
                {
                    self.emit(
                        call.span.start,
                        format!("system '{sys}' calls world.{method}({name}) without declaring read access"),
                        format!("Add {name} to the reads of system '{sys}'"),
                    );
                }
            }
            "emit" => {
                if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression())
                    && let Some(name) = self.static_schema(arg)
                    && !self.declared.write_comps.contains(&name)
                {
                    self.emit(
                        call.span.start,
                        format!("system '{sys}' calls world.emit({name}, ...) without declaring write access"),
                        format!("Add {name} to the writes of system '{sys}'"),
                    );
                }
            }
            "setResource" | "insertResource" => {
                if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression())
                    && let Some(res) = self.static_schema(arg)
                    && !self.declared.write_res.contains(&res)
                {
                    self.emit(
                        call.span.start,
                        format!("system '{sys}' writes resource {res} via world.{method} without declaring write access"),
                        format!("Add {res} to the writes of system '{sys}'"),
                    );
                }
            }
            _ => {}
        }
    }

    fn check_commands_call(&mut self, call: &CallExpression<'a>, method: &str) {
        if !self.declared.commands_allowed
            && matches!(method, "spawn" | "despawn" | "insert" | "remove" | "emit")
        {
            let sys = &self.declared.system_name;
            self.emit(
                call.span.start,
                format!("system '{sys}' calls commands.{method}(...) while `commands: false` is declared"),
                format!("Set `commands: true` on system '{sys}' to use commands.{method}"),
            );
        }
    }

    fn check_resource_write_target(&mut self, target: &AssignmentTarget<'_>, offset: u32) {
        let AssignmentTarget::StaticMemberExpression(member) = target else {
            return;
        };
        let res_name = match member.object.get_inner_expression() {
            Expression::Identifier(id) => self.resource_vars.get(id.name.as_str()).cloned(),
            Expression::CallExpression(call) => extract_world_resource_call(call, self),
            _ => None,
        };
        if let Some(res) = res_name
            && !self.declared.write_res.contains(&res)
        {
            let sys = &self.declared.system_name;
            self.emit(
                offset,
                format!("system '{sys}' mutates resource {res} without declaring write access"),
                format!("Add {res} to the writes of system '{sys}'"),
            );
        }
    }
}

impl<'a> Visit<'a> for BodyChecker<'a, '_> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        if let (BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init)
            && let Expression::CallExpression(call) = init.get_inner_expression()
            && let Some(res) = extract_world_resource_call(call, self)
        {
            self.resource_vars.insert(id.name.to_string(), res);
        }
        walk::walk_variable_declarator(self, decl);
    }

    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        self.check_resource_write_target(&expr.left, expr.span.start);
        walk::walk_assignment_expression(self, expr);
    }

    fn visit_new_expression(&mut self, expr: &NewExpression<'a>) {
        if let Expression::Identifier(id) = expr.callee.get_inner_expression()
            && id.name == "Date"
            && expr.arguments.is_empty()
        {
            let sys = &self.declared.system_name;
            self.emit_code(
                DETERMINISM_CODE,
                expr.span.start,
                format!(
                    "system '{sys}' calls new Date() which reads non-deterministic wall-clock time"
                ),
                "Read simulation time from world.resource(og.Time) instead".into(),
            );
        }
        walk::walk_new_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        // An og function that lists writes (the IDL's `writes`): the runtime
        // refuses the call from a system that lacks any of them.
        if let Some(path) = static_dotted_ident(&call.callee)
            && let Some((_, writes)) = og_api::consts::CALL_WRITES
                .iter()
                .find(|(listed, _)| *listed == path)
        {
            let missing: Vec<&str> = writes
                .iter()
                .copied()
                .filter(|name| {
                    !self.declared.write_comps.contains(*name)
                        && !self.declared.write_res.contains(*name)
                })
                .collect();
            if !missing.is_empty() {
                let sys = &self.declared.system_name;
                let missing = missing.join(", ");
                self.emit(
                    call.span.start,
                    format!("system '{sys}' calls {path} without {missing} among its writes"),
                    format!("Add {missing} to the writes of system '{sys}'"),
                );
            }
        }
        match call.callee.get_inner_expression() {
            Expression::StaticMemberExpression(m) => {
                if let Expression::Identifier(obj) = m.object.get_inner_expression() {
                    if obj.name == "world" {
                        self.check_world_call(call, m.property.name.as_str());
                    } else if obj.name == "commands" {
                        self.check_commands_call(call, m.property.name.as_str());
                    } else if obj.name == "Math" && m.property.name == "random" {
                        let sys = &self.declared.system_name;
                        self.emit_code(
                            DETERMINISM_CODE,
                            call.span.start,
                            format!("system '{sys}' calls Math.random() which breaks simulation determinism"),
                            "Use og.rng (seeded deterministic RNG) instead".into(),
                        );
                    } else if (obj.name == "Date" || obj.name == "performance")
                        && m.property.name == "now"
                    {
                        let sys = &self.declared.system_name;
                        let call_name = format!("{}.now()", obj.name);
                        self.emit_code(
                            DETERMINISM_CODE,
                            call.span.start,
                            format!("system '{sys}' calls {call_name} which reads non-deterministic wall-clock time"),
                            "Read simulation time from world.resource(og.Time) instead".into(),
                        );
                    }
                }
            }
            Expression::Identifier(id) if self.depth < MAX_HELPER_HOPS => {
                let name = id.name.as_str();
                if !self.visited_helpers.contains(name)
                    && let Some(helper) = self.helpers.get(name)
                {
                    self.visited_helpers.insert(name.to_string());
                    match helper {
                        HelperFn::Block(body, params) => {
                            let mut sub = BodyChecker::new(
                                self.source,
                                self.declared,
                                self.helpers,
                                params.clone(),
                                self.depth + 1,
                                self.visited_helpers,
                                self.findings,
                            );
                            sub.visit_function_body(body);
                        }
                        HelperFn::Expr(expr, params) => {
                            let mut sub = BodyChecker::new(
                                self.source,
                                self.declared,
                                self.helpers,
                                params.clone(),
                                self.depth + 1,
                                self.visited_helpers,
                                self.findings,
                            );
                            sub.visit_expression(expr);
                        }
                    }
                    self.visited_helpers.remove(name);
                }
            }
            _ => {}
        }
        walk::walk_call_expression(self, call);
    }
}

fn extract_world_resource_call(
    call: &CallExpression<'_>,
    checker: &BodyChecker<'_, '_>,
) -> Option<String> {
    let Expression::StaticMemberExpression(m) = call.callee.get_inner_expression() else {
        return None;
    };
    if m.property.name != "resource" {
        return None;
    }
    let Expression::Identifier(obj) = m.object.get_inner_expression() else {
        return None;
    };
    if obj.name != "world" {
        return None;
    }
    let arg = call.arguments.first()?.as_expression()?;
    checker.static_schema(arg)
}

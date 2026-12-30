//! AST body walker for `OG9120` (`defineSystem` `run` body + 2 hops of helpers).

use super::{
    AccessFinding, CLOCK, CLOCK_FIX, CODE, DETERMINISM_CODE, DeclaredAccess, HelperFn,
    MAX_HELPER_HOPS, Module, line_col, origin, static_dotted_ident,
};
use oxc_ast::ast::{
    AssignmentExpression, AssignmentTarget, BindingPattern, CallExpression, Expression,
    NewExpression, VariableDeclarator,
};
use oxc_ast_visit::{Visit, walk};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct BodyChecker<'a, 's> {
    modules: &'s [Module<'a>],
    /// The file the system is defined in: its names are the declared ones.
    home: usize,
    /// The file the body being walked is in: the system's own or a helper's.
    module: usize,
    declared: &'s DeclaredAccess,
    dynamic_locals: BTreeSet<String>,
    /// Local variables bound to `world.resource(R)` so subsequent mutations flag missing `resourcesWrite`.
    resource_vars: BTreeMap<String, String>,
    depth: usize,
    visited_helpers: &'s mut BTreeSet<(usize, String)>,
    findings: &'s mut Vec<(usize, AccessFinding)>,
}

impl<'a, 's> BodyChecker<'a, 's> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn new(
        modules: &'s [Module<'a>],
        home: usize,
        module: usize,
        declared: &'s DeclaredAccess,
        dynamic_locals: BTreeSet<String>,
        depth: usize,
        visited_helpers: &'s mut BTreeSet<(usize, String)>,
        findings: &'s mut Vec<(usize, AccessFinding)>,
    ) -> Self {
        Self {
            modules,
            home,
            module,
            declared,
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

    fn emit_code(&mut self, code: u32, offset: u32, mut message: String, fix: String) {
        let (line, col) = line_col(self.modules[self.module].source, offset as usize);
        if self.module != self.home {
            // Written in a helper's file, fixed where the system is declared.
            message = format!(
                "{message} (the system is in {})",
                self.modules[self.home].rel
            );
        }
        if self.findings.iter().any(|(file, f)| {
            *file == self.module
                && f.code == code
                && f.line == line
                && f.col == col
                && f.message == message
        }) {
            return;
        }
        self.findings.push((
            self.module,
            AccessFinding {
                code,
                line,
                col,
                system: self.declared.system_name.clone(),
                message,
                fix,
            },
        ));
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
        if self.module == self.home || path.starts_with("og.") {
            return Some(path);
        }
        // A helper of another file names a game's own record its way: read it as the
        // system's file names the same declaration, which is how the system declares it. A
        // name whose declaration cannot be found is not checked.
        if path.contains('.') {
            return None;
        }
        origin(self.modules, self.module, &path).map(|declaration| self.home_name(declaration))
    }

    /// What the system's file calls a declaration, or the declaration's own name: a file
    /// without it in scope cannot have listed it.
    fn home_name(&self, declaration: (usize, String)) -> String {
        let home = &self.modules[self.home];
        home.imports
            .keys()
            .chain(&home.declared)
            .find(|name| origin(self.modules, self.home, name).as_ref() == Some(&declaration))
            .cloned()
            .unwrap_or(declaration.1)
    }

    /// `screens.request(world, ...)` sends the stack's event, `screens.Request`.
    fn check_screen_request(&mut self, call: &CallExpression<'a>, stack: &str) {
        if self.dynamic_locals.contains(stack) {
            return;
        }
        let Some(declaration) = origin(self.modules, self.module, stack)
            .filter(|(module, name)| self.modules[*module].screen_stacks.contains(name))
        else {
            return;
        };
        let event = format!("{}.Request", self.home_name(declaration));
        if self.declared.write_comps.contains(&event) {
            return;
        }
        let sys = &self.declared.system_name;
        self.emit(
            call.span.start,
            format!("system '{sys}' calls {stack}.request without declaring write access to the event it sends"),
            format!("Add {event} to the writes of system '{sys}'"),
        );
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
                        component_fix("read", &comp, sys),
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
                        component_fix("write", &comp, sys),
                    );
                }
            }
            "resource" => {
                if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression())
                    && let Some(res) = self.static_schema(arg)
                    // Every system may read the clock.
                    && res != CLOCK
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
                {
                    self.check_resource_write(
                        call.span.start,
                        &res,
                        &format!("writes resource {res} via world.{method}"),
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
        if let Some(res) = res_name {
            self.check_resource_write(offset, &res, &format!("mutates resource {res}"));
        }
    }

    /// A write to a resource, `doing` what: the clock's is refused, any other
    /// one's must be declared.
    fn check_resource_write(&mut self, offset: u32, res: &str, doing: &str) {
        let sys = &self.declared.system_name;
        if res == CLOCK {
            self.emit(
                offset,
                format!("system '{sys}' {doing}, which only the engine sets"),
                CLOCK_FIX.into(),
            );
        } else if !self.declared.write_res.contains(res) {
            self.emit(
                offset,
                format!("system '{sys}' {doing} without declaring write access"),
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
        // An og function that lists reads or writes (the IDL's `reads` and
        // `writes`): the runtime refuses the call from a system that lacks
        // any of them.
        if let Some(path) = static_dotted_ident(&call.callee)
            && let Some((_, reads, writes)) = og_api::consts::CALL_ACCESS
                .iter()
                .find(|(listed, _, _)| *listed == path)
        {
            let written = |name: &str| {
                self.declared.write_comps.contains(name) || self.declared.write_res.contains(name)
            };
            let read = |name: &str| {
                self.declared.read_comps.contains(name) || self.declared.read_res.contains(name)
            };
            let unread: Vec<&str> = reads
                .iter()
                .copied()
                .filter(|name| !read(name) && !written(name))
                .collect();
            let unwritten: Vec<&str> = writes
                .iter()
                .copied()
                .filter(|name| !written(name))
                .collect();
            let sys = self.declared.system_name.clone();
            if !unread.is_empty() {
                let missing = unread.join(", ");
                self.emit(
                    call.span.start,
                    format!("system '{sys}' calls {path} without {missing} among its reads"),
                    format!("Add {missing} to the reads of system '{sys}'"),
                );
            }
            if !unwritten.is_empty() {
                let missing = unwritten.join(", ");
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
                    } else if m.property.name == "request" {
                        self.check_screen_request(call, obj.name.as_str());
                    } else if obj.name == "Math" && m.property.name == "random" {
                        let sys = &self.declared.system_name;
                        self.emit_code(
                            DETERMINISM_CODE,
                            call.span.start,
                            format!("system '{sys}' calls Math.random() which breaks simulation determinism"),
                            "Draw from world.resource(og.Rng) (seeded, in every snapshot) instead".into(),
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
                // A helper of this file, or one imported from another file of the project.
                let here = &self.modules[self.module];
                let target = if here.helpers.contains_key(id.name.as_str()) {
                    Some((self.module, id.name.to_string()))
                } else {
                    here.imports.get(id.name.as_str()).cloned()
                };
                if let Some((module, name)) = target
                    && !self.visited_helpers.contains(&(module, name.clone()))
                    && let Some(helper) = self.modules[module].helpers.get(&name)
                {
                    self.visited_helpers.insert((module, name.clone()));
                    let (HelperFn::Block(_, params) | HelperFn::Expr(_, params)) = helper;
                    let mut sub = BodyChecker::new(
                        self.modules,
                        self.home,
                        module,
                        self.declared,
                        params.clone(),
                        self.depth + 1,
                        self.visited_helpers,
                        self.findings,
                    );
                    match helper {
                        HelperFn::Block(body, _) => sub.visit_function_body(body),
                        HelperFn::Expr(expr, _) => sub.visit_expression(expr),
                    }
                    self.visited_helpers.remove(&(module, name));
                }
            }
            _ => {}
        }
        walk::walk_call_expression(self, call);
    }
}

/// Where a component a system reaches through the world is declared: `reads`
/// and `writes` are also what its query asks of every entity, so naming it
/// there can leave the system none.
fn component_fix(access: &str, comp: &str, sys: &str) -> String {
    format!(
        "Add {comp} to access.{access} of system '{sys}'; in its {access}s its query also matches only entities that have {comp}"
    )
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

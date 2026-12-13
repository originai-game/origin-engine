//! Possible dependencies, not observed causality. Module bindings and static
//! member names join across files. Sites are direct decimal initializers and
//! comparison boundaries in systems and their possible helpers.
use crate::project;
use og_core::reflect::source::schemars::{self, JsonSchema};
use oxc_allocator::Allocator;
use oxc_ast::{AstKind, ast::*};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::{GetSpan, SourceType};
use serde::Serialize;
use std::{collections::BTreeSet, path::Path};

#[derive(Clone, Debug, Serialize, JsonSchema)]
pub struct Node {
    file: String,
    line: usize,
    kind: &'static str,
    name: String,
    reads: BTreeSet<String>,
    writes: BTreeSet<String>,
    literals: Vec<Literal>,
}

#[derive(Clone, Debug, Serialize, JsonSchema)]
struct Literal {
    name: String,
    /// Zero-based UTF-16 code units, as used by JavaScript String.slice.
    offset: usize,
    text: String,
}

pub(super) fn index(root: &Path) -> Vec<Node> {
    let mut files = Vec::new();
    for dir in ["src", "content"] {
        let dir = root.join(dir);
        // The cook's walker skips child links, but trusts its starting directory.
        if dir.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            project::sources(&dir, &mut files);
        }
    }
    files.sort();
    let mut nodes = Vec::new();
    for path in files {
        let Ok(relative) = path.strip_prefix(root) else {
            continue;
        };
        if relative.components().any(|c| {
            matches!(
                c.as_os_str().to_str(),
                Some("test" | "tests" | "__tests__" | "schema" | "schemas")
            )
        }) || relative
            .file_stem()
            .and_then(|s| s.to_str())
            .is_none_or(|s| {
                matches!(
                    s.rsplit('.').next(),
                    Some("test" | "spec" | "schema" | "schemas" | "og" | "d")
                )
            })
        {
            continue;
        }
        if let Ok(source) = std::fs::read_to_string(&path) {
            analyze(&project::typescript_path(relative), &source, &mut nodes);
        }
    }
    // A helper used only to report facts must not become an editable boundary.
    let mut reachable = BTreeSet::new();
    for node in nodes.iter().filter(|n| n.kind == "system") {
        reachable.extend(node.reads.iter().cloned());
    }
    loop {
        let count = reachable.len();
        for node in &nodes {
            if node.kind == "function" && reachable.contains(&node.name) {
                reachable.extend(node.reads.iter().cloned());
            }
        }
        if count == reachable.len() {
            break;
        }
    }
    for node in &mut nodes {
        if node.kind == "function" && !reachable.contains(&node.name) {
            node.literals.clear();
        }
    }
    nodes
}

fn analyze(file: &str, source: &str, nodes: &mut Vec<Node>) {
    let allocator = Allocator::default();
    let Ok(kind) = SourceType::from_path(file) else {
        return;
    };
    let parsed = Parser::new(&allocator, source, kind).parse();
    if parsed.diagnostics.has_errors() {
        return;
    }
    let sem = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program)
        .semantic;
    let root = sem.scoping().root_scope_id();
    let mut lines = vec![0];
    lines.extend(source.match_indices('\n').map(|(i, _)| i + 1));
    let new = |kind, name: &str, start: u32| Node {
        file: file.into(),
        line: lines.partition_point(|&i| i <= start as usize),
        kind,
        name: name.into(),
        reads: BTreeSet::new(),
        writes: BTreeSet::new(),
        literals: Vec::new(),
    };
    for ast in sem.nodes().iter() {
        match ast.kind() {
            AstKind::VariableDeclarator(d)
                if ast.scope_id() == root
                    && matches!(sem.nodes().parent_kind(ast.id()), AstKind::VariableDeclaration(v) if v.kind.is_const()) =>
            {
                let (BindingPattern::BindingIdentifier(id), Some(init)) = (&d.id, &d.init) else {
                    continue;
                };
                let name = id.name.as_str();
                let init = init.get_inner_expression();
                let kind = match init {
                    Expression::FunctionExpression(_) | Expression::ArrowFunctionExpression(_) => {
                        "function"
                    }
                    Expression::CallExpression(call)
                        if matches!(
                            call.callee_name(),
                            Some("defineSystem" | "defineResource" | "defineComponent")
                        ) =>
                    {
                        continue;
                    }
                    _ => "const",
                };
                let mut node = new(kind, name, d.span.start);
                node.writes.insert(name.into());
                if name == "facts" {
                    node.kind = "facts";
                }
                if node.kind == "const" {
                    node.literal(init, source);
                }
                Access {
                    sem: &sem,
                    node: &mut node,
                }
                .visit_expression(init);
                nodes.push(node);
            }
            AstKind::Function(f) if f.is_function_declaration() && ast.scope_id() == root => {
                let (Some(id), Some(body)) = (&f.id, &f.body) else {
                    continue;
                };
                let name = id.name.as_str();
                let mut node = new(
                    if name == "facts" { "facts" } else { "function" },
                    name,
                    f.span.start,
                );
                node.writes.insert(name.into());
                Access {
                    sem: &sem,
                    node: &mut node,
                }
                .visit_function_body(body);
                nodes.push(node);
            }
            AstKind::ObjectProperty(prop)
                if prop.key.is_specific_static_name("facts") && !prop.computed =>
            {
                let mut node = new("facts", "facts", prop.span.start);
                Access {
                    sem: &sem,
                    node: &mut node,
                }
                .visit_expression(&prop.value);
                nodes.push(node);
            }
            AstKind::CallExpression(call) => {
                let Some(first) = call.arguments.first().and_then(Argument::as_expression) else {
                    continue;
                };
                match call.callee_name() {
                    Some("defineSystem") => {
                        let Expression::StringLiteral(label) = first else {
                            continue;
                        };
                        let Some(name) = label.value.as_str() else {
                            continue;
                        };
                        let mut node = new("system", name, call.span.start);
                        let mut access = Access {
                            sem: &sem,
                            node: &mut node,
                        };
                        if let Some(Expression::ObjectExpression(spec)) =
                            call.arguments.get(1).and_then(Argument::as_expression)
                        {
                            access.components(spec);
                        }
                        if let Some(body) = call.arguments.get(2) {
                            access.visit_argument(body);
                        }
                        nodes.push(node);
                    }
                    Some("table") if file.starts_with("content/") => {
                        let Some(Expression::ArrayExpression(rows)) = property(first, "rows")
                        else {
                            continue;
                        };
                        for row in &rows.elements {
                            let Some(Expression::ObjectExpression(values)) =
                                row.as_expression().and_then(|e| property(e, "values"))
                            else {
                                continue;
                            };
                            for item in &values.properties {
                                let ObjectPropertyKind::ObjectProperty(field) = item else {
                                    continue;
                                };
                                if field.computed {
                                    continue;
                                }
                                let Some(key) = field.key.static_name() else {
                                    continue;
                                };
                                let Some(name) = key.as_str() else { continue };
                                let mut node = new("table", name, field.span.start);
                                node.literal(field.value.get_inner_expression(), source);
                                if !node.literals.is_empty() {
                                    node.writes.insert(name.into());
                                    nodes.push(node);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
}

fn property<'a>(expr: &'a Expression<'a>, name: &str) -> Option<&'a Expression<'a>> {
    let Expression::ObjectExpression(obj) = expr.get_inner_expression() else {
        return None;
    };
    Some(obj.find_property(name)?.value.get_inner_expression())
}

impl Node {
    fn literal(&mut self, expr: &Expression<'_>, source: &str) {
        if !matches!(expr, Expression::NumericLiteral(_))
            && !matches!(expr,
            Expression::UnaryExpression(u) if u.operator.as_str() == "-" && matches!(u.argument, Expression::NumericLiteral(_)))
        {
            return;
        }
        let span = expr.span();
        let text = span.source_text(source);
        // Require a whole finite decimal; never replace part of a token or a comment.
        if serde_json::from_str::<f64>(text).is_ok_and(f64::is_finite) {
            self.literals.push(Literal {
                name: self.name.clone(),
                offset: source[..span.start as usize].encode_utf16().count(),
                text: text.into(),
            });
        }
    }
}

struct Access<'s, 'a> {
    sem: &'s Semantic<'a>,
    node: &'s mut Node,
}

impl<'a> Access<'_, 'a> {
    fn components(&mut self, spec: &ObjectExpression<'a>) {
        for key in [
            "reads",
            "read",
            "resources",
            "writes",
            "write",
            "resourcesWrite",
        ] {
            if let Some(Expression::ArrayExpression(array)) = spec
                .find_property(key)
                .map(|p| p.value.get_inner_expression())
            {
                for item in &array.elements {
                    let name = match item.as_expression() {
                        Some(Expression::Identifier(id)) => self.binding(id),
                        Some(Expression::StaticMemberExpression(m)) => m.property.name.as_str(),
                        _ => continue,
                    };
                    if matches!(key, "writes" | "write" | "resourcesWrite") {
                        self.node.writes.insert(name.into());
                    } else {
                        self.node.reads.insert(name.into());
                    }
                }
            }
        }
        if let Some(Expression::ObjectExpression(access)) = spec
            .find_property("access")
            .map(|p| p.value.get_inner_expression())
        {
            self.components(access);
        }
    }

    fn binding(&self, id: &IdentifierReference<'a>) -> &'a str {
        let scopes = self.sem.scoping();
        if let Some(symbol) = id
            .reference_id
            .get()
            .and_then(|r| scopes.get_reference(r).symbol_id())
            && let AstKind::ImportSpecifier(s) =
                self.sem.nodes().kind(scopes.symbol_declaration(symbol))
        {
            return s.imported.name().as_str();
        }
        id.name.as_str()
    }

    fn facts(&mut self, expr: &Expression<'_>) {
        if self.node.kind == "facts"
            && let Expression::ObjectExpression(object) = expr.get_inner_expression()
        {
            for item in &object.properties {
                if let ObjectPropertyKind::ObjectProperty(prop) = item
                    && !prop.computed
                    && let Some(key) = prop.key.static_name()
                    && let Some(name) = key.as_str()
                {
                    self.node.writes.insert(format!("facts.{name}"));
                }
            }
        }
    }
}

impl<'a> Visit<'a> for Access<'_, 'a> {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        match call.callee_name() {
            // Assertions are observations, never a means to repair gameplay.
            Some("always" | "sometimes" | "reachable" | "assert") => return,
            Some("insert" | "set") => {
                let component = call.arguments.get(1).and_then(Argument::as_expression);
                let name = match component {
                    Some(Expression::Identifier(id)) => Some(self.binding(id)),
                    Some(Expression::StaticMemberExpression(m)) => Some(m.property.name.as_str()),
                    _ => None,
                };
                if call.arguments.len() >= 3
                    && let Some(name) = name
                {
                    self.node.writes.insert(name.into());
                }
            }
            _ => {}
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_binary_expression(&mut self, binary: &BinaryExpression<'a>) {
        let token = binary.operator.as_str();
        if matches!(self.node.kind, "system" | "function")
            && matches!(token, "<" | "<=" | ">" | ">=")
            && !self
                .sem
                .nodes()
                .ancestor_kinds(binary.node_id.get())
                .any(|kind| match kind {
                    AstKind::ForStatement(f) => f
                        .test
                        .as_ref()
                        .is_some_and(|test| test.span().contains_inclusive(binary.span)),
                    AstKind::WhileStatement(w) => w.test.span().contains_inclusive(binary.span),
                    AstKind::DoWhileStatement(w) => w.test.span().contains_inclusive(binary.span),
                    _ => false,
                })
        {
            // Oxc spans the operands, not the operator. A comment in the gap
            // can contain an identical token; never offer that offset.
            let source = self.sem.source_text();
            let start = binary.left.span().end as usize;
            let gap = &source[start..binary.right.span().start as usize];
            if let Some(at) = gap
                .match_indices(token)
                .map(|(i, _)| start + i)
                .find(|&i| !self.sem.is_inside_comment(i as u32))
            {
                self.node.literals.push(Literal {
                    name: "boundary".into(),
                    offset: source[..at].encode_utf16().count(),
                    text: token.into(),
                });
            }
        }
        walk::walk_binary_expression(self, binary);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.node.reads.insert(self.binding(id).into());
    }

    fn visit_member_expression(&mut self, member: &MemberExpression<'a>) {
        if let Some(name) = member.static_property_name().and_then(|s| s.as_str()) {
            self.node.reads.insert(name.into());
        }
        walk::walk_member_expression(self, member);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        if let Some(name) = assignment.left.get_identifier_name() {
            self.node.writes.insert(name.into());
        }
        walk::walk_assignment_expression(self, assignment);
    }

    fn visit_update_expression(&mut self, update: &UpdateExpression<'a>) {
        if let Some(name) = update.argument.get_identifier_name() {
            self.node.writes.insert(name.into());
        }
        walk::walk_update_expression(self, update);
    }

    fn visit_return_statement(&mut self, ret: &ReturnStatement<'a>) {
        if let Some(expr) = &ret.argument {
            self.facts(expr);
        }
        walk::walk_return_statement(self, ret);
    }

    fn visit_arrow_function_body(&mut self, body: &ArrowFunctionBody<'a>) {
        if let Some(expr) = body.as_expression() {
            self.facts(expr);
        }
        walk::walk_arrow_function_body(self, body);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn facts_link_to_system_and_each_imported_constant() {
        let mut nodes = Vec::new();
        analyze(
            "src/params.ts",
            "// 🚀\nexport const extra=0, multiplier=1;",
            &mut nodes,
        );
        analyze(
            "src/main.tsx",
            r#"import {extra as bonus, multiplier} from './params';
            defineSystem('Sim', {writes: [Tally]}, () => { t.value.total += bonus + multiplier * score() });
            function score() { return 2; }
            og.game({facts(world) { const t = world.resource(Tally); return {total:t.ok?t.value.total:0} }});"#,
            &mut nodes,
        );
        let [extra, multiplier, sim, score, facts] = nodes.as_slice() else {
            panic!("{nodes:?}")
        };
        assert_eq!(extra.line, 2);
        assert_eq!(extra.literals[0].offset, 25);
        for constant in [extra, multiplier] {
            assert_eq!(constant.writes, BTreeSet::from([constant.name.clone()]));
            assert_eq!(constant.literals[0].name, constant.name);
            assert!(sim.reads.contains(&constant.name));
        }
        assert_eq!(sim.name, "Sim");
        assert!(sim.reads.contains(&score.name));
        assert!(sim.writes.contains("total") && sim.writes.contains("Tally"));
        assert_eq!(facts.writes, BTreeSet::from(["facts.total".into()]));
        assert!(facts.reads.contains("total"));
        assert!(facts.literals.is_empty());
    }

    #[test]
    fn boundaries_are_exact_and_limited_to_systems_and_helpers() {
        use std::fs;
        let root = std::env::temp_dir().join(format!("og-influence-{}", std::process::id()));
        fs::create_dir(&root).unwrap();
        let src = root.join("src");
        fs::create_dir_all(src.join("schema")).unwrap();
        let text = r#"// 🏃
            const allowed = (x:number) => x /* <= */ <= 5 && x>0;
            defineSystem('Run', {}, () => {
                if (allowed(t) && t>=1 && t<3) t++;
                for(let i=0; i<9; i++) world.insert(i, og.Vehicle, {});
                og.assert.always(t>9, 'invariant');
            });
            function report() { return tick < 3; }
            og.game({facts: () => ({won: report() && t >= 3})});"#;
        for file in ["main.ts", "spec.test.tsx", "schema/types.ts", "other.og.ts"] {
            fs::write(src.join(file), text).unwrap();
        }
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(&src, root.join("content")).unwrap();
            std::os::unix::fs::symlink(src.join("main.ts"), src.join("link.ts")).unwrap();
        }
        let nodes = index(&root);
        fs::remove_dir_all(root).unwrap();
        let [helper, system, report, facts] = nodes.as_slice() else {
            panic!("{nodes:?}")
        };
        assert_eq!(helper.file, "src/main.ts");
        assert!(system.writes.contains("Vehicle"));
        assert!(facts.writes.contains("facts.won"));
        assert!(facts.literals.is_empty() && report.literals.is_empty());
        let sites: Vec<_> = helper
            .literals
            .iter()
            .chain(&system.literals)
            .map(|site| {
                assert_eq!(site.name, "boundary");
                (site.text.as_str(), site.offset)
            })
            .collect();
        let expected = ["<= 5", ">0", ">=1", "<3"].map(|s| {
            (
                s.trim_end_matches([' ', '0', '1', '3', '5']),
                text[..text.find(s).unwrap()].encode_utf16().count(),
            )
        });
        assert_eq!(sites, expected);
    }

    #[test]
    fn table_sites_require_a_whole_decimal() {
        let mut nodes = Vec::new();
        analyze(
            "content/items.ts",
            "export default file.table({rows:[{values:{damage:-1.25, color:0xff, count:1+2, nested:[3]}}]});",
            &mut nodes,
        );
        assert_eq!(nodes.len(), 1);
        assert_eq!(nodes[0].literals[0].text, "-1.25");
        assert!(nodes[0].writes.contains("damage"));
    }
}

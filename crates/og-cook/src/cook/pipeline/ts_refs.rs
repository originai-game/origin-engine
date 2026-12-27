//! Static asset references and conservative computed-load prefixes in game code.
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    CallExpression, Expression, IdentifierName, IdentifierReference, ImportDeclarationSpecifier,
    ImportOrExportKind, JSXIdentifier, JSXText, Statement, StaticMemberExpression, StringLiteral,
    TemplateLiteral,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_semantic::{Scoping, SemanticBuilder, SymbolId};
use oxc_span::{GetSpan, SourceType};
use std::collections::BTreeSet;
use std::ops::Range;
use std::path::Path;

#[derive(Clone, Debug)]
pub struct Literal {
    pub value: String,
    pub range: Range<usize>,
}

#[derive(Clone, Debug)]
pub struct Computed {
    pub prefix: String,
    pub line: usize,
}

#[derive(Default)]
pub struct References {
    pub literals: Vec<Literal>,
    /// The literals a known loader is given as its path.
    pub loads: Vec<Literal>,
    pub computed: Vec<Computed>,
    /// Every name the code reads: identifiers it references and the
    /// properties it reads by name (`og.render.raycast` reads `raycast`).
    pub names: BTreeSet<String>,
    /// The code reads or writes a name of an icon: `<Icon>`, `hasIcon`, or
    /// an `icon` (`spentIcon`, ...) given to a component or kept in a record.
    pub icons: bool,
    /// The text between the substitutions of each template with some
    /// (`p-2 ${x} hyphens-auto` holds `p-2 ` and ` hyphens-auto`): what a
    /// class list built in a template writes, which is no asset path.
    pub fragments: Vec<String>,
    /// What each template that starts as a path starts with
    /// (`base/ui/skin/${name}`): the ids it can write, whatever takes them.
    pub paths: Vec<String>,
}

fn names_icon(name: &str) -> bool {
    name == "icon" || name.ends_with("Icon")
}

/// Parse instead of matching source text: comments, escapes, regex literals,
/// multiline calls, TS assertions and template interpolation retain their meaning.
pub fn parse(path: &Path, text: &str) -> Result<References, String> {
    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).map_err(|e| e.to_string())?;
    let parsed = Parser::new(&allocator, text, source_type).parse();
    if !parsed.diagnostics.is_empty() {
        return Err(format!(
            "{}: cannot analyse asset references in invalid TypeScript",
            path.display()
        ));
    }
    let semantics = SemanticBuilder::new()
        .with_check_syntax_error(true)
        .build(&parsed.program);
    if !semantics.diagnostics.is_empty() {
        return Err(format!(
            "{}: cannot analyse asset references in invalid TypeScript",
            path.display()
        ));
    }
    let mut visitor = Visitor {
        text,
        scoping: semantics.semantic.scoping(),
        refs: References::default(),
        engines: BTreeSet::new(),
        namespaces: BTreeSet::new(),
        handled: BTreeSet::new(),
    };
    for statement in &parsed.program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.source.value != "@origingame/engine"
            || import.import_kind != ImportOrExportKind::Value
        {
            continue;
        }
        for specifier in import.specifiers.iter().flatten() {
            match specifier {
                ImportDeclarationSpecifier::ImportSpecifier(s)
                    if s.import_kind == ImportOrExportKind::Value && s.imported.name() == "og" =>
                {
                    visitor.engines.insert(s.local.symbol_id());
                }
                ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                    visitor.namespaces.insert(s.local.symbol_id());
                }
                _ => {}
            }
        }
    }
    visitor.visit_program(&parsed.program);
    Ok(visitor.refs)
}

struct Visitor<'s> {
    text: &'s str,
    scoping: &'s Scoping,
    refs: References,
    engines: BTreeSet<SymbolId>,
    namespaces: BTreeSet<SymbolId>,
    handled: BTreeSet<u32>,
}

fn literal(expr: &Expression<'_>) -> Option<String> {
    match expr.get_inner_expression() {
        Expression::StringLiteral(s) => s.value.as_str().map(str::to_owned),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => {
            t.quasis.first()?.value.cooked?.as_str().map(str::to_owned)
        }
        _ => None,
    }
}

/// A path that is one of its literals (`a ? "x" : "y"`): its literals are
/// its references, and it loads nothing else.
fn literals_only(expr: &Expression<'_>) -> bool {
    match expr.get_inner_expression() {
        Expression::ConditionalExpression(c) => {
            literals_only(&c.consequent) && literals_only(&c.alternate)
        }
        e => literal(e).is_some(),
    }
}

/// The literals a path is one of.
fn path_literals(expr: &Expression<'_>, out: &mut Vec<Literal>) {
    if let Expression::ConditionalExpression(c) = expr.get_inner_expression() {
        path_literals(&c.consequent, out);
        path_literals(&c.alternate, out);
    } else if let Some(value) = literal(expr) {
        let span = expr.span();
        out.push(Literal {
            value,
            range: span.start as usize..span.end as usize,
        });
    }
}

fn prefix(expr: &Expression<'_>) -> String {
    if let Some(value) = literal(expr) {
        return value;
    }
    match expr.get_inner_expression() {
        Expression::ConditionalExpression(c) => {
            let (a, b) = (prefix(&c.consequent), prefix(&c.alternate));
            let common = a
                .char_indices()
                .zip(b.chars())
                .find(|((_, x), y)| x != y)
                .map_or(a.len().min(b.len()), |((i, _), _)| i);
            a[..common].to_string()
        }
        Expression::TemplateLiteral(t) => prefix_of(t),
        Expression::BinaryExpression(b) if b.operator.as_str() == "+" => prefix(&b.left),
        _ => String::new(),
    }
}

/// The text a template starts with.
fn prefix_of(t: &TemplateLiteral<'_>) -> String {
    t.quasis
        .first()
        .and_then(|q| q.value.cooked)
        .and_then(|s| s.as_str())
        .unwrap_or_default()
        .to_string()
}

impl Visitor<'_> {
    fn binding(&self, expr: &Expression<'_>, symbols: &BTreeSet<SymbolId>) -> bool {
        matches!(expr.get_inner_expression(), Expression::Identifier(id)
            if id.reference_id.get()
                .and_then(|r| self.scoping.get_reference(r).symbol_id())
                .is_some_and(|symbol| symbols.contains(&symbol)))
    }

    fn engine(&self, expr: &Expression<'_>) -> bool {
        self.binding(expr, &self.engines)
            || expr
                .get_inner_expression()
                .as_member_expression()
                .is_some_and(|member| {
                    member
                        .static_property_name()
                        .is_some_and(|name| name == "og")
                        && self.binding(member.object(), &self.namespaces)
                })
    }

    fn load_namespace(&self, expr: &Expression<'_>) -> bool {
        expr.get_inner_expression()
            .as_member_expression()
            .is_some_and(|namespace| {
                namespace
                    .static_property_name()
                    .is_some_and(|name| name == "load")
                    && self.engine(namespace.object())
            })
    }

    /// A call of a known loader: the index of its local asset
    /// path argument, or `None` for one that names no local asset
    /// (`progress`, `defaultBundle`, an external `bundle`).
    fn load_call(&self, expr: &Expression<'_>) -> Option<Option<usize>> {
        let method = expr.get_inner_expression().as_member_expression()?;
        let namespace = method
            .object()
            .get_inner_expression()
            .as_member_expression()?;
        if !self.engine(namespace.object()) {
            return None;
        }
        let module = namespace.static_property_name()?;
        let module = module.as_str()?;
        let Some(name) = method.static_property_name() else {
            return (module == "load").then_some(Some(1));
        };
        let name = name.as_str()?;
        // bundle's path names an external cooked directory, not a local asset.
        if module == "load" && name == "bundle" {
            return Some(None);
        }
        og_records::LOAD_FUNCTIONS
            .iter()
            .find_map(|&(m, method, position)| (m == module && method == name).then_some(position))
    }
}

impl<'a> Visit<'a> for Visitor<'_> {
    fn visit_expression(&mut self, expr: &Expression<'a>) {
        let inner = expr.get_inner_expression();
        if (self.load_namespace(inner)
            || self.engine(inner)
            || self.binding(inner, &self.namespaces))
            && self.handled.insert(inner.span().start)
        {
            // An escaped loader/namespace may later be called with any path.
            self.refs.computed.push(Computed {
                prefix: String::new(),
                line: self.text[..expr.span().start as usize]
                    .bytes()
                    .filter(|b| *b == b'\n')
                    .count()
                    + 1,
            });
        }
        if let Some(member) = inner.as_member_expression()
            && member.static_property_name().is_some()
            && (self.engine(member.object()) || self.binding(member.object(), &self.namespaces))
        {
            // Accessing a known property is not an escape of its containing
            // engine/module binding. An escaped load method still visits load.
            self.handled
                .insert(member.object().get_inner_expression().span().start);
        }
        walk::walk_expression(self, expr);
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.refs.icons |= names_icon(&id.name);
        self.refs.names.insert(id.name.as_str().to_owned());
    }

    // A record's key or a property read by name.
    fn visit_identifier_name(&mut self, id: &IdentifierName<'a>) {
        self.refs.icons |= names_icon(&id.name);
    }

    // A component's attribute.
    fn visit_jsx_identifier(&mut self, id: &JSXIdentifier<'a>) {
        self.refs.icons |= names_icon(&id.name);
    }

    fn visit_jsx_text(&mut self, text: &JSXText<'a>) {
        self.refs.fragments.push(text.value.as_str().to_owned());
    }

    fn visit_static_member_expression(&mut self, m: &StaticMemberExpression<'a>) {
        self.refs.names.insert(m.property.name.as_str().to_owned());
        walk::walk_static_member_expression(self, m);
    }

    fn visit_string_literal(&mut self, s: &StringLiteral<'a>) {
        if let Some(value) = s.value.as_str() {
            self.refs.literals.push(Literal {
                value: value.into(),
                range: s.span.start as usize..s.span.end as usize,
            });
        }
    }

    fn visit_template_literal(&mut self, t: &TemplateLiteral<'a>) {
        if t.expressions.is_empty()
            && let Some(value) = t
                .quasis
                .first()
                .and_then(|q| q.value.cooked)
                .and_then(|s| s.as_str())
        {
            self.refs.literals.push(Literal {
                value: value.into(),
                range: t.span.start as usize..t.span.end as usize,
            });
        } else {
            let start = prefix_of(t);
            if start.contains('/') && !start.contains(char::is_whitespace) {
                self.refs.paths.push(start);
            }
            self.refs.fragments.extend(
                t.quasis
                    .iter()
                    .filter_map(|q| q.value.cooked?.as_str().map(str::to_owned)),
            );
        }
        walk::walk_template_literal(self, t);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let known = self.load_call(&call.callee);
        if let Some(method) = call.callee.get_inner_expression().as_member_expression()
            && known.is_some()
        {
            // Only a known direct call consumes the loader namespace. Unknown
            // methods retain the escaped-loader fallback instead of claiming
            // they cannot load anything (or inventing their argument layout).
            self.handled
                .insert(method.object().get_inner_expression().span().start);
        }
        if let Some(Some(argument)) = known {
            let path = call.arguments.get(argument).and_then(|a| a.as_expression());
            if let Some(path) = path {
                path_literals(path, &mut self.refs.loads);
            }
            if path.is_none_or(|e| !literals_only(e)) {
                let start = path.map_or(call.span.start, |e| e.span().start) as usize;
                self.refs.computed.push(Computed {
                    prefix: path.map(prefix).unwrap_or_default(),
                    line: self.text[..start].bytes().filter(|b| *b == b'\n').count() + 1,
                });
            }
        }
        walk::walk_call_expression(self, call);
    }
}

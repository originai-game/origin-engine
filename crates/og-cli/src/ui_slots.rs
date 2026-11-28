//! The pack slots a game's own components declare with `definePrimitive`
//! (`packages/engine/src/ui/behaviors/primitive.ts`): each slot's default
//! classes, which `og check` resolves like any class (OG9105), and its
//! variants. A pack `variants` key that names no slot, built-in (the
//! default pack's keys) or declared here, is warning OG9114: it styles
//! nothing.
//!
//! It reads literals only: `definePrimitive({ name: "X", slots: (slot) =>
//! ({ item: slot({ class: "…", variants: ["…"] }) }) })`. A name or a class
//! that is not a literal is left out, so its slots are unknown to the check.

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Argument, ArrayExpressionElement, ArrowFunctionBody, CallExpression, Expression,
    ObjectExpression, ObjectPropertyKind, Statement,
};
use oxc_ast_visit::{Visit, walk};
use oxc_parser::Parser;
use oxc_span::SourceType;
use std::collections::BTreeSet;
use std::path::Path;

pub const CODE: u32 = 9114;

/// One slot a game's primitive declares.
#[derive(Clone, Debug, PartialEq)]
pub struct Slot {
    /// `Name.slot`, as a pack's `variants` key names it.
    pub key: String,
    /// Its default classes, and their byte offset in the file.
    pub class: Option<(String, u32)>,
    pub variants: Vec<String>,
}

fn prop<'p, 'a>(o: &'p ObjectExpression<'a>, name: &str) -> Option<&'p Expression<'a>> {
    o.properties.iter().find_map(|p| match p {
        ObjectPropertyKind::ObjectProperty(p) if p.key.static_name().is_some_and(|n| n == name) => {
            Some(p.value.get_inner_expression())
        }
        _ => None,
    })
}

fn literal(e: &Expression) -> Option<(String, u32)> {
    match e {
        Expression::StringLiteral(s) => Some((s.value.display().to_string(), s.span.start + 1)),
        Expression::TemplateLiteral(t) if t.expressions.is_empty() => t
            .quasis
            .first()
            .map(|q| (q.value.raw.to_string(), q.span.start)),
        _ => None,
    }
}

/// The object a `slots` function answers: `(slot) => ({ … })` or a body
/// that returns one.
fn answered<'p, 'a>(e: &'p Expression<'a>) -> Option<&'p ObjectExpression<'a>> {
    let body = match e {
        Expression::ArrowFunctionExpression(f) => match &f.body {
            ArrowFunctionBody::FunctionBody(b) => &**b,
            body => return object(body.as_expression()?),
        },
        Expression::FunctionExpression(f) => f.body.as_ref()?,
        _ => return None,
    };
    let ret = body.statements.iter().find_map(|s| match s {
        Statement::ExpressionStatement(x) => Some(&x.expression),
        Statement::ReturnStatement(r) => r.argument.as_ref(),
        _ => None,
    })?;
    object(ret)
}

fn object<'p, 'a>(e: &'p Expression<'a>) -> Option<&'p ObjectExpression<'a>> {
    match e.get_inner_expression() {
        Expression::ObjectExpression(o) => Some(o),
        _ => None,
    }
}

#[derive(Default)]
struct Scan {
    slots: Vec<Slot>,
}

impl<'a> Visit<'a> for Scan {
    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Expression::Identifier(id) = &call.callee
            && id.name == "definePrimitive"
            && let Some(Argument::ObjectExpression(def)) = call.arguments.first()
            && let Some((name, _)) = prop(def, "name").and_then(literal)
            && let Some(slots) = prop(def, "slots").and_then(answered)
        {
            for p in &slots.properties {
                let ObjectPropertyKind::ObjectProperty(p) = p else {
                    continue;
                };
                let Some(slot) = p
                    .key
                    .static_name()
                    .and_then(|n| n.as_str().map(str::to_string))
                else {
                    continue;
                };
                // `slot({ … })`, or the definition written out.
                let def = match p.value.get_inner_expression() {
                    Expression::CallExpression(c) => match c.arguments.first() {
                        Some(Argument::ObjectExpression(o)) => Some(&**o),
                        _ => None,
                    },
                    Expression::ObjectExpression(o) => Some(&**o),
                    _ => None,
                };
                let class = def.and_then(|d| prop(d, "class")).and_then(literal);
                // A slot dressed by another pack slot (`pack: "plate"`); one
                // dressed as another component's (`pack: "Slot.frame"`)
                // declares nothing of its own.
                let pack = def.and_then(|d| prop(d, "pack")).and_then(literal);
                if pack.as_ref().is_some_and(|(p, _)| p.contains('.')) {
                    continue;
                }
                let slot = pack.map_or(slot, |(p, _)| p);
                let variants = def
                    .and_then(|d| prop(d, "variants"))
                    .and_then(|v| match v {
                        Expression::ArrayExpression(a) => Some(
                            a.elements
                                .iter()
                                .filter_map(|e| match e {
                                    ArrayExpressionElement::StringLiteral(s) => {
                                        Some(s.value.display().to_string())
                                    }
                                    _ => None,
                                })
                                .collect(),
                        ),
                        _ => None,
                    })
                    .unwrap_or_default();
                self.slots.push(Slot {
                    key: format!("{name}.{slot}"),
                    class,
                    variants,
                });
            }
        }
        walk::walk_call_expression(self, call);
    }
}

/// The slots `source` (a `.ts` or `.tsx` file at `path`) declares.
pub fn declared(path: &Path, source: &str) -> Vec<Slot> {
    let Ok(source_type) = SourceType::from_path(path) else {
        return Vec::new();
    };
    let alloc = Allocator::default();
    let parsed = Parser::new(&alloc, source, source_type).parse();
    let mut scan = Scan::default();
    scan.visit_program(&parsed.program);
    scan.slots
}

/// The pack `variants` keys that name no slot: neither a built-in one
/// (`builtin`, the default pack's keys) nor one of `game`'s, nor a variant
/// a game slot declares. Each with the reason.
pub fn unknown_keys<'k>(
    keys: impl IntoIterator<Item = &'k String>,
    builtin: &BTreeSet<String>,
    game: &[Slot],
) -> Vec<(String, String)> {
    let base: BTreeSet<String> = builtin
        .iter()
        .map(|k| k.split('.').take(2).collect::<Vec<_>>().join("."))
        .collect();
    let mut out = Vec::new();
    for key in keys {
        let mut parts = key.splitn(3, '.');
        let (Some(c), Some(s)) = (parts.next(), parts.next()) else {
            continue;
        };
        let slot = format!("{c}.{s}");
        let variant = parts.next();
        if let Some(g) = game.iter().find(|g| g.key == slot) {
            if let Some(v) = variant
                && !g.variants.iter().any(|d| d == v)
            {
                out.push((
                    key.clone(),
                    format!(
                        "the pack styles `{key}`, but `{slot}` declares no variant `{v}` (its `variants`: {})",
                        if g.variants.is_empty() { "none".to_string() } else { g.variants.join(", ") }
                    ),
                ));
            }
        } else if !base.contains(&slot) {
            out.push((
                key.clone(),
                format!(
                    "the pack styles `{key}`, but no component declares the slot `{slot}`: a built-in's slots are the default pack's, a game's are its `definePrimitive` slots"
                ),
            ));
        }
    }
    out
}

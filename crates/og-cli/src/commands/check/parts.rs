//! OG9108: a `part` an engine element names that neither the game's skin nor
//! the engine's plain look has.

use super::icons::{imported, literal, resolve};
use super::{Diagnostic, Path, PathBuf, Report, typescript_path};
use oxc_allocator::Allocator;
use oxc_ast::{AstKind, ast::*};
use oxc_parser::Parser;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::SourceType;
use std::collections::{BTreeMap, BTreeSet};

const CODE: u32 = 9108;

/// The engine's plain look, whose parts every control asks for.
const PLAIN: &str = include_str!("../../../../../packages/engine/src/ui/default-skin.ts");

fn with_semantic<T>(
    text: &str,
    kind: SourceType,
    f: impl for<'a> FnOnce(&Semantic<'a>) -> T,
) -> Option<T> {
    let alloc = Allocator::default();
    let parsed = Parser::new(&alloc, text, kind).parse();
    if !parsed.diagnostics.is_empty() {
        return None;
    }
    let sem = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program)
        .semantic;
    Some(f(&sem))
}

/// The names in an object of parts; none when it takes in what is not
/// written there, so that a missing name proves nothing.
fn names<'a>(parts: &'a Expression<'a>, sem: &Semantic<'a>) -> Option<Vec<String>> {
    let Expression::ObjectExpression(parts) = resolve(parts, sem)? else {
        return None;
    };
    parts
        .properties
        .iter()
        .map(|p| match p {
            ObjectPropertyKind::ObjectProperty(p) => {
                Some(p.key.static_name()?.as_str()?.to_owned())
            }
            ObjectPropertyKind::SpreadProperty(_) => None,
        })
        .collect()
}

fn plain() -> BTreeSet<String> {
    with_semantic(PLAIN, SourceType::ts(), |sem| {
        sem.nodes().iter().find_map(|node| match node.kind() {
            AstKind::VariableDeclarator(d)
                if matches!(&d.id, BindingPattern::BindingIdentifier(id) if id.name == "DEFAULT_PARTS") =>
            {
                names(d.init.as_ref()?, sem)
            }
            _ => None,
        })
    })
    .flatten()
    .expect("default-skin.ts lists its parts")
    .into_iter()
    .collect()
}

/// The strings an expression can be: a literal, a named one, either side of a choice.
fn values<'a>(e: &'a Expression<'a>, sem: &Semantic<'a>, out: &mut BTreeMap<u32, String>) {
    match resolve(e, sem) {
        Some(Expression::ConditionalExpression(c)) => {
            values(&c.consequent, sem, out);
            values(&c.alternate, sem, out);
        }
        Some(Expression::LogicalExpression(l)) => {
            values(&l.left, sem, out);
            values(&l.right, sem, out);
        }
        Some(e) => out.extend(literal(e).map(|(at, name)| (at, name.to_owned()))),
        None => {}
    }
}

/// The parts an engine element names: `part`, `itemPart`, `tabPart`….
fn asked<'a>(tag: &'a JSXOpeningElement<'a>, sem: &Semantic<'a>, out: &mut BTreeMap<u32, String>) {
    if !imported(&tag.name, sem).is_some_and(|(m, _)| m.starts_with("@origingame/engine/ui")) {
        return;
    }
    for attr in &tag.attributes {
        let JSXAttributeItem::Attribute(a) = attr else {
            continue;
        };
        let JSXAttributeName::Identifier(prop) = &a.name else {
            continue;
        };
        if prop.name != "part" && !prop.name.ends_with("Part") {
            continue;
        }
        match &a.value {
            Some(JSXAttributeValue::StringLiteral(s)) => {
                out.extend(s.value.as_str().map(|v| (s.span.start + 1, v.to_owned())));
            }
            Some(JSXAttributeValue::ExpressionContainer(c)) => {
                if let Some(e) = c.expression.as_expression() {
                    values(e, sem, out);
                }
            }
            _ => {}
        }
    }
}

pub(super) fn check_files(root: &Path, files: &[(PathBuf, String)], report: &mut Report) {
    let mut known = plain();
    let mut pending = Vec::new();
    for (path, text) in files {
        if !text.contains("@origingame/engine/ui") {
            continue;
        }
        let Ok(kind) = SourceType::from_path(path) else {
            continue;
        };
        let read = with_semantic(text, kind, |sem| {
            let skin = sem.nodes().iter().any(
                |n| matches!(n.kind(), AstKind::ImportSpecifier(s) if s.imported.name() == "Skin"),
            );
            let mut own = Vec::new();
            let mut found = BTreeMap::new();
            for node in sem.nodes().iter() {
                match node.kind() {
                    AstKind::ObjectProperty(p)
                        if skin
                            && p.key
                                .static_name()
                                .is_some_and(|k| k.as_str() == Some("parts")) =>
                    {
                        own.extend(names(&p.value, sem)?);
                    }
                    AstKind::JSXOpeningElement(tag) => asked(tag, sem, &mut found),
                    _ => {}
                }
            }
            Some((own, found))
        });
        match read {
            None => {}
            // A skin built out of the check's sight.
            Some(None) => return,
            Some(Some((own, found))) => {
                known.extend(own);
                pending.extend(found.into_iter().map(|(at, name)| (path, text, at, name)));
            }
        }
    }
    for (path, text, at, name) in pending {
        if known.contains(&name) {
            continue;
        }
        let file = typescript_path(path.strip_prefix(root).unwrap_or(path));
        let prefix = &text[..at as usize];
        let line = prefix.bytes().filter(|&b| b == b'\n').count() as u32 + 1;
        let col = prefix.rsplit('\n').next().unwrap_or("").chars().count() as u32 + 1;
        let message = format!(
            "the skin has no part `{name}`: add it to `parts` of the skin given to setSkin"
        );
        report.raw.push_str(&format!(
            "{file}({line},{col}): error OG{CODE}: {message}\n"
        ));
        report.diagnostics.push(Diagnostic {
            file: Some(file),
            line: Some(line),
            col: Some(col),
            code: CODE,
            message,
        });
    }
}

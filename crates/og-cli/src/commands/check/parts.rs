//! OG9108: a `part` an engine element names that neither the game's skin nor
//! the engine's plain look has. OG9109: an `Opening` in a `Plate` whose
//! part's picture has no opening of that name. OG9110: a `Timeline` the skin
//! does not have, or a `Beat` in one that its timeline does not have.
//! OG9112: a screen's design the skin names that is no PNG of the project.

use super::codes::{NO_BEAT, NO_DESIGN, NO_OPENING, NO_PART};
use super::icons::{import_of, imported, literal, resolve};
use super::{Diagnostic, Path, PathBuf, Report, typescript_path};
use oxc_allocator::Allocator;
use oxc_ast::{AstKind, ast::*};
use oxc_parser::Parser;
use oxc_semantic::{AstNode, Semantic, SemanticBuilder};
use oxc_span::SourceType;
use std::collections::{BTreeMap, BTreeSet};

/// The openings of a part's picture, or the beats of a timeline; none when
/// they are not written where the check can read them.
type Openings = Option<BTreeSet<String>>;

/// The engine's plain look, whose parts every control asks for.
const PLAIN: &str = include_str!("../../../../../packages/engine/src/ui/default-skin.ts");

const CONTROLS: &str = "@origingame/engine/ui/controls";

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

/// An object's properties by name; none when it takes in what is not
/// written there, so that a missing name proves nothing.
fn properties<'a>(
    object: &'a Expression<'a>,
    sem: &Semantic<'a>,
) -> Option<Vec<(String, &'a Expression<'a>)>> {
    let Expression::ObjectExpression(object) = resolve(object, sem)? else {
        return None;
    };
    object
        .properties
        .iter()
        .map(|p| match p {
            ObjectPropertyKind::ObjectProperty(p) => {
                Some((p.key.static_name()?.as_str()?.to_owned(), &p.value))
            }
            ObjectPropertyKind::SpreadProperty(_) => None,
        })
        .collect()
}

/// The openings `open` and `face` give the picture of `part`.
fn openings<'a>(part: &'a Expression<'a>, sem: &Semantic<'a>) -> Openings {
    let mut found = BTreeSet::new();
    for (key, art) in properties(part, sem)? {
        if key != "art" {
            continue;
        }
        for (key, places) in properties(art, sem)? {
            if key == "open" || key == "face" {
                found.extend(properties(places, sem)?.into_iter().map(|(name, _)| name));
            }
        }
    }
    Some(found)
}

/// The parts in an object of them, each with its openings.
fn parts<'a>(object: &'a Expression<'a>, sem: &Semantic<'a>) -> Option<Vec<(String, Openings)>> {
    let read = properties(object, sem)?;
    Some(
        read.into_iter()
            .map(|(name, part)| (name, openings(part, sem)))
            .collect(),
    )
}

fn plain() -> BTreeMap<String, Openings> {
    with_semantic(PLAIN, SourceType::ts(), |sem| {
        sem.nodes().iter().find_map(|node| match node.kind() {
            AstKind::VariableDeclarator(d)
                if matches!(&d.id, BindingPattern::BindingIdentifier(id) if id.name == "DEFAULT_PARTS") =>
            {
                parts(d.init.as_ref()?, sem)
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

/// The name an element is given, where it is written there.
fn named<'a>(tag: &'a JSXOpeningElement<'a>, sem: &Semantic<'a>) -> Option<(u32, String)> {
    let name = tag.attributes.iter().find_map(|attr| match attr {
        JSXAttributeItem::Attribute(a) if a.is_identifier("name") => a.value.as_ref(),
        _ => None,
    })?;
    match name {
        JSXAttributeValue::StringLiteral(s) => {
            Some((s.span.start + 1, s.value.as_str()?.to_owned()))
        }
        JSXAttributeValue::ExpressionContainer(c) => {
            let (at, name) = literal(resolve(c.expression.as_expression()?, sem)?)?;
            Some((at, name.to_owned()))
        }
        _ => None,
    }
}

/// A timeline an element names, and the beat of it that a `Beat` does.
fn beat<'a>(
    node: &AstNode<'a>,
    tag: &'a JSXOpeningElement<'a>,
    sem: &Semantic<'a>,
) -> Option<(u32, String, Option<String>)> {
    match imported(&tag.name, sem)? {
        (CONTROLS, "Timeline") => named(tag, sem).map(|(at, line)| (at, line, None)),
        (CONTROLS, "Beat") => {
            let (at, name) = named(tag, sem)?;
            let line = sem
                .nodes()
                .ancestors(node.id())
                .find_map(|n| match n.kind() {
                    AstKind::JSXElement(e)
                        if imported(&e.opening_element.name, sem)
                            == Some((CONTROLS, "Timeline")) =>
                    {
                        Some(&e.opening_element)
                    }
                    _ => None,
                })?;
            Some((at, named(line, sem)?.1, Some(name)))
        }
        _ => None,
    }
}

/// Where the object starts that a call of `setSkin` gives as the skin.
fn given_skin<'a>(call: &'a CallExpression<'a>, sem: &Semantic<'a>) -> Option<u32> {
    let Expression::Identifier(id) = &call.callee else {
        return None;
    };
    if import_of(id, None, sem)? != ("@origingame/engine/ui", "setSkin") {
        return None;
    }
    match resolve(call.arguments.get(1)?.as_expression()?, sem)? {
        Expression::ObjectExpression(o) => Some(o.span.start),
        _ => None,
    }
}

/// The name an `Opening` is given, and the parts the `Plate` around it can
/// have. None through a component that may hold a plate of its own.
fn opening<'a>(
    node: &AstNode<'a>,
    tag: &'a JSXOpeningElement<'a>,
    sem: &Semantic<'a>,
) -> Option<(u32, String, Vec<String>)> {
    if imported(&tag.name, sem)? != (CONTROLS, "Opening") {
        return None;
    }
    let (at, name) = named(tag, sem)?;
    // The first element above is the opening's own.
    let above = sem
        .nodes()
        .ancestors(node.id())
        .filter_map(|n| match n.kind() {
            AstKind::JSXElement(e) => Some(&e.opening_element),
            _ => None,
        });
    for around in above.skip(1) {
        match imported(&around.name, sem)? {
            (CONTROLS, "Plate") => {
                // What a spread brings may name another part.
                if around
                    .attributes
                    .iter()
                    .any(|a| matches!(a, JSXAttributeItem::SpreadAttribute(_)))
                {
                    return None;
                }
                let mut parts = BTreeMap::new();
                asked(around, sem, &mut parts);
                return Some((at, name, parts.into_values().collect()));
            }
            ("@origingame/engine/ui", _) => {}
            _ => return None,
        }
    }
    None
}

fn tell(report: &mut Report, file: &str, text: &str, at: u32, code: u32, message: String) {
    let prefix = &text[..at as usize];
    let line = prefix.bytes().filter(|&b| b == b'\n').count() as u32 + 1;
    let col = prefix.rsplit('\n').next().unwrap_or("").chars().count() as u32 + 1;
    report.raw.push_str(&format!(
        "{file}({line},{col}): error OG{code}: {message}\n"
    ));
    report.diagnostics.push(Diagnostic {
        file: Some(file.to_owned()),
        line: Some(line),
        col: Some(col),
        code,
        message,
    });
}

pub(super) fn check_files(root: &Path, files: &[(PathBuf, String)], report: &mut Report) {
    let mut own_parts: BTreeMap<String, Openings> = BTreeMap::new();
    let mut own_lines: BTreeMap<String, Openings> = BTreeMap::new();
    // A timeline list the check cannot read: no name can be called missing.
    let mut lines_known = true;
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
            // The skins a file gives `setSkin` without the type.
            let given: Vec<u32> = sem
                .nodes()
                .iter()
                .filter_map(|n| match n.kind() {
                    AstKind::CallExpression(call) => given_skin(call, sem),
                    _ => None,
                })
                .collect();
            let of_skin = |node: &AstNode| {
                skin || matches!(sem.nodes().parent_kind(node.id()), AstKind::ObjectExpression(o) if given.contains(&o.span.start))
            };
            let mut own = Vec::new();
            let mut found = BTreeMap::new();
            let mut placed = Vec::new();
            let mut lines = Some(Vec::new());
            let mut played = Vec::new();
            let mut designs = Vec::new();
            for node in sem.nodes().iter() {
                match node.kind() {
                    AstKind::ObjectProperty(p)
                        if of_skin(node)
                            && p.key
                                .static_name()
                                .is_some_and(|k| k.as_str() == Some("parts")) =>
                    {
                        own.extend(parts(&p.value, sem)?);
                    }
                    AstKind::ObjectProperty(p)
                        if of_skin(node)
                            && p.key
                                .static_name()
                                .is_some_and(|k| k.as_str() == Some("timelines")) =>
                    {
                        lines = lines.zip(properties(&p.value, sem)).map(|(mut all, read)| {
                            all.extend(read.into_iter().map(|(name, beats)| {
                                let beats = properties(beats, sem)
                                    .map(|b| b.into_iter().map(|(n, _)| n).collect());
                                (name, beats)
                            }));
                            all
                        });
                    }
                    AstKind::ObjectProperty(p)
                        if of_skin(node)
                            && p.key
                                .static_name()
                                .is_some_and(|k| k.as_str() == Some("designs")) =>
                    {
                        let named = properties(&p.value, sem).unwrap_or_default();
                        designs.extend(named.into_iter().filter_map(|(_, file)| {
                            literal(resolve(file, sem)?).map(|(at, f)| (at, f.to_owned()))
                        }));
                    }
                    AstKind::JSXOpeningElement(tag) => {
                        played.extend(beat(node, tag, sem));
                        asked(tag, sem, &mut found);
                        placed.extend(opening(node, tag, sem));
                    }
                    _ => {}
                }
            }
            Some((own, found, placed, lines, played, designs))
        });
        match read {
            None => {}
            // A skin built out of the check's sight.
            Some(None) => return,
            Some(Some((own, found, placed, lines, played, designs))) => {
                let file = typescript_path(path.strip_prefix(root).unwrap_or(path));
                for (at, design) in designs {
                    let png = std::fs::read(root.join(&design))
                        .is_ok_and(|b| b.starts_with(b"\x89PNG\r\n\x1a\n"));
                    if !png {
                        let message = format!(
                            "`{design}` is no PNG of the project: name the screen's design by its path from the project's root"
                        );
                        tell(report, &file, text, at, NO_DESIGN, message);
                    }
                }
                lines_known &= lines.is_some();
                own_lines.extend(lines.into_iter().flatten());
                for (name, openings) in own {
                    // A part two skins have: what either's picture has.
                    let both = match (own_parts.remove(&name), openings) {
                        (None, o) => o,
                        (Some(a), b) => a.zip(b).map(|(a, b)| &a | &b),
                    };
                    own_parts.insert(name, both);
                }
                pending.push((path, text, found, placed, played));
            }
        }
    }
    let mut known = plain();
    known.extend(own_parts);
    for (path, text, found, placed, played) in pending {
        let file = typescript_path(path.strip_prefix(root).unwrap_or(path));
        for (at, name) in found {
            if !known.contains_key(&name) {
                let message = format!(
                    "the skin has no part `{name}`: add it to `parts` of the skin given to setSkin"
                );
                tell(report, &file, text, at, NO_PART, message);
            }
        }
        for (at, line, beat) in played {
            let message = match (own_lines.get(&line), beat) {
                (None, None) if lines_known => format!(
                    "the skin has no timeline `{line}`, so all of it shows at once: add it to `timelines` of the skin given to setSkin"
                ),
                (Some(Some(beats)), Some(beat)) if !beats.contains(&beat) => format!(
                    "the skin's timeline `{line}` has no beat `{beat}`, so it shows at the start: add it to the timeline"
                ),
                _ => continue,
            };
            tell(report, &file, text, at, NO_BEAT, message);
        }
        for (at, name, parts) in placed {
            for part in parts {
                let Some(Some(openings)) = known.get(&part) else {
                    continue;
                };
                if !openings.contains(&name) {
                    let message = format!(
                        "the picture of the skin's part `{part}` has no opening `{name}`, so what goes in it is not drawn: add it to the part's `art.open` or `art.face`"
                    );
                    tell(report, &file, text, at, NO_OPENING, message);
                }
            }
        }
    }
}

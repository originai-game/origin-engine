//! OG9107: only check names that reach an engine Icon, not arbitrary `icon`
//! fields (an AbilitySlot's icon, for example, is an image asset).

use super::codes::UNKNOWN_ICON as CODE;
use super::{Diagnostic, Path, PathBuf, Report, typescript_path};
use oxc_allocator::Allocator;
use oxc_ast::{AstKind, ast::*};
use oxc_parser::Parser;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::SourceType;
use std::collections::{BTreeMap, HashSet};

/// The cook's generated list has one JSON [name, source] pair per line.
/// An installation with a different, unknown catalogue is not an empty atlas.
fn default_names() -> Option<HashSet<String>> {
    let dir = og_cook::cook::look::styles_dir()?.join("shared/icons");
    let source = std::fs::read_to_string(dir.join("game-names.ts")).ok()?;
    let (_, rows) = source.split_once("export const icons = [")?;
    let rows = rows.trim_end().strip_suffix("] as const;")?;
    rows.trim()
        .lines()
        .map(|line| {
            let [name, _] =
                serde_json::from_str::<[String; 2]>(line.trim().strip_suffix(',')?).ok()?;
            Some(name)
        })
        .collect()
}

/// The module and the export a JSX tag's name was imported from.
pub(super) fn imported<'a>(
    name: &JSXElementName<'a>,
    sem: &Semantic<'a>,
) -> Option<(&'a str, &'a str)> {
    match name {
        JSXElementName::IdentifierReference(id) => import_of(id, None, sem),
        JSXElementName::MemberExpression(m) => {
            let JSXMemberExpressionObject::IdentifierReference(id) = &m.object else {
                return None;
            };
            import_of(id, Some(m.property.name.as_str()), sem)
        }
        _ => None,
    }
}

/// The module and the export `id`, or its `member`, was imported from.
pub(super) fn import_of<'a>(
    id: &IdentifierReference<'a>,
    member: Option<&'a str>,
    sem: &Semantic<'a>,
) -> Option<(&'a str, &'a str)> {
    let symbol = sem
        .scoping()
        .get_reference(id.reference_id.get()?)
        .symbol_id()?;
    let decl = sem.scoping().symbol_declaration(symbol);
    let export = match (sem.nodes().kind(decl), member) {
        (AstKind::ImportSpecifier(s), None) => s.imported.name().as_str(),
        (AstKind::ImportNamespaceSpecifier(_), Some(name)) => name,
        _ => return None,
    };
    let AstKind::ImportDeclaration(import) = sem.nodes().parent_kind(decl) else {
        return None;
    };
    Some((import.source.value.as_str()?, export))
}

fn component<'a>(name: &JSXElementName<'a>, sem: &Semantic<'a>) -> Option<&'a str> {
    let (module, export) = imported(name, sem)?;
    match module {
        "@origingame/engine/ui" if export == "Icon" => Some(export),
        "@origingame/engine/ui/controls" => Some(export),
        _ if module.starts_with("@origingame/engine/ui/controls/") => Some(export),
        _ => None,
    }
}

/// Follow same-file const bindings, including the items array passed to a
/// RadialMenu. Stop at mutable values, destructuring and cyclic aliases.
pub(super) fn resolve<'a>(
    mut e: &'a Expression<'a>,
    sem: &Semantic<'a>,
) -> Option<&'a Expression<'a>> {
    for _ in 0..32 {
        let Expression::Identifier(id) = e.get_inner_expression() else {
            return Some(e.get_inner_expression());
        };
        let symbol = sem
            .scoping()
            .get_reference(id.reference_id.get()?)
            .symbol_id()?;
        let decl = sem.scoping().symbol_declaration(symbol);
        let AstKind::VariableDeclarator(d) = sem.nodes().kind(decl) else {
            return None;
        };
        if !matches!(d.id, BindingPattern::BindingIdentifier(_))
            || !matches!(sem.nodes().parent_kind(decl), AstKind::VariableDeclaration(v) if v.kind == VariableDeclarationKind::Const)
        {
            return None;
        }
        e = d.init.as_ref()?;
    }
    None
}

pub(super) fn literal<'a>(e: &'a Expression<'a>) -> Option<(u32, &'a str)> {
    match e {
        Expression::StringLiteral(s) => Some((s.span.start + 1, s.value.as_str()?)),
        Expression::TemplateLiteral(t) => Some((t.span.start + 1, t.single_quasi()?.as_str()?)),
        _ => None,
    }
}

/// A configured grid augments the default set. If its names come from a
/// font or dynamic expression, absence cannot be proved anywhere in the game.
fn configure<'a>(
    call: &'a CallExpression<'a>,
    sem: &Semantic<'a>,
    names: &mut HashSet<String>,
) -> Option<()> {
    let Some(callee) = call.callee.get_member_expr() else {
        return Some(());
    };
    if callee.static_property_name().and_then(|s| s.as_str()) != Some("configure")
        || callee
            .object()
            .get_member_expr()
            .and_then(|m| m.static_property_name()?.as_str())
            != Some("ui")
        || call.arguments.len() < 2
    {
        return Some(());
    }
    let Expression::ObjectExpression(desc) = resolve(call.arguments[1].as_expression()?, sem)?
    else {
        return None;
    };
    if desc.properties.iter().any(ObjectPropertyKind::is_spread) {
        return None;
    }
    let Some(icons) = desc.find_property("icons") else {
        return Some(());
    };
    let atlas = resolve(&icons.value, sem)?;
    if matches!(atlas, Expression::NullLiteral(_)) {
        return Some(());
    }
    let Expression::ObjectExpression(grid) = atlas else {
        return None;
    };
    if grid.find_property("font").is_some()
        || grid.properties.iter().any(ObjectPropertyKind::is_spread)
    {
        return None;
    }
    let Expression::ArrayExpression(list) = resolve(&grid.find_property("names")?.value, sem)?
    else {
        return None;
    };
    for item in &list.elements {
        let (_, name) = literal(resolve(item.as_expression()?, sem)?)?;
        names.insert(name.to_owned());
    }
    Some(())
}

fn uses<'a>(tag: &'a JSXOpeningElement<'a>, sem: &Semantic<'a>, out: &mut BTreeMap<u32, &'a str>) {
    let Some(control) = component(&tag.name, sem) else {
        return;
    };
    for attr in &tag.attributes {
        let JSXAttributeItem::Attribute(a) = attr else {
            continue;
        };
        let JSXAttributeName::Identifier(prop) = &a.name else {
            continue;
        };
        let items = match (control, prop.name.as_str()) {
            ("Icon", "name")
            | ("Button" | "TextField", "leadingIcon" | "trailingIcon")
            | ("Button", "costIcon")
            | ("Currency" | "ItemRow" | "ContextMenuItem", "icon")
            | ("ItemRow", "priceIcon")
            | ("Viewport3D", "placeholderIcon") => false,
            ("RadialMenu", "items") | ("Compass" | "Minimap", "markers") => true,
            _ => continue,
        };
        match &a.value {
            Some(JSXAttributeValue::StringLiteral(s)) if !items => {
                if let Some(name) = s.value.as_str() {
                    out.insert(s.span.start + 1, name);
                }
            }
            Some(JSXAttributeValue::ExpressionContainer(c)) => {
                let Some(value) = c.expression.as_expression().and_then(|e| resolve(e, sem)) else {
                    continue;
                };
                if !items {
                    out.extend(literal(value));
                } else if let Expression::ArrayExpression(list) = value {
                    for item in &list.elements {
                        let Some(Expression::ObjectExpression(obj)) =
                            item.as_expression().and_then(|e| resolve(e, sem))
                        else {
                            continue;
                        };
                        out.extend(
                            obj.find_property("icon")
                                .and_then(|p| resolve(&p.value, sem))
                                .and_then(literal),
                        );
                    }
                }
            }
            _ => {}
        }
    }
}

pub(super) fn check_files(root: &Path, files: &[(PathBuf, String)], report: &mut Report) {
    let Some(mut names) = default_names() else {
        return;
    };
    let mut pending = Vec::new();
    for (path, text) in files {
        if !text.contains("configure") && !text.contains("@origingame/engine/ui") {
            continue;
        }
        let Ok(kind) = SourceType::from_path(path) else {
            continue;
        };
        let alloc = Allocator::default();
        let parsed = Parser::new(&alloc, text, kind).parse();
        if !parsed.diagnostics.is_empty() {
            continue;
        }
        let sem = SemanticBuilder::new()
            .with_build_nodes(true)
            .build(&parsed.program)
            .semantic;
        let mut found = BTreeMap::new();
        for node in sem.nodes().iter() {
            match node.kind() {
                AstKind::CallExpression(call) if configure(call, &sem, &mut names).is_none() => {
                    return;
                }
                AstKind::JSXOpeningElement(tag) => uses(tag, &sem, &mut found),
                _ => {}
            }
        }
        for (at, name) in found {
            if !names.contains(name) {
                pending.push((path, text, at, name.to_owned()));
            }
        }
    }
    // Setup may be in a different module, visited after the HUD.
    for (path, text, at, name) in pending {
        if names.contains(&name) {
            continue;
        }
        let file = typescript_path(path.strip_prefix(root).unwrap_or(path));
        let prefix = &text[..at as usize];
        let line = prefix.bytes().filter(|&b| b == b'\n').count() as u32 + 1;
        let col = prefix.rsplit('\n').next().unwrap_or("").chars().count() as u32 + 1;
        let message = format!(
            "unknown icon `{name}`: use a name from shared/icons/game-names.ts or configure a custom atlas with og.ui.configure"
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

//! What a phone's player cannot do: a game made for phones that declares an
//! action no touch control drives. Reported, and no error: the game may do the
//! same thing another way (a press on the world, a button of its own).

use super::PathBuf;
use super::icons::{imported, literal, resolve};
use og_cook::cook::source_schemas::project::{Controls, Creation, Platform};
use oxc_allocator::Allocator;
use oxc_ast::{AstKind, ast::*};
use oxc_parser::Parser;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::SourceType;
use std::collections::BTreeSet;

pub(super) fn on_a_phone(create: &Creation) -> bool {
    !matches!(create.platform, Some(Platform::Desktop) | None)
        || matches!(create.input, Some(Controls::Touch))
}

/// The controls that name an action only to show its key.
const SHOWS: [&str; 5] = ["Button", "DialogueBox", "InputGlyph", "KeyHints", "Prompt"];

fn property<'a>(o: &'a ObjectExpression<'a>, name: &str) -> Option<&'a Expression<'a>> {
    o.properties.iter().find_map(|p| match p {
        ObjectPropertyKind::ObjectProperty(p)
            if p.key
                .static_name()
                .is_some_and(|k| k.as_str() == Some(name)) =>
        {
            Some(&p.value)
        }
        _ => None,
    })
}

#[derive(Default)]
struct Actions {
    declared: BTreeSet<String>,
    driven: BTreeSet<String>,
    /// A touch control's action is made at run time, so none can be called missing.
    open: bool,
}

impl Actions {
    fn drive<'a>(&mut self, e: &'a Expression<'a>, sem: &Semantic<'a>) {
        match resolve(e, sem).and_then(literal) {
            Some((_, name)) => {
                self.driven.insert(name.to_owned());
            }
            None => self.open = true,
        }
    }

    fn read<'a>(&mut self, sem: &Semantic<'a>) {
        for node in sem.nodes().iter() {
            match node.kind() {
                AstKind::CallExpression(call)
                    if call
                        .callee
                        .get_member_expr()
                        .and_then(|m| m.static_property_name()?.as_str())
                        == Some("defineAction") =>
                {
                    let desc = call.arguments.get(1).and_then(Argument::as_expression);
                    if let Some(Expression::ObjectExpression(desc)) =
                        desc.and_then(|d| resolve(d, sem))
                        && let Some((_, name)) = property(desc, "name").and_then(literal)
                    {
                        self.declared.insert(name.to_owned());
                    }
                }
                // One of a `Hud`'s actions: what a hint of a key has no picture for.
                AstKind::ObjectExpression(o) if property(o, "icon").is_some() => {
                    if let Some(action) = property(o, "action") {
                        self.drive(action, sem);
                    }
                }
                AstKind::JSXOpeningElement(tag) => {
                    let Some((module, control)) = imported(&tag.name, sem) else {
                        continue;
                    };
                    if !module.starts_with("@origingame/engine/ui") || SHOWS.contains(&control) {
                        continue;
                    }
                    for a in &tag.attributes {
                        let JSXAttributeItem::Attribute(a) = a else {
                            continue;
                        };
                        if !["action", "move", "look", "aim"]
                            .iter()
                            .any(|n| a.is_identifier(n))
                        {
                            continue;
                        }
                        match &a.value {
                            Some(JSXAttributeValue::StringLiteral(s)) => {
                                self.driven.extend(s.value.as_str().map(str::to_owned));
                            }
                            Some(JSXAttributeValue::ExpressionContainer(c)) => {
                                if let Some(e) = c.expression.as_expression() {
                                    self.drive(e, sem);
                                }
                            }
                            _ => {}
                        }
                    }
                }
                _ => {}
            }
        }
    }
}

pub(super) fn unreached(files: &[(PathBuf, String)]) -> Option<serde_json::Value> {
    let mut actions = Actions::default();
    for (path, text) in files {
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
        actions.read(&sem);
    }
    let missing: Vec<_> = actions.declared.difference(&actions.driven).collect();
    if actions.open || missing.is_empty() {
        return None;
    }
    let names = missing
        .iter()
        .map(|n| format!("`{n}`"))
        .collect::<Vec<_>>()
        .join(", ");
    Some(serde_json::json!({
        "severity": "warning",
        "code": "touch-action",
        "actions": missing,
        "message": format!("no touch control drives {names}, and the game is made for phones"),
        "fix": "add it to the `actions` of `Hud`, or give it a `TouchButton`",
    }))
}

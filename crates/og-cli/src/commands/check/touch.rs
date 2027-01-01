//! What a phone's player cannot do: a game made for phones that declares an
//! action no touch control drives. Reported, and no error: the game may do the
//! same thing another way (a press on the world, a button of its own).

use super::icons::{import_of, imported, literal, resolve};
use super::{Path, PathBuf};
use og_cook::cook::source_schemas::project::{Controls, Creation, Platform};
use oxc_allocator::Allocator;
use oxc_ast::{AstKind, ast::*};
use oxc_parser::Parser;
use oxc_semantic::{Semantic, SemanticBuilder, SymbolId};
use oxc_span::SourceType;
use std::collections::{BTreeMap, BTreeSet};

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

/// A function of the game's that declares the action its argument `arg` names,
/// or the one that argument's `field` does: `def("jet", …)`, `def({ name })`.
#[derive(PartialEq)]
struct Maker {
    file: usize,
    function: SymbolId,
    arg: usize,
    field: Option<String>,
}

/// The parameter `e` is, or is taken out of, as the function that has it.
fn parameter<'a>(
    file: usize,
    e: &Expression<'a>,
    field: Option<&str>,
    sem: &Semantic<'a>,
) -> Option<Maker> {
    let Expression::Identifier(id) = e.get_inner_expression() else {
        return None;
    };
    let symbol = sem
        .scoping()
        .get_reference(id.reference_id.get()?)
        .symbol_id()?;
    let nodes = sem.nodes();
    let decl = sem.scoping().symbol_declaration(symbol);
    let AstKind::FormalParameter(parameter) = nodes.kind(decl) else {
        return None;
    };
    let field = match (&parameter.pattern, field) {
        (BindingPattern::BindingIdentifier(_), field) => field.map(str::to_owned),
        (BindingPattern::ObjectPattern(o), None) => {
            let taken = o.properties.iter().find(|p| {
                p.value
                    .get_binding_identifier()
                    .is_some_and(|b| b.symbol_id.get() == Some(symbol))
            })?;
            Some(taken.key.static_name()?.as_str()?.to_owned())
        }
        _ => return None,
    };
    let list = nodes.parent_id(decl);
    let AstKind::FormalParameters(all) = nodes.kind(list) else {
        return None;
    };
    let function = nodes.parent_id(list);
    let named = match nodes.kind(function) {
        AstKind::Function(f) if f.id.is_some() => f.id.as_ref(),
        _ => match nodes.parent_kind(function) {
            AstKind::VariableDeclarator(d) => d.id.get_binding_identifier(),
            _ => None,
        },
    }?;
    Some(Maker {
        file,
        function: named.symbol_id.get()?,
        arg: all.items.iter().position(|p| p.span == parameter.span)?,
        field,
    })
}

/// The controls the action `call` declares is bound to, each with the side of
/// its binding it stands on (`control`, `up`, `negative`); None when they are
/// not written out.
fn bound<'a>(call: &'a CallExpression<'a>, sem: &Semantic<'a>) -> Option<Vec<(&'a str, &'a str)>> {
    let bindings = call
        .arguments
        .iter()
        .filter_map(|a| resolve(a.as_expression()?, sem))
        .find_map(|a| match a {
            Expression::ObjectExpression(o) => resolve(property(o, "bindings")?, sem),
            Expression::ArrayExpression(_) => Some(a),
            _ => None,
        });
    let Some(Expression::ArrayExpression(list)) = bindings else {
        return None;
    };
    let read: Option<Vec<_>> = list
        .elements
        .iter()
        .map(|b| match resolve(b.as_expression()?, sem)? {
            Expression::ObjectExpression(o) => Some(o),
            _ => None,
        })
        .collect();
    Some(
        read?
            .iter()
            .flat_map(|o| &o.properties)
            .filter_map(|p| match p {
                ObjectPropertyKind::ObjectProperty(p) => {
                    let side = match &p.key {
                        PropertyKey::StaticIdentifier(k) => k.name.as_str(),
                        PropertyKey::StringLiteral(k) => k.value.as_str()?,
                        _ => return None,
                    };
                    Some((side, literal(resolve(&p.value, sem)?)?.1))
                }
                ObjectPropertyKind::SpreadProperty(_) => None,
            })
            .collect(),
    )
}

/// What of a `Hud` left to itself gives an action to a phone's player.
#[derive(Clone, Copy, PartialEq)]
enum Reach {
    /// A button under the thumb, or a pair of them.
    Button,
    /// Its stick, which the first such action has.
    Stick,
    /// The camera's drag, which the first such action has.
    Drag,
    Nothing,
}

/// How the action `call` declares is reached: None when a phone's player
/// needs no control for it, as for one a touch does, or an extra of the
/// gamepad's, which a keyboard has no key for either.
fn reach<'a>(call: &'a CallExpression<'a>, sem: &Semantic<'a>) -> Option<Reach> {
    let kind = kind_of(call, sem);
    let Some(controls) = bound(call, sem) else {
        return Some(if kind == "axis2" {
            Reach::Stick
        } else {
            Reach::Button
        });
    };
    if controls.iter().any(|&(_, c)| c == "touch")
        || (!controls.is_empty() && controls.iter().all(|(_, c)| c.starts_with("pad.")))
    {
        return None;
    }
    let keyed = |side: &str, c: &str| {
        side != "scale"
            && !c.starts_with("pad.")
            && !["mouse.x", "mouse.y", "wheel."]
                .iter()
                .any(|motion| c.starts_with(motion))
    };
    let across = |side: &str| matches!(side, "up" | "down" | "left" | "right");
    Some(match kind {
        "axis2" if controls.contains(&("control", "mouse.xy")) => Reach::Drag,
        "axis2" if controls.iter().any(|&(s, c)| across(s) && keyed(s, c)) => Reach::Stick,
        "axis2" => Reach::Nothing,
        "axis" if !controls.iter().any(|&(s, c)| keyed(s, c)) => Reach::Nothing,
        _ => Reach::Button,
    })
}

/// A game's sources as they parsed, by their paths.
type Sources<'a> = [(&'a Path, Semantic<'a>)];

/// The actions the game declares, itself or through functions of its own.
#[derive(Default)]
struct Declared {
    names: BTreeMap<String, Reach>,
    /// The first of them a stick drives, and the camera's drag.
    first: [Option<String>; 2],
    makers: Vec<Maker>,
}

impl Declared {
    fn of(sources: &Sources<'_>) -> Declared {
        let mut out = Declared::default();
        out.calls(sources, 1, Some("name"), |_, call, _| {
            call.callee
                .get_member_expr()
                .and_then(|m| m.static_property_name()?.as_str())
                == Some("defineAction")
        });
        let mut next = 0;
        while let Some(m) = out.makers.get(next) {
            let (file, function, arg, field) = (m.file, m.function, m.arg, m.field.clone());
            let (path, home) = &sources[file];
            let name = home.scoping().symbol_name(function);
            out.calls(sources, arg, field.as_deref(), |at, call, sem| {
                let Expression::Identifier(id) = &call.callee else {
                    return false;
                };
                let symbol = id
                    .reference_id
                    .get()
                    .and_then(|r| sem.scoping().get_reference(r).symbol_id());
                if at == file {
                    return symbol == Some(function);
                }
                import_of(id, None, sem).is_some_and(|(module, export)| {
                    module.starts_with('.')
                        && export == name
                        && Path::new(module).file_stem() == path.file_stem()
                })
            });
            next += 1;
        }
        out
    }

    /// Reads argument `arg` of every call that `is` one of a maker.
    fn calls<'a>(
        &mut self,
        sources: &Sources<'a>,
        arg: usize,
        field: Option<&str>,
        is: impl Fn(usize, &CallExpression<'a>, &Semantic<'a>) -> bool,
    ) {
        for (file, (_, sem)) in sources.iter().enumerate() {
            for node in sem.nodes().iter() {
                if let AstKind::CallExpression(call) = node.kind()
                    && is(file, call, sem)
                    && let Some(e) = call.arguments.get(arg).and_then(Argument::as_expression)
                {
                    self.read(file, e, field, call, sem);
                }
            }
        }
    }

    fn read<'a>(
        &mut self,
        file: usize,
        e: &'a Expression<'a>,
        field: Option<&str>,
        call: &'a CallExpression<'a>,
        sem: &Semantic<'a>,
    ) {
        if let Some(maker) = parameter(file, e, field, sem) {
            if !self.makers.contains(&maker) {
                self.makers.push(maker);
            }
            return;
        }
        match (resolve(e, sem), field) {
            (Some(Expression::ObjectExpression(o)), Some(name)) => {
                if let Some(value) = property(o, name) {
                    return self.read(file, value, None, call, sem);
                }
                for p in &o.properties {
                    if let ObjectPropertyKind::SpreadProperty(s) = p {
                        self.read(file, &s.argument, field, call, sem);
                    }
                }
            }
            (Some(e), None) => {
                if let Some((_, name)) = literal(e)
                    && let Some(reach) = reach(call, sem)
                {
                    self.names.insert(name.to_owned(), reach);
                    if let Reach::Stick | Reach::Drag = reach {
                        self.first[usize::from(reach == Reach::Drag)]
                            .get_or_insert_with(|| name.to_owned());
                    }
                }
            }
            _ => {}
        }
    }
}

/// The kind of the action `call` declares, which it says itself or passes on.
fn kind_of<'a>(call: &'a CallExpression<'a>, sem: &Semantic<'a>) -> &'a str {
    let kind = |e: &'a Expression<'a>| {
        resolve(e, sem)
            .and_then(literal)
            .map(|(_, kind)| kind)
            .filter(|kind| matches!(*kind, "axis" | "axis2"))
    };
    call.arguments
        .iter()
        .filter_map(Argument::as_expression)
        .find_map(|a| match resolve(a, sem)? {
            Expression::ObjectExpression(o) => property(o, "kind").and_then(kind),
            _ => kind(a),
        })
        .unwrap_or("button")
}

#[derive(Default)]
struct Driven {
    names: BTreeSet<String>,
    /// A touch control's action is made at run time, so none can be called missing.
    open: bool,
    /// What a `Hud` is left to do itself: the buttons, the stick and the
    /// camera's drag.
    left: [bool; 3],
}

impl Driven {
    fn drive<'a>(&mut self, e: &'a Expression<'a>, sem: &Semantic<'a>) {
        let e = resolve(e, sem);
        if let Some(Expression::BooleanLiteral(_)) = e {
            return;
        }
        match e.and_then(literal) {
            Some((_, name)) => {
                self.names.insert(name.to_owned());
            }
            None => self.open = true,
        }
    }

    fn read<'a>(&mut self, sem: &Semantic<'a>) {
        for node in sem.nodes().iter() {
            match node.kind() {
                // One of a `Hud`'s actions: what a hint of a key has no picture for.
                // With `only: "keys"` it is on no phone.
                AstKind::ObjectExpression(o)
                    if property(o, "icon").is_some()
                        && property(o, "only")
                            .and_then(|e| literal(resolve(e, sem)?))
                            .is_none_or(|(_, only)| only != "keys") =>
                {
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
                    // A spread may hold them as well as not.
                    if control == "Hud" {
                        for (left, given) in self.left.iter_mut().zip(["actions", "move", "look"]) {
                            *left |= !tag.attributes.iter().any(|a| {
                                matches!(a, JSXAttributeItem::Attribute(a) if a.is_identifier(given))
                            });
                        }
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
                                self.names.extend(s.value.as_str().map(str::to_owned));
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
    let allocs: Vec<_> = files.iter().map(|_| Allocator::default()).collect();
    let parsed: Vec<_> = files
        .iter()
        .zip(&allocs)
        .filter_map(|((path, text), alloc)| {
            let parsed = Parser::new(alloc, text, SourceType::from_path(path).ok()?).parse();
            parsed
                .diagnostics
                .is_empty()
                .then_some((path.as_path(), parsed.program))
        })
        .collect();
    let sources: Vec<_> = parsed
        .iter()
        .map(|(path, program)| {
            let built = SemanticBuilder::new().with_build_nodes(true).build(program);
            (*path, built.semantic)
        })
        .collect();
    let mut driven = Driven::default();
    for (_, sem) in &sources {
        driven.read(sem);
    }
    if driven.open {
        return None;
    }
    let declared = Declared::of(&sources);
    let missing: Vec<_> = declared
        .names
        .iter()
        .filter(|&(name, reach)| {
            let first = |k: usize| declared.first[k].as_ref() == Some(name);
            let [buttons, stick, drag] = driven.left;
            !driven.names.contains(name)
                && !match reach {
                    Reach::Button => buttons,
                    Reach::Stick => stick && first(0),
                    Reach::Drag => drag && first(1),
                    Reach::Nothing => false,
                }
        })
        .map(|(name, _)| name)
        .collect();
    if missing.is_empty() {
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
        "fix": "leave `actions`, `move` and `look` out of `Hud`, which then finds each button and one-axis action with a key, the first two-axis action with keys and the first on `mouse.xy`; or name it there, or give it a `TouchButton` or a `VirtualJoystick`",
    }))
}

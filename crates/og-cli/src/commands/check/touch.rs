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

/// Whether a phone's player needs a control for the action `call` declares:
/// not for one a touch does, nor for an extra of the gamepad's, which a
/// keyboard has no key for either.
fn needs_a_control(controls: Option<&[(&str, &str)]>) -> bool {
    controls.is_none_or(|all| {
        !all.iter().any(|&(_, c)| c == "touch")
            && (all.is_empty() || all.iter().any(|(_, c)| !c.starts_with("pad.")))
    })
}

/// A game's sources as they parsed, by their paths.
type Sources<'a> = [(&'a Path, Semantic<'a>)];

/// The actions the game declares, itself or through functions of its own.
#[derive(Default)]
struct Declared {
    names: BTreeSet<String>,
    /// The first of them on the mouse's movement: the camera's.
    camera: Option<String>,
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
                if let Some((_, name)) = literal(e) {
                    let controls = bound(call, sem);
                    let controls = controls.as_deref();
                    if needs_a_control(controls) {
                        self.names.insert(name.to_owned());
                        if controls.is_some_and(|all| all.contains(&("control", "mouse.xy"))) {
                            self.camera.get_or_insert_with(|| name.to_owned());
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

#[derive(Default)]
struct Driven {
    names: BTreeSet<String>,
    /// A touch control's action is made at run time, so none can be called missing.
    open: bool,
    /// A `Hud` is left to turn the camera by the glass's right half.
    drags: bool,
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
                    // `TouchPrimitive.Root` is a part of what was imported.
                    let whole = || match &tag.name {
                        JSXElementName::MemberExpression(m) => match &m.object {
                            JSXMemberExpressionObject::IdentifierReference(id) => {
                                import_of(id, None, sem)
                            }
                            _ => None,
                        },
                        _ => None,
                    };
                    let Some((module, control)) = imported(&tag.name, sem).or_else(whole) else {
                        continue;
                    };
                    if !module.starts_with("@origingame/engine/ui") || SHOWS.contains(&control) {
                        continue;
                    }
                    self.drags |= control == "Hud"
                        && !tag.attributes.iter().any(|a| {
                            matches!(a, JSXAttributeItem::Attribute(a) if a.is_identifier("look"))
                        });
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
        .filter(|&name| {
            !driven.names.contains(name)
                && !(driven.drags && declared.camera.as_ref() == Some(name))
        })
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
        "fix": "draw its control with the rest of the phone's screen (`og brief uiScreen`) and place it in the `touch` of `Hud`: a `TouchButton` or a `VirtualJoystick` with a part of the skin, or a `TouchPrimitive` round a picture",
    }))
}

//! OG9123: a name written in the code that nothing will answer to: the control
//! of an input binding, the content id given to a loader. Both are strings to
//! TypeScript, and each stopped the game at its start. Only a name written out
//! is held to anything; a computed one is left to the runtime.

use super::codes::NO_SUCH_NAME as CODE;
use super::icons::{literal, resolve};
use super::{Diagnostic, Path, PathBuf, Report, typescript_path};
use og_cook::cook::{source_index::Index, ts_refs};
use og_input::actions::{ActionKind, Binding};
use oxc_allocator::Allocator;
use oxc_ast::{AstKind, ast::*};
use oxc_parser::Parser;
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_span::{GetSpan, SourceType};
use std::collections::BTreeMap;

/// A property's string, where it is written out.
fn text<'a>(
    object: &'a ObjectExpression<'a>,
    name: &str,
    sem: &Semantic<'a>,
) -> Option<(u32, &'a str)> {
    literal(resolve(&object.find_property(name)?.value, sem)?)
}

/// Why a binding names no control for any of `kinds`, where all of it is written out.
fn fault<'a>(
    object: &'a ObjectExpression<'a>,
    kinds: &[ActionKind],
    sem: &Semantic<'a>,
) -> Option<String> {
    let mut binding = Binding::default();
    for (name, slot) in [
        ("control", &mut binding.control),
        ("negative", &mut binding.negative),
        ("positive", &mut binding.positive),
        ("up", &mut binding.up),
        ("down", &mut binding.down),
        ("left", &mut binding.left),
        ("right", &mut binding.right),
    ] {
        if object.find_property(name).is_some() {
            text(object, name, sem)?.1.clone_into(slot);
        }
    }
    if object.find_property("modifiers").is_some()
        || object.properties.iter().any(ObjectPropertyKind::is_spread)
    {
        return None;
    }
    let faults: Option<Vec<String>> = kinds.iter().map(|k| binding.check(*k).err()).collect();
    faults?.into_iter().next()
}

/// The faults of an object's bindings: those it lists under `bindings`, held to its `kind`
/// where it names one, and itself where its `control` is a pad's or a mouse's, as in a table
/// of actions a loop defines.
fn bindings<'a>(
    object: &'a ObjectExpression<'a>,
    sem: &Semantic<'a>,
    out: &mut BTreeMap<u32, String>,
) {
    let every = ActionKind::NAMES.map(|k| ActionKind::from_name(k).expect("its own name"));
    if let Some(Expression::ArrayExpression(list)) = object
        .find_property("bindings")
        .and_then(|p| resolve(&p.value, sem))
    {
        let named = text(object, "kind", sem).and_then(|(_, k)| ActionKind::from_name(k));
        let kinds = named.as_ref().map_or(&every[..], std::slice::from_ref);
        for item in list.elements.iter().filter_map(|e| e.as_expression()) {
            if let Some(Expression::ObjectExpression(binding)) = resolve(item, sem)
                && let Some(why) = fault(binding, kinds, sem)
            {
                out.insert(binding.span().start, why);
            }
        }
    }
    let device = |c: &str| {
        ["pad.", "mouse.", "wheel."]
            .iter()
            .any(|d| c.starts_with(d))
    };
    if text(object, "control", sem).is_some_and(|(_, c)| device(c))
        && let Some(why) = fault(object, &every, sem)
    {
        out.entry(object.span().start).or_insert(why);
    }
}

pub(super) fn check_files(
    root: &Path,
    files: &[(PathBuf, String)],
    index: Option<&Index>,
    report: &mut Report,
) {
    // A bundle the game opens itself holds ids this project does not declare.
    let index = index.filter(|_| !files.iter().any(|(_, s)| s.contains("load.bundle(")));
    for (path, source) in files {
        let mut found = BTreeMap::new();
        if (source.contains("bindings") || source.contains("control"))
            && let Ok(kind) = SourceType::from_path(path)
        {
            let alloc = Allocator::default();
            let parsed = Parser::new(&alloc, source, kind).parse();
            if parsed.diagnostics.is_empty() {
                let sem = SemanticBuilder::new()
                    .with_build_nodes(true)
                    .build(&parsed.program)
                    .semantic;
                for node in sem.nodes().iter() {
                    if let AstKind::ObjectExpression(object) = node.kind() {
                        bindings(object, &sem, &mut found);
                    }
                }
            }
        }
        if let Some(index) = index
            && let Ok(refs) = ts_refs::parse(path, source)
        {
            for load in refs.loads {
                let id = load.value.split('#').next().unwrap_or_default();
                if !index.entries.contains_key(id) {
                    found.insert(
                        load.range.start as u32,
                        format!(
                            "no content declares `{id}`: a loader takes the id of a declaration in content/ (content/audio/night.ts is base/audio/night), not a file under assets/"
                        ),
                    );
                }
            }
        }
        for (at, message) in found {
            let file = typescript_path(path.strip_prefix(root).unwrap_or(path));
            let (line, col) = super::system_access::line_col(source, at as usize);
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
}

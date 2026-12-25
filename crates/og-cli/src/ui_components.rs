//! Individual built-in UI component reference entries, read from TSX source.

use std::collections::BTreeSet;
use std::fmt::Write;
use std::path::Path;

use oxc_allocator::Allocator;
use oxc_ast::ast::{
    Comment, Declaration, Expression, ObjectPropertyKind, Program, Statement,
    TSInterfaceDeclaration, TSSignature, TSType,
};
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType, Span};

/// Built-in UI control barrel: `(barrel_dir, import_specifier)`.
const BARRELS: &[(&str, &str)] = &[(
    "packages/engine/src/ui/controls",
    "@origingame/engine/ui/controls",
)];

/// One prop or field: its name, whether it may be left out, its type as
/// written and its doc comment.
#[derive(Clone, serde::Serialize)]
struct Field {
    name: String,
    optional: bool,
    ty: String,
    doc: String,
}

/// One exported component, read from its file.
#[derive(serde::Serialize)]
struct Component {
    name: String,
    /// Its file, from the repository root.
    file: String,
    /// Its public package import path (`@origingame/engine/ui/controls`).
    import: String,
    /// Where it is filed: the components' kit (`hud`), `controls` or `screens`.
    kit: String,
    doc: String,
    props: Vec<Field>,
    /// The file's other interfaces and type literals the props name.
    rows: Vec<(String, Vec<Field>)>,
    panel: bool,
    fixtures: Vec<String>,
    mocks: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    mock_file: Option<String>,
    actions: Vec<(String, String)>,
    /// The functions its file exports beside it (`formatWorldPoint`):
    /// each name, its signature after the name and its doc comment.
    helpers: Vec<(String, String, String)>,
}

/// A doc comment's text: `/** … */` without its delimiters and leading
/// stars, lines joined, blank lines kept as paragraph breaks. A fenced
/// block (an example) keeps its lines and indentation as written.
fn doc_text(raw: &str) -> String {
    let body = raw.trim_start_matches("/**").trim_end_matches("*/");
    let mut paras: Vec<String> = vec![String::new()];
    let mut fenced = false;
    for line in body.lines() {
        // The line after its leading star and the one space that follows it.
        let line = line.trim_start();
        let line = line.strip_prefix('*').unwrap_or(line);
        let line = line.strip_prefix(' ').unwrap_or(line).trim_end();
        if line.trim_start().starts_with("```") {
            if !fenced && !paras.last().is_some_and(String::is_empty) {
                paras.push(String::new());
            }
            let p = paras.last_mut().expect("one paragraph");
            if !p.is_empty() {
                p.push('\n');
            }
            p.push_str(line.trim_start());
            fenced = !fenced;
            if !fenced {
                paras.push(String::new());
            }
            continue;
        }
        if fenced {
            let p = paras.last_mut().expect("one paragraph");
            p.push('\n');
            p.push_str(line);
            continue;
        }
        let line = line.trim();
        if line.is_empty() {
            if !paras.last().is_some_and(String::is_empty) {
                paras.push(String::new());
            }
            continue;
        }
        let p = paras.last_mut().expect("one paragraph");
        if !p.is_empty() {
            p.push(' ');
        }
        p.push_str(line);
    }
    paras.retain(|p| !p.is_empty());
    paras.join("\n\n")
}

/// The doc comment written right before the node starting at `at`.
fn doc_at(comments: &[Comment], src: &str, at: u32) -> String {
    comments
        .iter()
        .rev()
        .find(|c| c.attached_to == at && c.is_block())
        .map(|c| c.span.source_text(src))
        .filter(|t| t.starts_with("/**"))
        .map(doc_text)
        .unwrap_or_default()
}

/// Source text with its runs of white space as one space.
fn squash(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn fields(sigs: &[TSSignature], comments: &[Comment], src: &str) -> Vec<Field> {
    sigs.iter()
        .filter_map(|s| match s {
            TSSignature::TSPropertySignature(p) => Some(Field {
                name: p.key.static_name()?.as_str()?.to_string(),
                optional: p.optional,
                ty: p
                    .type_annotation
                    .as_ref()
                    .map(|t| squash(t.type_annotation.span().source_text(src)))
                    .unwrap_or_default(),
                doc: doc_at(comments, src, p.span.start),
            }),
            TSSignature::TSMethodSignature(m) => Some(Field {
                name: m.key.static_name()?.as_str()?.to_string(),
                optional: m.optional,
                ty: squash(
                    Span::new(m.key.span().end, m.span.end)
                        .source_text(src)
                        .trim_end_matches([';', ',']),
                ),
                doc: doc_at(comments, src, m.span.start),
            }),
            _ => None,
        })
        .collect()
}

/// A file's exported interfaces and object type aliases, each with its fields.
fn exported_types(
    program: &Program<'_>,
    comments: &[Comment],
    src: &str,
) -> Vec<(String, Vec<Field>)> {
    let mut types = Vec::new();
    for s in &program.body {
        let Statement::ExportDeclaration(e) = s else {
            continue;
        };
        match &e.declaration {
            Declaration::TSInterfaceDeclaration(i) => {
                types.push((i.id.name.to_string(), fields(&i.body.body, comments, src)));
            }
            Declaration::TSTypeAliasDeclaration(t) => {
                if let TSType::TSTypeLiteral(l) = &t.type_annotation {
                    types.push((t.id.name.to_string(), fields(&l.members, comments, src)));
                }
            }
            _ => {}
        }
    }
    types
}

/// Those of `types` a signature names, and those their fields' types name in
/// turn, in the file's order: what a function takes and answers, to the last
/// field (`defineScreenStack`'s desc, its rules and the stack it returns).
fn named_types<'t>(types: &'t [(String, Vec<Field>)], sig: &str) -> Vec<&'t (String, Vec<Field>)> {
    let names = |text: &str, t: &str| {
        text.split(|c: char| !(c.is_alphanumeric() || c == '_'))
            .any(|w| w == t)
    };
    let mut picked = vec![false; types.len()];
    loop {
        let mut grew = false;
        for (i, (t, fs)) in types.iter().enumerate() {
            if picked[i] || fs.is_empty() {
                continue;
            }
            let named = names(sig, t)
                || types
                    .iter()
                    .zip(&picked)
                    .any(|((_, of), &p)| p && of.iter().any(|f| names(&f.ty, t)));
            if named {
                picked[i] = true;
                grew = true;
            }
        }
        if !grew {
            break;
        }
    }
    types
        .iter()
        .zip(picked)
        .filter_map(|(t, p)| p.then_some(t))
        .collect()
}

/// A type's fields as a table under its name.
fn type_table(out: &mut String, name: &str, fs: &[Field]) {
    let _ = write!(
        out,
        "\n`{name}`:\n\n| Field | Type | What |\n|---|---|---|\n"
    );
    for f in fs {
        let _ = writeln!(
            out,
            "| `{}{}` | `{}` | {} |",
            f.name,
            if f.optional { "?" } else { "" },
            cell(&f.ty),
            cell(&f.doc)
        );
    }
}

/// One heritage base: `(base_name, omitted_field_names)`.
type HeritageBase = (String, Vec<String>);

fn interface_bases(i: &TSInterfaceDeclaration<'_>, src: &str) -> Vec<HeritageBase> {
    i.extends
        .iter()
        .filter_map(|h| {
            let name = h.type_name.span().source_text(src).trim();
            if name == "Omit" {
                let args = h.type_arguments.as_ref()?;
                let base = args.params.first()?.span().source_text(src).trim();
                let base_ident = base.split('<').next().unwrap_or(base).trim().to_string();
                let omitted = args
                    .params
                    .get(1)
                    .map(|p| {
                        p.span()
                            .source_text(src)
                            .split('|')
                            .filter_map(|part| {
                                let t = part.trim();
                                if (t.starts_with('"') && t.ends_with('"'))
                                    || (t.starts_with('\'') && t.ends_with('\''))
                                {
                                    Some(t[1..t.len() - 1].to_string())
                                } else {
                                    None
                                }
                            })
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                Some((base_ident, omitted))
            } else if !name.is_empty() {
                Some((name.to_string(), Vec::new()))
            } else {
                None
            }
        })
        .collect()
}

/// Flattens fields of `name` including any same-file `extends` bases (base fields first,
/// child overrides winning on duplicate field names, respecting `Omit<Base, ...>`).
fn resolve_fields(
    name: &str,
    types: &[(String, Vec<Field>)],
    bases: &[(String, Vec<HeritageBase>)],
    visiting: &mut Vec<String>,
) -> Vec<Field> {
    if visiting.iter().any(|v| v == name) {
        return Vec::new();
    }
    visiting.push(name.to_string());
    let mut out: Vec<Field> = Vec::new();
    if let Some((_, parents)) = bases.iter().find(|(n, _)| n == name) {
        for (parent, omitted) in parents {
            for f in resolve_fields(parent, types, bases, visiting) {
                if omitted.iter().any(|o| o == &f.name) {
                    continue;
                }
                if let Some(existing) = out.iter_mut().find(|e| e.name == f.name) {
                    *existing = f;
                } else {
                    out.push(f);
                }
            }
        }
    }
    if let Some((_, own)) = types.iter().find(|(n, _)| n == name) {
        for f in own {
            if let Some(existing) = out.iter_mut().find(|e| e.name == f.name) {
                *existing = f.clone();
            } else {
                out.push(f.clone());
            }
        }
    }
    visiting.pop();
    out
}

/// An exported `const`'s initializer, under `as const` and `satisfies`.
fn exported_const<'p, 'a>(program: &'p Program<'a>, name: &str) -> Option<&'p Expression<'a>> {
    program.body.iter().find_map(|s| {
        let Statement::ExportDeclaration(e) = s else {
            return None;
        };
        let Declaration::VariableDeclaration(v) = &e.declaration else {
            return None;
        };
        v.declarations
            .iter()
            .find(|d| d.id.get_identifier_name().is_some_and(|n| n == name))
            .and_then(|d| d.init.as_ref())
            .map(Expression::get_inner_expression)
    })
}

/// An export's file, from the repository root, resolved relative to `barrel_dir`.
fn file_of(root: &Path, barrel_dir: &str, rel: &str) -> String {
    let base = format!("{barrel_dir}/{rel}").replace("/./", "/");
    let mut parts: Vec<&str> = Vec::new();
    for seg in base.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    let stem = parts.join("/");
    let tsx = format!("{stem}.tsx");
    if root.join(&tsx).is_file() {
        tsx
    } else {
        format!("{stem}.ts")
    }
}

/// A function's signature after its name, its doc comment and the types its
/// signature names.
type Helper = (String, String, Vec<(String, Vec<Field>)>);

/// An exported function that is not a component (its name is not
/// capitalized): its signature after the name (`(text: string): T[]`), its
/// doc comment and the types of its file the signature names; none when the
/// file exports no function `local`.
fn helper(root: &Path, barrel_dir: &str, local: &str, rel: &str) -> Result<Option<Helper>, String> {
    let file = file_of(root, barrel_dir, rel);
    let src = std::fs::read_to_string(root.join(&file)).map_err(|e| format!("{file}: {e}"))?;
    let alloc = Allocator::default();
    let parsed = Parser::new(&alloc, &src, SourceType::tsx()).parse();
    if parsed.diagnostics.has_errors() {
        return Err(format!("{file}: does not parse"));
    }
    let program = &parsed.program;
    Ok(program.body.iter().find_map(|s| {
        let Statement::ExportDeclaration(e) = s else {
            return None;
        };
        let Declaration::FunctionDeclaration(f) = &e.declaration else {
            return None;
        };
        let id = f.id.as_ref().filter(|i| i.name == local)?;
        let end = f.body.as_ref().map_or(f.span.end, |b| b.span.start);
        let sig = squash(Span::new(id.span.end, end).source_text(&src));
        let doc = doc_at(&program.comments[..], &src, e.span.start);
        let types = exported_types(program, &program.comments[..], &src);
        let named = named_types(&types, &sig).into_iter().cloned().collect();
        Some((sig, doc, named))
    }))
}

fn read(
    root: &Path,
    barrel_dir: &str,
    import: &str,
    name: &str,
    local: &str,
    rel: &str,
) -> Result<Option<Component>, String> {
    let file = file_of(root, barrel_dir, rel);
    let src = std::fs::read_to_string(root.join(&file)).map_err(|e| format!("{file}: {e}"))?;
    let mut comp = parse_component(name, local, file, &src)?;
    if let Some(c) = comp.as_mut() {
        c.import = import.to_string();
    }
    Ok(comp)
}

fn parse_component(
    name: &str,
    local: &str,
    file: String,
    src: &str,
) -> Result<Option<Component>, String> {
    let alloc = Allocator::default();
    let parsed = Parser::new(&alloc, src, SourceType::tsx()).parse();
    if parsed.diagnostics.has_errors() {
        return Err(format!("{file}: does not parse"));
    }
    let program = &parsed.program;
    let comments = &program.comments[..];
    let mut found_fn = false;
    let mut doc = String::new();
    let mut props_type = String::new();
    let mut types: Vec<(String, Vec<Field>)> = Vec::new();
    let mut bases: Vec<(String, Vec<HeritageBase>)> = Vec::new();
    for s in &program.body {
        let (decl, at) = match s {
            Statement::ExportDeclaration(e) => (&e.declaration, e.span.start),
            _ => continue,
        };
        match decl {
            Declaration::FunctionDeclaration(f)
                if f.id.as_ref().is_some_and(|i| i.name == local) =>
            {
                found_fn = true;
                doc = doc_at(comments, src, at);
                if let Some(t) = f
                    .params
                    .items
                    .first()
                    .and_then(|p| p.type_annotation.as_ref())
                {
                    props_type = squash(t.type_annotation.span().source_text(src));
                    if let TSType::TSTypeLiteral(l) = &t.type_annotation {
                        types.push((props_type.clone(), fields(&l.members, comments, src)));
                    } else {
                        props_type = props_type
                            .split('<')
                            .next()
                            .unwrap_or(&props_type)
                            .to_string();
                    }
                }
            }
            Declaration::TSInterfaceDeclaration(i) => {
                let b = interface_bases(i, src);
                if !b.is_empty() {
                    bases.push((i.id.name.to_string(), b));
                }
                types.push((i.id.name.to_string(), fields(&i.body.body, comments, src)));
            }
            Declaration::VariableDeclaration(v) => {
                for d in &v.declarations {
                    if !d
                        .id
                        .get_binding_identifier()
                        .is_some_and(|id| id.name == local)
                    {
                        continue;
                    }
                    let init = d.init.as_ref().map(Expression::get_inner_expression);
                    // A compound control takes its options on the state factory, not the barrel export.
                    let signature = match init {
                        Some(Expression::CallExpression(call)) if matches!(&call.callee, Expression::Identifier(id) if id.name == "definePrimitive") =>
                        {
                            let Some(Expression::ObjectExpression(spec)) =
                                call.arguments.first().and_then(|a| a.as_expression())
                            else {
                                continue;
                            };
                            spec.properties.iter().find_map(|p| match p {
                                ObjectPropertyKind::ObjectProperty(p)
                                    if p.key.static_name().is_some_and(|n| n == "state") =>
                                {
                                    Some(p.value.get_inner_expression())
                                }
                                _ => None,
                            })
                        }
                        _ => init,
                    };
                    if let Some(Expression::ArrowFunctionExpression(f)) = signature {
                        found_fn = true;
                        doc = doc_at(comments, src, at);
                        if let Some(t) = f
                            .params
                            .items
                            .first()
                            .and_then(|p| p.type_annotation.as_ref())
                        {
                            props_type = squash(t.type_annotation.span().source_text(src));
                            if let TSType::TSTypeLiteral(l) = &t.type_annotation {
                                types.push((props_type.clone(), fields(&l.members, comments, src)));
                            } else {
                                props_type = props_type
                                    .split('<')
                                    .next()
                                    .unwrap_or(&props_type)
                                    .to_string();
                            }
                        }
                    }
                }
            }
            Declaration::TSTypeAliasDeclaration(t) => {
                if let TSType::TSTypeLiteral(l) = &t.type_annotation {
                    types.push((t.id.name.to_string(), fields(&l.members, comments, src)));
                }
            }
            _ => {}
        }
    }
    if !found_fn {
        return Ok(None);
    }
    // The interfaces are often not exported; read every one in the file.
    for s in &program.body {
        if let Statement::TSInterfaceDeclaration(i) = s
            && !types.iter().any(|(n, _)| n.as_str() == i.id.name.as_str())
        {
            let b = interface_bases(i, src);
            if !b.is_empty() {
                bases.push((i.id.name.to_string(), b));
            }
            types.push((i.id.name.to_string(), fields(&i.body.body, comments, src)));
        }
        if let Statement::TSTypeAliasDeclaration(t) = s
            && let TSType::TSTypeLiteral(l) = &t.type_annotation
            && !types.iter().any(|(n, _)| n.as_str() == t.id.name.as_str())
        {
            types.push((t.id.name.to_string(), fields(&l.members, comments, src)));
        }
    }
    let props = if props_type.is_empty() {
        Vec::new()
    } else {
        let mut visiting = Vec::new();
        resolve_fields(&props_type, &types, &bases, &mut visiting)
    };
    types.retain(|(n, _)| *n != props_type);
    // The row types the props name, in the order they first appear.
    let mut rows = Vec::new();
    for f in &props {
        for (n, _) in &types {
            let named =
                f.ty.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .any(|w| w == n);
            if named && !rows.iter().any(|(r, _): &(String, Vec<Field>)| r == n) {
                let mut visiting = Vec::new();
                rows.push((n.clone(), resolve_fields(n, &types, &bases, &mut visiting)));
            }
        }
    }
    let panel = matches!(exported_const(program, "ground"), Some(Expression::StringLiteral(s)) if s.value == "panel");
    let keys = |name: &str| -> Vec<(String, String)> {
        let Some(Expression::ObjectExpression(o)) = exported_const(program, name) else {
            return Vec::new();
        };
        o.properties
            .iter()
            .filter_map(|p| match p {
                ObjectPropertyKind::ObjectProperty(p) => Some((
                    p.key.static_name()?.as_str()?.to_string(),
                    match p.value.get_inner_expression() {
                        Expression::StringLiteral(s) => s.value.display().to_string(),
                        _ => String::new(),
                    },
                )),
                ObjectPropertyKind::SpreadProperty(_) => None,
            })
            .collect()
    };
    let kit = file.rsplit('/').nth(1).unwrap_or_default().to_string();
    Ok(Some(Component {
        name: name.to_string(),
        file,
        import: "@origingame/engine/ui/controls".into(),
        kit,
        doc,
        props,
        rows,
        panel,
        fixtures: keys("fixtures").into_iter().map(|(k, _)| k).collect(),
        mocks: keys("mocks").into_iter().map(|(k, _)| k).collect(),
        mock_file: None,
        actions: keys("actions"),
        helpers: Vec::new(),
    }))
}

/// Project and optional built-in fixtures, inspected without importing game code.
pub fn workbench(root: &Path, builtins: Option<&Path>) -> Result<serde_json::Value, String> {
    let mut files = og_cook::cook::source_project::files(root).map_err(|e| e.to_string())?;
    if let Some(ui) = builtins {
        files.extend(og_cook::cook::source_project::files(ui).map_err(|e| e.to_string())?);
    }
    files.sort();
    let mut out = Vec::new();
    for file in files
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "tsx"))
    {
        let src = std::fs::read_to_string(&file).map_err(|e| e.to_string())?;
        let mock = file.with_extension("ui-mock.ts");
        let sidecar = mock
            .is_file()
            .then(|| std::fs::read_to_string(&mock))
            .transpose()
            .map_err(|e| e.to_string())?;
        let alloc = Allocator::default();
        let parsed = Parser::new(&alloc, &src, SourceType::tsx()).parse();
        if parsed.diagnostics.has_errors() {
            return Err(format!("{}: does not parse", file.display()));
        }
        let mock_alloc = Allocator::default();
        let mock_parsed = sidecar
            .as_ref()
            .map(|src| Parser::new(&mock_alloc, src, SourceType::ts()).parse());
        if mock_parsed
            .as_ref()
            .is_some_and(|p| p.diagnostics.has_errors())
        {
            return Err(format!("{}: does not parse", mock.display()));
        }
        for statement in &parsed.program.body {
            let Statement::ExportDeclaration(export) = statement else {
                continue;
            };
            let names: Vec<&str> = match &export.declaration {
                Declaration::FunctionDeclaration(f) => {
                    f.id.iter().map(|id| id.name.as_str()).collect()
                }
                Declaration::VariableDeclaration(v) => v
                    .declarations
                    .iter()
                    .filter_map(|d| d.id.get_binding_identifier().map(|id| id.name.as_str()))
                    .collect(),
                _ => Vec::new(),
            };
            for name in names
                .into_iter()
                .filter(|n| n.starts_with(char::is_uppercase))
            {
                let path = file.to_string_lossy().replace('\\', "/");
                if let Some(mut component) = parse_component(name, name, path, &src)? {
                    component.mock_file = mock
                        .is_file()
                        .then(|| mock.to_string_lossy().replace('\\', "/"));
                    if let Some(parsed) = &mock_parsed {
                        for (name, keys) in [
                            ("fixtures", &mut component.fixtures),
                            ("mocks", &mut component.mocks),
                        ] {
                            if let Some(Expression::ObjectExpression(object)) =
                                exported_const(&parsed.program, name)
                            {
                                *keys = object
                                    .properties
                                    .iter()
                                    .filter_map(|p| match p {
                                        ObjectPropertyKind::ObjectProperty(p) => {
                                            p.key.static_name()?.as_str().map(str::to_owned)
                                        }
                                        _ => None,
                                    })
                                    .collect();
                            }
                        }
                    }
                    out.push(component);
                }
            }
        }
    }
    serde_json::to_value(out).map_err(|e| e.to_string())
}

type BarrelExport = (&'static str, &'static str, String, String, String);

/// The value exports of each tiered barrel (`controls/index.tsx`, `game/index.tsx`),
/// as `(barrel_dir, import, exported name, local name, relative source)`.
fn exports(root: &Path) -> Result<Vec<BarrelExport>, String> {
    let mut out = Vec::new();
    for &(dir, import) in BARRELS {
        let index = format!("{dir}/index.tsx");
        let src =
            std::fs::read_to_string(root.join(&index)).map_err(|e| format!("{index}: {e}"))?;
        let alloc = Allocator::default();
        let parsed = Parser::new(&alloc, &src, SourceType::tsx()).parse();
        for s in &parsed.program.body {
            if let Statement::ExportFromDeclaration(e) = s {
                if e.export_kind.is_type() {
                    continue;
                }
                for sp in &e.specifiers {
                    if sp.export_kind.is_type() {
                        continue;
                    }
                    out.push((
                        dir,
                        import,
                        sp.exported.name().to_string(),
                        sp.local.name().to_string(),
                        e.source.value.display().to_string(),
                    ));
                }
            }
        }
    }
    Ok(out)
}

fn cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', " ")
}

/// One `(name, body)` per exported component; no whole-page author manual.
pub fn entries(root: &Path) -> Result<Vec<(String, String)>, String> {
    let list = exports(root)?;
    let mut comps: Vec<Component> = Vec::new();
    let mut helpers: Vec<(&String, &str, String, Helper)> = Vec::new();
    for (dir, import, name, local, rel) in &list {
        // A component is capitalized; a function beside one (a layout's
        // save and restore) is listed on its file's component.
        let got = if name.starts_with(|c: char| c.is_ascii_uppercase()) {
            read(root, dir, import, name, local, rel).map(|c| c.map(|c| comps.push(c)))
        } else {
            helper(root, dir, local, rel)
                .map(|h| h.map(|h| helpers.push((name, import, file_of(root, dir, rel), h))))
        };
        got.map_err(|e| format!("{name}: {e}"))?;
    }
    let mut standalone_helpers: Vec<(String, String)> = Vec::new();
    let mut bare = Vec::new();
    for (name, import, file, (sig, doc, types)) in helpers {
        match comps.iter_mut().find(|c| c.file == file) {
            Some(c) => c.helpers.push((name.clone(), sig, doc)),
            None => {
                let mut body = format!(
                    "{doc}\n\n`import {{ {name} }} from \"{import}\"` (function, `{file}`).\n\n```ts\n{name}{sig}\n```\n"
                );
                for (t, fs) in &types {
                    for f in fs.iter().filter(|f| f.doc.is_empty()) {
                        bare.push(format!("{t}.{} ({file})", f.name));
                    }
                    type_table(&mut body, t, fs);
                }
                standalone_helpers.push((name.clone(), body));
            }
        }
    }
    // The page is the component's only documentation: a component, prop or
    // row field without a doc comment fails generation, every one named.
    for c in &comps {
        if c.doc.is_empty() {
            bare.push(format!("{} ({})", c.name, c.file));
        }
        let rows = c.rows.iter().map(|(row, fs)| (row.as_str(), fs));
        for (of, fs) in std::iter::once((c.name.as_str(), &c.props)).chain(rows) {
            for f in fs.iter().filter(|f| f.doc.is_empty()) {
                bare.push(format!("{of}.{} ({})", f.name, c.file));
            }
        }
    }
    bare.sort();
    bare.dedup();
    if !bare.is_empty() {
        return Err(format!(
            "{} UI components, props or row fields have no doc comment:\n  {}",
            bare.len(),
            bare.join("\n  ")
        ));
    }
    let mut entries = Vec::new();
    for c in &comps {
        let mut out = String::new();
        let _ = writeln!(out, "{}", c.doc);
        let _ = writeln!(
            out,
            "\n`import {{ {} }} from \"{}\"` (kit `{}`, `{}`). Import directly or author a project-owned variant under `src/ui/` (`og api show apply-ui` for a runnable example).",
            c.name, c.import, c.kit, c.file
        );
        if !c.props.is_empty() {
            out.push_str("\n| Prop | Type | What |\n|---|---|---|\n");
            for f in &c.props {
                let _ = writeln!(
                    out,
                    "| `{}{}` | `{}` | {} |",
                    f.name,
                    if f.optional { "?" } else { "" },
                    cell(&f.ty),
                    cell(&f.doc)
                );
            }
        }
        for (row, fs) in &c.rows {
            let _ = write!(
                out,
                "\nEach `{row}`:\n\n| Field | Type | What |\n|---|---|---|\n"
            );
            for f in fs {
                let _ = writeln!(
                    out,
                    "| `{}{}` | `{}` | {} |",
                    f.name,
                    if f.optional { "?" } else { "" },
                    cell(&f.ty),
                    cell(&f.doc)
                );
            }
        }
        if c.panel {
            out.push_str("\nA piece of a panel: drawn on a panel's ground.\n");
        }
        if !c.fixtures.is_empty() {
            let s: Vec<String> = c.fixtures.iter().map(|s| format!("`{s}`")).collect();
            let _ = writeln!(out, "\nFixtures: {}.", s.join(", "));
        }
        if !c.actions.is_empty() {
            let s: Vec<String> = c
                .actions
                .iter()
                .map(|(k, v)| {
                    if v.is_empty() {
                        format!("`{k}`")
                    } else {
                        format!("`{k}` ({v})")
                    }
                })
                .collect();
            let _ = writeln!(out, "\nActions: {}.", s.join(", "));
        }
        if !c.helpers.is_empty() {
            let _ = writeln!(
                out,
                "\nFunctions beside it, imported by name from `{}`:\n",
                c.import
            );
            for (name, sig, doc) in &c.helpers {
                let _ = writeln!(out, "- `{name}{sig}`: {}", doc.replace('\n', " "));
            }
        }
        entries.push((c.name.clone(), out));
    }
    entries.extend(standalone_helpers);
    Ok(entries)
}

/// The behaviors' directory (`og.ui` behaviors and `definePrimitive`), which
/// `@origingame/engine/ui` re-exports.
const BEHAVIORS: &str = "packages/engine/src/ui/behaviors";

/// One `(name, body)` per exported function of the behaviors: its doc, its
/// import, its signature and the fields of the option and state interfaces
/// it names, so `og api find`/`show` reach `createRovingFocus` and
/// `definePrimitive` as they reach a component.
pub fn behaviors(root: &Path) -> Result<Vec<(String, String)>, String> {
    let dir = root.join(BEHAVIORS);
    let mut files: Vec<_> = std::fs::read_dir(&dir)
        .map_err(|e| format!("{BEHAVIORS}: {e}"))?
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".ts") && n != "index.ts")
        .collect();
    files.sort();
    let mut out = Vec::new();
    for name in files {
        let file = format!("{BEHAVIORS}/{name}");
        let src = std::fs::read_to_string(root.join(&file)).map_err(|e| format!("{file}: {e}"))?;
        let alloc = Allocator::default();
        let parsed = Parser::new(&alloc, &src, SourceType::ts()).parse();
        if parsed.diagnostics.has_errors() {
            return Err(format!("{file}: does not parse"));
        }
        let program = &parsed.program;
        let comments = &program.comments[..];
        let types = exported_types(program, comments, &src);
        for s in &program.body {
            let Statement::ExportDeclaration(e) = s else {
                continue;
            };
            let Declaration::FunctionDeclaration(f) = &e.declaration else {
                continue;
            };
            let Some(id) = f.id.as_ref() else {
                continue;
            };
            let end = f.body.as_ref().map_or(f.span.end, |b| b.span.start);
            let sig = squash(Span::new(id.span.end, end).source_text(&src));
            let doc = doc_at(comments, &src, e.span.start);
            if doc.is_empty() {
                return Err(format!("{file}: {} has no doc comment", id.name));
            }
            let mut body = format!(
                "{doc}\n\n`import {{ {n} }} from \"@origingame/engine/ui\"` (behavior, `{file}`).\n\n```ts\n{n}{sig}\n```\n",
                n = id.name
            );
            for (t, fs) in named_types(&types, &sig) {
                type_table(&mut body, t, fs);
            }
            out.push((id.name.to_string(), body));
        }
    }
    Ok(out)
}

/// The module a game's TSX imports its runtime from, and that module's source.
const RUNTIME: (&str, &str) = ("packages/engine/src/ui/index.ts", "@origingame/engine/ui");
/// The module a game's tests play it with.
const PLAYTEST: (&str, &str) = (
    "packages/engine/src/playtest.ts",
    "@origingame/engine/playtest",
);

/// One `(name, body)` per function, host element and type a game's TSX
/// imports from `@origingame/engine/ui` beside the behaviors: `mount`,
/// `useStore`, `View`, `Show`, `createSignal`, `HostProps`. An export whose
/// doc starts `@internal` is the engine's own and has no entry; any other
/// without a doc comment fails, as an undocumented component does.
pub fn runtime(root: &Path) -> Result<Vec<(String, String)>, String> {
    let (entries, missing) = module(root, RUNTIME)?;
    if !missing.is_empty() {
        return Err(format!(
            "{} exports or fields of {} have no doc comment:\n  {}",
            missing.len(),
            RUNTIME.1,
            missing.join("\n  ")
        ));
    }
    Ok(entries)
}

/// The same of `@origingame/engine/playtest`: `runPlaytest`, what it takes and
/// what it gives. A measurement whose name says it all needs no doc.
pub fn playtest(root: &Path) -> Result<Vec<(String, String)>, String> {
    Ok(module(root, PLAYTEST)?.0)
}

/// A module's `(name, body)` entries, and what of it has no doc comment.
type Module = (Vec<(String, String)>, Vec<String>);

fn module(root: &Path, (source, from): (&str, &str)) -> Result<Module, String> {
    let index = std::fs::read_to_string(root.join(source)).map_err(|e| format!("{source}: {e}"))?;
    let dir = source.rsplit_once('/').map_or("", |(dir, _)| dir);
    // The module itself, then each local file it re-exports names from (parsed via `oxc_parser`,
    // supporting multi-line `export { ... } from "./..."` declarations).
    let mut sources: Vec<(String, Option<BTreeSet<String>>)> = vec![(source.into(), None)];
    {
        let alloc = Allocator::default();
        let parsed = Parser::new(&alloc, &index, SourceType::ts()).parse();
        if parsed.diagnostics.has_errors() {
            return Err(format!("{source}: does not parse"));
        }
        for stmt in &parsed.program.body {
            let Statement::ExportFromDeclaration(decl) = stmt else {
                continue;
            };
            let Some(spec) = decl
                .source
                .value
                .as_str()
                .and_then(|s| s.strip_prefix("./"))
            else {
                continue;
            };
            let file = format!("{dir}/{spec}");
            let names: Vec<String> = decl
                .specifiers
                .iter()
                .map(|s| s.local.name().to_string())
                .collect();
            if names.is_empty() {
                continue;
            }
            match sources.iter_mut().find(|(f, _)| *f == file) {
                Some((_, Some(wanted))) => wanted.extend(names),
                _ => sources.push((file, Some(names.into_iter().collect()))),
            }
        }
    }
    let mut out: Vec<(String, String)> = Vec::new();
    let mut missing = Vec::new();
    for (file, wanted) in &sources {
        let src = std::fs::read_to_string(root.join(file)).map_err(|e| format!("{file}: {e}"))?;
        let alloc = Allocator::default();
        let parsed = Parser::new(&alloc, &src, SourceType::ts()).parse();
        if parsed.diagnostics.has_errors() {
            return Err(format!("{file}: does not parse"));
        }
        let comments = &parsed.program.comments[..];
        let import = |name: &str, what: &str| {
            format!("`import {{ {name} }} from \"{from}\"` ({what}, `{file}`).")
        };
        let table = |body: &mut String, name: &str, fs: &[Field], missing: &mut Vec<String>| {
            if fs.is_empty() {
                return;
            }
            let _ = write!(body, "\n| Field | Type | What |\n|---|---|---|\n");
            for f in fs {
                if f.doc.is_empty() {
                    missing.push(format!("{name}.{} ({file})", f.name));
                }
                let _ = writeln!(
                    body,
                    "| `{}{}` | `{}` | {} |",
                    f.name,
                    if f.optional { "?" } else { "" },
                    cell(&f.ty),
                    cell(&f.doc)
                );
            }
        };
        for s in &parsed.program.body {
            let Statement::ExportDeclaration(e) = s else {
                continue;
            };
            let doc = doc_at(comments, &src, e.span.start);
            if doc.starts_with("@internal") {
                continue;
            }
            let mut add = |name: &str, body: String, missing: &mut Vec<String>| {
                if wanted.as_ref().is_some_and(|w| !w.contains(name))
                    || out.iter().any(|(n, _)| n == name)
                {
                    return;
                }
                if doc.is_empty() {
                    missing.push(format!("{name} ({file})"));
                }
                out.push((name.to_string(), format!("{doc}\n\n{body}")));
            };
            match &e.declaration {
                Declaration::FunctionDeclaration(f) => {
                    let Some(id) = f.id.as_ref() else {
                        continue;
                    };
                    let end = f.body.as_ref().map_or(f.span.end, |b| b.span.start);
                    let sig = squash(Span::new(id.span.end, end).source_text(&src));
                    let sig = sig.trim_end_matches(';');
                    let n = id.name.as_str();
                    add(
                        n,
                        format!("{}\n\n```ts\n{n}{sig}\n```\n", import(n, "function")),
                        &mut missing,
                    );
                }
                Declaration::VariableDeclaration(v) => {
                    for d in &v.declarations {
                        let Some(id) = d.id.get_binding_identifier() else {
                            continue;
                        };
                        let Some(Expression::CallExpression(call)) =
                            d.init.as_ref().map(Expression::get_inner_expression)
                        else {
                            continue;
                        };
                        if !matches!(&call.callee, Expression::Identifier(c) if c.name == "host") {
                            continue;
                        }
                        let n = id.name.as_str();
                        let props = call.type_arguments.as_ref().and_then(|t| t.params.first());
                        let mut body = format!(
                            "{}\n\n```tsx\n<{n} class=\"…\">…</{n}>\n```\n\nProps: `{}`. `og api show HostProps` lists what every host element takes.\n",
                            import(n, "host element"),
                            props.map_or("HostProps".into(), |p| cell(&squash(
                                p.span().source_text(&src)
                            ))),
                        );
                        if let Some(TSType::TSIntersectionType(i)) = props {
                            for t in &i.types {
                                if let TSType::TSTypeLiteral(l) = t {
                                    // What a host's own prop does is in its doc; only a field with a doc of its own is tabled.
                                    let own: Vec<Field> = fields(&l.members, comments, &src)
                                        .into_iter()
                                        .filter(|f| !f.doc.is_empty())
                                        .collect();
                                    table(&mut body, n, &own, &mut missing);
                                }
                            }
                        }
                        add(n, body, &mut missing);
                    }
                }
                Declaration::TSInterfaceDeclaration(i) => {
                    let n = i.id.name.as_str();
                    let mut body = format!("{}\n", import(n, "type"));
                    let mut gaps = Vec::new();
                    table(
                        &mut body,
                        n,
                        &fields(&i.body.body, comments, &src),
                        &mut gaps,
                    );
                    if wanted.as_ref().is_none_or(|w| w.contains(n)) {
                        missing.append(&mut gaps);
                    }
                    add(n, body, &mut missing);
                }
                Declaration::TSTypeAliasDeclaration(t) => {
                    let n = t.id.name.as_str();
                    let text = squash(t.span.source_text(&src));
                    add(
                        n,
                        format!(
                            "{}\n\n```ts\n{}\n```\n",
                            import(n, "type"),
                            text.trim_end_matches(';')
                        ),
                        &mut missing,
                    );
                }
                _ => {}
            }
        }
        if let Some(wanted) = wanted {
            // A name the file itself takes from the engine's API has its entry there.
            let passed_on = |name: &str| {
                src.lines().any(|l| {
                    l.starts_with("export ")
                        && l.contains(" from ")
                        && l.split(|c: char| !(c.is_alphanumeric() || c == '_'))
                            .any(|w| w == name)
                })
            };
            for name in wanted {
                if !out.iter().any(|(n, _)| n == name) && !passed_on(name) {
                    return Err(format!(
                        "{source} exports {name} from {file}, which does not declare it"
                    ));
                }
            }
        }
    }
    out.sort();
    Ok((out, missing))
}

//! Install a screen in the project's literal shell registry, never its UI root.
use super::{
    Options, paths,
    transaction::{self, Plan},
};
use oxc_allocator::Allocator;
use oxc_ast::ast::{
    BindingIdentifier, BindingPattern, Declaration, Expression, IdentifierReference,
    ObjectPropertyKind, PropertyKind, Statement, TSPropertySignature,
};
use oxc_ast_visit::Visit;
use oxc_parser::Parser;
use oxc_span::{GetSpan, SourceType};
use std::{collections::BTreeSet, path::Path};

const REGISTRY: &str = "src/shell-routes.tsx";

#[derive(Default)]
struct Names {
    bindings: BTreeSet<String>,
    callbacks: BTreeSet<String>,
}

impl<'a> Visit<'a> for Names {
    fn visit_binding_identifier(&mut self, id: &BindingIdentifier<'a>) {
        self.bindings.insert(id.name.to_string());
    }

    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.bindings.insert(id.name.to_string());
    }

    fn visit_ts_property_signature(&mut self, property: &TSPropertySignature<'a>) {
        if !property.computed
            && let Some(name) = property.key.static_name()
            && matches!(name.as_str(), Some("onBack" | "onCancel"))
        {
            self.callbacks.insert(name.as_str().unwrap().to_owned());
        }
    }
}

impl Names {
    fn fresh(&mut self, base: &str) -> String {
        let mut name = base.to_owned();
        let mut suffix = 1;
        while !self.bindings.insert(name.clone()) {
            name = format!("{base}{suffix}");
            suffix += 1;
        }
        name
    }
}

pub(super) fn install(options: &Options, plan: &mut Plan, name: &str) -> Result<String, String> {
    if name.is_empty()
        || name == "__proto__"
        || !name
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_'))
    {
        return Err("screen route names use letters, digits, - and _ (not __proto__)".into());
    }
    let registry = transaction::text(plan, &options.root, REGISTRY).map_err(|e| {
        format!("og add screen requires the project-owned {REGISTRY} literal shell registry: {e}; no files written")
    })?;
    let allocator = Allocator::default();
    // Read the shell's own reserved values rather than maintaining another
    // list that could diverge from the session's actual navigation states.
    let state = transaction::text(plan, &options.root, "src/shell-state.ts")?;
    let parsed_state = Parser::new(&allocator, &state, SourceType::ts()).parse();
    if parsed_state.diagnostics.has_errors() {
        return Err("src/shell-state.ts: invalid TypeScript; no files written".into());
    }
    let views = parsed_state.program.body.iter().find_map(|s| {
        let Statement::VariableDeclaration(d) = s else {
            return None;
        };
        d.declarations.iter().find_map(|d| {
            let BindingPattern::BindingIdentifier(id) = &d.id else {
                return None;
            };
            (id.name == "builtinViews")
                .then_some(d.init.as_ref())
                .flatten()
        })
    });
    let Some(Expression::ArrayExpression(views)) = views.map(Expression::get_inner_expression)
    else {
        return Err(
            "src/shell-state.ts: expected literal builtinViews for shell routing; no files written"
                .into(),
        );
    };
    for view in &views.elements {
        let Some(Expression::StringLiteral(view)) = view.as_expression() else {
            return Err(
                "src/shell-state.ts: builtinViews must contain literal names; no files written"
                    .into(),
            );
        };
        if view.value == name {
            return Err(format!(
                "screen route {name:?} is a built-in shell state; choose a distinct name"
            ));
        }
    }

    // Ejection may have rewritten imports and renamed the copy. Read the
    // final planned destination, not the original package source.
    let file = format!("src/ui/screens/{name}.tsx");
    let source = transaction::text(plan, &options.root, &file)?;
    let parsed_source = Parser::new(&allocator, &source, SourceType::tsx()).parse();
    if parsed_source.diagnostics.has_errors() {
        return Err(format!("{file}: invalid TSX; no files written"));
    }
    let mut components = Vec::new();
    let mut fixture = false;
    for statement in &parsed_source.program.body {
        let Statement::ExportDeclaration(export) = statement else {
            continue;
        };
        match &export.declaration {
            Declaration::FunctionDeclaration(f) => {
                if let Some(id) = &f.id
                    && id.name.chars().next().is_some_and(char::is_uppercase)
                {
                    components.push((id.name.to_string(), !f.params.items.is_empty()));
                }
            }
            Declaration::VariableDeclaration(d) => {
                for d in &d.declarations {
                    let BindingPattern::BindingIdentifier(id) = &d.id else {
                        continue;
                    };
                    match d.init.as_ref().map(Expression::get_inner_expression) {
                        Some(Expression::ObjectExpression(object)) if id.name == "fixtures" => {
                            fixture = object.properties.iter().any(|p| matches!(p,
                                ObjectPropertyKind::ObjectProperty(p)
                                if !p.computed && p.key.static_name().is_some_and(|key| key == "default")
                                && matches!(p.value.get_inner_expression(), Expression::ObjectExpression(_))));
                        }
                        Some(Expression::ArrowFunctionExpression(f))
                            if id.name.chars().next().is_some_and(char::is_uppercase) =>
                        {
                            components.push((id.name.to_string(), !f.params.items.is_empty()));
                        }
                        _ => {}
                    }
                }
            }
            _ => {}
        }
    }
    let [(component, props)] = components.as_slice() else {
        return Err(format!(
            "{file}: expected one exported component function; no files written"
        ));
    };
    if *props && !fixture {
        return Err(format!(
            "{file}: screen props need an exported literal fixtures.default object for initial routing; no files written"
        ));
    }
    let parsed = Parser::new(&allocator, &registry, SourceType::tsx()).parse();
    if parsed.diagnostics.has_errors() {
        return Err(format!("{REGISTRY}: invalid TSX; no files written"));
    }
    let object = parsed
        .program
        .body
        .iter()
        .find_map(|s| {
            let Statement::ExportDefaultDeclaration(d) = s else {
                return None;
            };
            match d.declaration.as_expression()?.get_inner_expression() {
                Expression::ObjectExpression(object) => Some(object),
                _ => None,
            }
        })
        .ok_or_else(|| {
            format!("{REGISTRY}: default export must be a literal route object; no files written")
        })?;
    let mut keys = BTreeSet::new();
    let mut existing = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(p) = property else {
            return Err(format!(
                "{REGISTRY}: spread routes cannot be edited; no files written"
            ));
        };
        let key = p
            .key
            .static_name()
            .and_then(|key| key.into_cow_str())
            .filter(|_| !p.computed && !p.method && !p.shorthand && p.kind == PropertyKind::Init)
            .ok_or_else(|| {
                format!("{REGISTRY}: routes need static literal properties; no files written")
            })?;
        if !keys.insert(key.to_string()) {
            return Err(format!(
                "{REGISTRY}: duplicate route {key:?}; no files written"
            ));
        }
        if key == name {
            if !options.force {
                return Err(format!(
                    "{REGISTRY}: route {name:?} exists; use --force to replace"
                ));
            }
            existing = Some(p.span);
        }
    }
    let mut names = Names::default();
    names.visit_program(&parsed.program);
    let alias = names.fresh("OgScreen");
    let import = paths::relative(Path::new("src"), Path::new(&file));
    let mut imports = format!("\nimport {{ {component} as {alias}");
    let mut source_names = Names::default();
    source_names.visit_program(&parsed_source.program);
    let render = if *props {
        let fixtures = names.fresh("ogScreenFixtures");
        imports.push_str(&format!(", fixtures as {fixtures}"));
        let spread = format!("{{...({fixtures}.default as Parameters<typeof {alias}>[0])}}");
        if source_names.callbacks.is_empty() {
            format!("() => <{alias} {spread} />")
        } else {
            let world = names.fresh("ogScreenWorld");
            let send = names.fresh("ogScreenSend");
            // Complete this import before adding the two static dependencies.
            imports.push_str(&format!(" }} from {};\n", serde_json::json!(import)));
            imports.push_str(&format!("import {{ useWorld as {world} }} from '@origingame/engine/ui';\nimport {{ sendShell as {send} }} from './shell-state.ts';\n"));
            let callbacks = source_names
                .callbacks
                .iter()
                .map(|key| format!("{key}={{() => {send}(world, 'back')}}"))
                .collect::<Vec<_>>()
                .join(" ");
            format!("() => {{ const world = {world}(); return <{alias} {spread} {callbacks} />; }}")
        }
    } else {
        format!("() => <{alias} />")
    };
    if !*props || source_names.callbacks.is_empty() {
        imports.push_str(&format!(" }} from {};\n", serde_json::json!(import)));
    }
    let property = format!("{}: {render}", serde_json::json!(name));
    let (range, replacement) = if let Some(span) = existing {
        (span.start as usize..span.end as usize, property)
    } else if let Some(last) = object.properties.last() {
        let at = last.span().end as usize;
        // An existing trailing comma now follows the new property. Comments
        // and all bytes outside the parsed insertion remain untouched.
        (at..at, format!(",\n  {property}"))
    } else {
        let at = object.span.start as usize + 1;
        (at..at, format!("\n  {property},\n"))
    };
    let insertion = parsed
        .program
        .body
        .iter()
        .filter_map(|s| match s {
            Statement::ImportDeclaration(d) => Some(d.span.end as usize),
            _ => None,
        })
        .next_back()
        .unwrap_or_else(|| {
            parsed
                .program
                .directives
                .last()
                .map_or(0, |d| d.span.end as usize)
        });
    let mut candidate = registry.clone();
    let mut edits = vec![(range, replacement), (insertion..insertion, imports)];
    edits.sort_by_key(|(range, _)| range.start);
    for (range, replacement) in edits.into_iter().rev() {
        candidate.replace_range(range, &replacement);
    }
    if Parser::new(&allocator, &candidate, SourceType::tsx())
        .parse()
        .diagnostics
        .has_errors()
    {
        return Err(format!(
            "{REGISTRY}: screen routing produced invalid TSX; no files written"
        ));
    }
    transaction::put(
        plan,
        &options.root,
        REGISTRY,
        Some(candidate.into_bytes()),
        true,
    )?;
    Ok(REGISTRY.into())
}

//! `og inspect i18n [--project <dir>] [--json]`: the og.i18n
//! keys a project's dialogues, quests and data tables show, checked against its string
//! tables per locale (og-cook's `strings_extract`).

use og_cook::cook::strings_extract::{Extract, Use};
use std::path::Path;
use std::process::ExitCode;

const USAGE: &str = "usage: og inspect i18n [--project <dir>] [--tables [--builtins | --index]] [--json]; synchronize with og apply (syncStrings); validate with og check";

/// Literal calls to the engine's translation functions, resolved by import
/// identity so aliases work and local/shadowed `t` functions do not count.
fn calls(path: &Path, text: &str) -> Vec<Use> {
    use oxc_ast::{
        AstKind,
        ast::{Expression, ObjectPropertyKind},
    };
    let allocator = oxc_allocator::Allocator::default();
    let Ok(kind) = oxc_span::SourceType::from_path(path) else {
        return Vec::new();
    };
    let parsed = oxc_parser::Parser::new(&allocator, text, kind).parse();
    let semantic = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program)
        .semantic;
    let nodes = semantic.nodes();
    let scoping = semantic.scoping();
    let imported = |expr: &Expression<'_>, member: Option<&str>, module: &str| {
        let Expression::Identifier(id) = expr.get_inner_expression() else {
            return false;
        };
        let Some(symbol) = id
            .reference_id
            .get()
            .and_then(|r| scoping.get_reference(r).symbol_id())
        else {
            return false;
        };
        let decl = scoping.symbol_declaration(symbol);
        let correct = match (member, nodes.kind(decl)) {
            (Some(name), AstKind::ImportSpecifier(s)) => s.imported.name() == name,
            (None, AstKind::ImportNamespaceSpecifier(_)) => true,
            _ => false,
        };
        correct
            && nodes
                .ancestor_kinds(decl)
                .any(|n| matches!(n, AstKind::ImportDeclaration(i) if i.source.value == module))
    };
    let mut out = Vec::new();
    for node in nodes.iter() {
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        let key_index = match call.callee.get_inner_expression() {
            e @ Expression::Identifier(_) if imported(e, Some("t"), "@origingame/engine/ui") => 0,
            Expression::StaticMemberExpression(m) if m.property.name == "t" => {
                if imported(&m.object, None, "@origingame/engine/ui") {
                    0
                } else if imported(&m.object, Some("i18n"), "@origingame/engine") {
                    1
                } else if let Expression::StaticMemberExpression(i) =
                    m.object.get_inner_expression()
                    && i.property.name == "i18n"
                    && (imported(&i.object, None, "@origingame/engine")
                        || imported(&i.object, Some("og"), "@origingame/engine"))
                {
                    1
                } else {
                    continue;
                }
            }
            _ => continue,
        };
        let Some(Expression::StringLiteral(key)) = call
            .arguments
            .get(key_index)
            .and_then(|a| a.as_expression())
            .map(Expression::get_inner_expression)
        else {
            continue;
        };
        let args = match call
            .arguments
            .get(key_index + 1)
            .and_then(|a| a.as_expression())
        {
            None => Some(Vec::new()),
            Some(e) => match e.get_inner_expression() {
                Expression::ObjectExpression(o) => o
                    .properties
                    .iter()
                    .map(|p| match p {
                        ObjectPropertyKind::ObjectProperty(p) => {
                            p.key.static_name().map(|n| n.display().to_string())
                        }
                        _ => None,
                    })
                    .collect(),
                _ => None,
            },
        };
        let line = text[..call.span.start as usize].matches('\n').count() + 1;
        out.push(Use {
            key: key.value.display().to_string(),
            args,
            source: format!("{}:{line}", path.display()),
        });
    }
    out
}

/// Complete project extraction for the static gate, inspection and synchronization.
/// Locale fragments form one table per locale. TS/TSX arguments are checked
/// per call, alongside the cook's dialogue/quest/table key extraction.
pub fn extract(root: &Path) -> Result<Extract, String> {
    use og_cook::cook::{source_index, source_project, strings_extract};
    let mut x = strings_extract::extract(root)?;
    let project = source_project::Project::open(root).map_err(|e| e.to_string())?;
    let index = source_index::Index::open(root, &project).map_err(|e| e.to_string())?;
    let tables = strings_extract::read_tables(root, &project, &index)?;
    for path in source_project::files(root).map_err(|e| e.to_string())? {
        if !path.extension().is_some_and(|e| e == "ts" || e == "tsx")
            || path.to_string_lossy().ends_with(".d.ts")
        {
            continue;
        }
        let text =
            std::fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
        let relative = path.strip_prefix(root).unwrap_or(&path);
        for call in calls(relative, &text) {
            let k = x.keys.entry(call.key.clone()).or_default();
            for arg in call.args.iter().flatten() {
                if !k.args.contains(arg) {
                    k.args.push(arg.clone());
                }
            }
            k.sources.push(call.source.clone());
            x.uses.push(call);
        }
    }
    let locales = project
        .input
        .create
        .as_ref()
        .and_then(|c| c.lang.clone())
        .unwrap_or_default();
    x.check_locales(&tables, locales)?;
    for table in &mut x.tables {
        table.unpassed.sort();
        table.unpassed.dedup();
    }
    Ok(x)
}

fn go(args: &[&str]) -> Result<(), String> {
    if args.contains(&"--tables") {
        let (mut root, mut builtins, mut index_only) = (".", false, false);
        for arg in args {
            match *arg {
                "--tables" => {}
                "--builtins" => builtins = true,
                "--index" => index_only = true,
                "--json" => {}
                p if !p.starts_with('-') => root = p,
                p => return Err(format!("unknown option {p}. {USAGE}")),
            }
        }
        if builtins && index_only {
            return Err(USAGE.into());
        }
        let root = Path::new(root);
        if index_only {
            let project =
                og_cook::cook::source_project::Project::open(root).map_err(|e| e.to_string())?;
            let index = og_cook::cook::source_index::Index::open(root, &project)
                .map_err(|e| e.to_string())?;
            let tables: Vec<_> = index
                .entries
                .values()
                .filter(|entry| entry.factory == "strings")
                .map(|entry| serde_json::json!({"id":entry.id,"path":entry.file}))
                .collect();
            println!("{}", serde_json::json!({"tables":tables}));
            return Ok(());
        }
        let (tables, index) = if builtins {
            let engine =
                crate::project::engine_package(Some(root)).ok_or(crate::project::NO_ENGINE)?;
            let ui = engine.join("src/ui");
            let mut tables = Vec::new();
            for path in og_cook::cook::source_project::files(&ui).map_err(|e| e.to_string())? {
                if !path.to_string_lossy().ends_with(".strings.ts") {
                    continue;
                }
                let file = path
                    .strip_prefix(&ui)
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .replace('\\', "/");
                tables.push((
                    file.clone(),
                    og_cook::cook::strings_extract::read_builtin(&ui, &file)?,
                ));
            }
            (tables, None)
        } else {
            let project =
                og_cook::cook::source_project::Project::open(root).map_err(|e| e.to_string())?;
            let index = og_cook::cook::source_index::Index::open(root, &project)
                .map_err(|e| e.to_string())?;
            (
                og_cook::cook::strings_extract::read_tables(root, &project, &index)?,
                Some(index),
            )
        };
        let tables: Vec<_> = tables.into_iter().map(|(path,t)| {
            let id = index.as_ref().map(|i| i.files[&path].clone()).unwrap_or_else(|| format!("@ui/{path}"));
            let entries: std::collections::BTreeMap<_,_> = t.entries.into_iter().map(|(k,(text,_))| (k,text)).collect();
            serde_json::json!({"id":id,"path":path,"locale":t.locale,"base":t.base,"direction":t.direction.as_str(),"fallback":t.fallback,"fonts":t.fonts,"entries":entries})
        }).collect();
        println!("{}", serde_json::json!({"tables":tables}));
        return Ok(());
    }
    let (mut project, mut json) = (".", false);
    for a in args {
        match *a {
            "--json" => json = true,
            a if !a.starts_with("--") => project = a,
            other => return Err(format!("unknown option `{other}`. {USAGE}")),
        }
    }
    let root = Path::new(project);
    let x = extract(root)?;
    if json {
        let keys: serde_json::Map<String, serde_json::Value> = x
            .keys
            .iter()
            .map(|(k, v)| {
                (
                    k.clone(),
                    serde_json::json!({ "args": v.args, "sources": v.sources }),
                )
            })
            .collect();
        let tables: Vec<serde_json::Value> = x
            .tables
            .iter()
            .map(|t| {
                serde_json::json!({
                    "locale": t.locale, "base": t.base, "path": t.path,
                    "missing": t.missing,
                    "unpassed": t.unpassed.iter().map(|(k, a)| serde_json::json!({ "key": k, "arg": a })).collect::<Vec<_>>(),
                })
            })
            .collect();
        let errors: Vec<serde_json::Value> = x
            .errors
            .iter()
            .map(|(p, e)| serde_json::json!({ "path": p, "error": e }))
            .collect();
        println!(
            "{}",
            serde_json::json!({
                "keys": keys, "stories": x.stories, "tables": tables,
                "uses": x.uses.iter().map(|usage| serde_json::json!({"key":usage.key,"args":usage.args,"source":usage.source})).collect::<Vec<_>>(),
                "errors": errors, "complete": x.complete(),
            })
        );
    } else {
        println!(
            "og inspect i18n: {} key(s) in {} dialogue(s) and quest(s)",
            x.keys.len(),
            x.stories.len()
        );
        for (k, v) in &x.keys {
            let args = if v.args.is_empty() {
                String::new()
            } else {
                format!(" {{{}}}", v.args.join("} {"))
            };
            println!("  {k}{args}  ({})", v.sources.join(", "));
        }
        for (p, e) in &x.errors {
            println!("error: {p}: {e}");
        }
        if x.tables.is_empty() {
            println!(
                "no string table (run `og apply` with `syncStrings` to create content/strings/en.ts)"
            );
        }
        for t in &x.tables {
            let base = if t.base { " (base)" } else { "" };
            if t.missing.is_empty() && t.unpassed.is_empty() {
                println!("{}{base} {}: complete", t.locale, t.path);
                continue;
            }
            println!(
                "{}{base} {}: {} missing, {} argument(s) absent at a use",
                t.locale,
                t.path,
                t.missing.len(),
                t.unpassed.len()
            );
            for k in &t.missing {
                println!("  missing {k}");
            }
            for (k, a) in &t.unpassed {
                println!("  {k} takes {{{a}}}, missing at a known use");
            }
        }
    }
    Ok(())
}

pub fn inspect(args: &[&str]) -> ExitCode {
    match go(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("og inspect i18n: {e}");
            ExitCode::from(2)
        }
    }
}

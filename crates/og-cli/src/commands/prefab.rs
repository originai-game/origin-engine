//! Prefab inspection shares the cook's checked native tree.
use og_cook::cook::prefab::{self, Flattener, Node};
use serde_json::json;
use std::{path::PathBuf, process::ExitCode};

const USAGE: &str =
    "usage: og inspect prefab <prefab> [--scene <id> --instance <name>] [--project <dir>] [--json]";

pub fn inspect(args: &[&str]) -> ExitCode {
    match inspect_prefab(args) {
        Ok(code) => code,
        Err(error) => {
            eprintln!("og: {error}");
            ExitCode::from(2)
        }
    }
}

type ParsedArgs<'a> = (Vec<&'a str>, Vec<(&'a str, &'a str)>);

fn parse_args<'a>(args: &[&'a str], allowed: &[&str]) -> Result<ParsedArgs<'a>, String> {
    let mut pos = Vec::new();
    let mut flags = Vec::new();
    let mut i = 0;
    while i < args.len() {
        let a = args[i];
        if a.starts_with('-') {
            if !allowed.contains(&a) {
                return Err(format!("unknown option `{a}`. {USAGE}"));
            }
            let Some(&v) = args.get(i + 1) else {
                return Err(format!("{a} needs a value. {USAGE}"));
            };
            flags.push((a, v));
            i += 2;
        } else {
            pos.push(a);
            i += 1;
        }
    }
    Ok((pos, flags))
}

fn flag<'a>(flags: &[(&'a str, &'a str)], name: &str) -> Option<&'a str> {
    flags
        .iter()
        .rev()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| *v)
}

/// Flatten every checked scene and prefab, including orphaned overrides.
/// Shared by the static gate and content inspection.
pub fn validate(root: &std::path::Path) -> Result<Vec<String>, String> {
    let all = prefab::documents(root, &Default::default())?;
    let schemas = all
        .values()
        .flat_map(|d| d.records.iter().map(|(n, r)| (n.clone(), r.schema.clone())))
        .collect();
    let mut problems = Vec::new();
    for (id, doc) in &all {
        let mut f = Flattener::new(&all, &schemas);
        let result = if doc.prefab {
            f.prefab(id).map(|_| ())
        } else {
            f.scene(id, doc).map(|_| ())
        };
        if let Err(e) = result {
            problems.push(e.0);
        }
        problems.extend(f.orphans.iter().map(ToString::to_string));
    }
    Ok(problems)
}

/// The flattened tree's current native facts, with tuple-keyed provenance
/// represented as records so no component or field name needs escaping.
fn tree_json(node: &Node) -> serde_json::Value {
    json!({
        "name": node.name,
        "model": node.model,
        "scene": node.subscene,
        "static": node.static_model,
        "components": node.components,
        "children": node.children.iter().map(tree_json).collect::<Vec<_>>(),
        "link": node.link.as_ref().map(|link| json!({
            "prefab": link.prefab, "node": link.node, "instance": link.instance,
        })),
        "file": node.file,
        "line": node.line,
        "origins": node.origins.iter().map(|((component, field), source)| json!({
            "component": component, "field": field, "source": source,
        })).collect::<Vec<_>>(),
        "sites": node.sites,
    })
}

fn print(node: &Node) {
    for (path, n) in node.walk() {
        let depth = if path.is_empty() {
            0
        } else {
            path.matches('/').count() + 1
        };
        let pad = "  ".repeat(depth);
        println!("{pad}entity {:?}", n.name);
        let origin = |c: &str, f: &str| {
            n.origins
                .get(&(c.into(), f.into()))
                .map_or("", String::as_str)
        };
        for (field, value) in [("model", n.model.as_ref()), ("scene", n.subscene.as_ref())] {
            if let Some(value) = value {
                println!("{pad}  {field}: {value:?} // {}", origin(field, ""));
            }
        }
        if let Some(value) = n.static_model {
            println!("{pad}  static: {value} // {}", origin("static", ""));
        }
        for (component, fields) in &n.components {
            println!("{pad}  {component} {{");
            for (field, value) in fields {
                println!("{pad}    {field}: {value} // {}", origin(component, field));
            }
            println!("{pad}  }}");
        }
    }
}

fn inspect_prefab(args: &[&str]) -> Result<ExitCode, String> {
    let as_json = args.contains(&"--json");
    let args: Vec<_> = args.iter().copied().filter(|a| *a != "--json").collect();
    let (pos, flags) = parse_args(&args, &["--project", "--scene", "--instance"])?;
    let root = PathBuf::from(flag(&flags, "--project").unwrap_or("."));
    let [id] = pos[..] else {
        return Err(USAGE.into());
    };
    let all = prefab::documents(&root, &Default::default())?;
    let schemas = all
        .values()
        .flat_map(|d| d.records.iter().map(|(n, r)| (n.clone(), r.schema.clone())))
        .collect();
    let mut f = Flattener::new(&all, &schemas);
    let node = match (flag(&flags, "--scene"), flag(&flags, "--instance")) {
        (Some(scene), Some(instance)) => {
            let doc = all
                .get(scene)
                .filter(|d| !d.prefab)
                .ok_or_else(|| format!("no checked scene {scene}"))?;
            f.scene(scene, doc)
                .map_err(|e| e.0)?
                .iter()
                .flat_map(|r| r.walk())
                .find(|(_, n)| {
                    n.name == instance
                        && n.link
                            .as_ref()
                            .is_some_and(|l| l.node == 0 && l.prefab == id)
                })
                .map(|(_, n)| n.clone())
                .ok_or_else(|| format!("{scene} has no instance {instance:?} of {id}"))?
        }
        (None, None) => f.prefab(id).map_err(|e| e.0)?,
        _ => return Err("--scene and --instance go together".into()),
    };
    if as_json {
        println!(
            "{}",
            json!({
                "prefab": id,
                "scene": flag(&flags, "--scene"),
                "instance": flag(&flags, "--instance"),
                "tree": tree_json(&node),
                "orphans": f.orphans.iter().map(|orphan| json!({
                    "source": orphan.source, "line": orphan.line, "instance": orphan.instance,
                    "node": orphan.node, "field": orphan.field,
                })).collect::<Vec<_>>(),
            })
        );
    } else {
        print(&node);
        for orphan in &f.orphans {
            println!("// warning: {orphan}");
        }
    }
    Ok(ExitCode::SUCCESS)
}

use super::{
    Options, input,
    transaction::{self, Plan},
};
use og_cook::cook::{
    generator::source::{Edit, Source},
    prefab::{self, Flattener},
    source_index, source_project,
};
use serde_json::{Value, json};
use std::{collections::BTreeMap, path::Path};

/// Batch input is a JSON array of {id,path,value} or {id,path,unset:true}.
/// A value of null is an authored null, never an unset operation.
struct Request {
    id: String,
    path: String,
    value: Option<Value>,
}

impl Request {
    fn parse(value: Value) -> Result<Self, String> {
        let object = value.as_object().ok_or("batch edits must be objects")?;
        if object
            .keys()
            .any(|k| !["id", "path", "value", "unset"].contains(&k.as_str()))
        {
            return Err("unknown batch edit field; expected id/path/value/unset".into());
        }
        let id = object
            .get("id")
            .and_then(Value::as_str)
            .ok_or("batch edit needs a string id")?
            .to_owned();
        let path = object
            .get("path")
            .and_then(Value::as_str)
            .ok_or("batch edit needs a string path")?
            .to_owned();
        let unset = match object.get("unset") {
            None => false,
            Some(Value::Bool(v)) => *v,
            _ => return Err("unset must be a boolean".into()),
        };
        let value = match (unset, object.get("value")) {
            (true, None) => None,
            (false, Some(value)) => Some(value.clone()),
            _ => return Err("each batch edit needs exactly one of value or unset:true".into()),
        };
        Ok(Self { id, path, value })
    }
}

pub(super) fn patch(
    plan: &mut Plan,
    root: &Path,
    file: &str,
    path: &str,
    value: Option<Value>,
) -> Result<(), String> {
    let text = transaction::text(plan, root, file)?;
    let source = Source::new(file, &text);
    let candidate = match value {
        Some(value) => {
            let old = source.field(path).map_err(|e| e.to_string())?;
            source
                .patch(
                    &text,
                    &[Edit {
                        path: path.into(),
                        expected: old.value,
                        value,
                    }],
                )
                .map_err(|e| e.to_string())?
        }
        None => source.unset(&text, path).map_err(|e| e.to_string())?,
    };
    transaction::put(plan, root, file, Some(candidate.into_bytes()), true)
}

fn target(root: &Path, project: &source_project::Project, id: &str) -> Result<String, String> {
    if id == "project" {
        return Ok("project.ts".into());
    }
    let index = source_index::Index::open(root, project).map_err(|e| e.to_string())?;
    index
        .entries
        .get(id)
        .map(|e| e.file.clone())
        .ok_or_else(|| format!("unknown content ID {id}"))
}

pub(super) fn pin(options: Options) -> Result<Value, String> {
    options.allow(&["--pin-at", "--pin-area", "--within", "--clear"])?;
    if options.force || options.unset || options.words.len() != 1 {
        return Err("pin requires one scatter ID and no --force/--unset".into());
    }
    if options.flag("--pin-at").is_some() == options.flag("--pin-area").is_some() {
        return Err("give exactly one of --pin-at and --pin-area".into());
    }
    if options.flag("--pin-area").is_some() && options.flag("--within").is_some() {
        return Err("--within only applies to --pin-at".into());
    }
    let id = &options.words[0];
    let project = source_project::Project::open(&options.root).map_err(|e| e.to_string())?;
    let file = target(&options.root, &project, id)?;
    let mut plan = Plan::new();
    // Record the source before evaluating placements so concurrent edits of
    // this declaration cannot silently pin a different generation.
    let text = transaction::text(&plan, &options.root, &file)?;
    transaction::put(
        &mut plan,
        &options.root,
        &file,
        Some(text.as_bytes().to_vec()),
        true,
    )?;
    let edit = crate::gen_preview::pin_edit(
        &options.root,
        id,
        options.flag("--pin-at"),
        options.flag("--pin-area"),
        options.flag("--within"),
        options.flag("--clear"),
    )?;
    let source = Source::new(&file, &text);
    let (path, value) = match source.field("/edits").map_err(|e| e.to_string())?.value {
        Some(Value::Array(edits)) => (format!("/edits/{}", edits.len()), edit),
        Some(_) => return Err(format!("{file}: edits is not a literal list")),
        None => ("/edits".into(), json!([edit])),
    };
    patch(&mut plan, &options.root, &file, &path, Some(value))?;
    let files = transaction::commit(&options.root, &plan)?;
    Ok(json!({"ok":true,"kind":"set","ids":[id],"files":files,"wired":[],"cooked":true}))
}

pub(super) fn execute(options: Options) -> Result<Value, String> {
    options.allow(&["--batch"])?;
    if options.force {
        return Err("set does not take --force".into());
    }
    let project = source_project::Project::open(&options.root).map_err(|e| e.to_string())?;
    let mut plan = Plan::new();
    let mut ids = Vec::new();
    if let Some(batch) = options.flag("--batch") {
        if !options.words.is_empty() || options.unset {
            return Err("--batch cannot be combined with positional edits or --unset".into());
        }
        let requests: Vec<Value> = serde_json::from_str(&input(batch)?).map_err(|e| {
            format!(
                "batch must be a JSON array of {{id,path,value}} or {{id,path,unset:true}}: {e}"
            )
        })?;
        if requests.is_empty() {
            return Err("batch must contain at least one edit".into());
        }
        for request in requests {
            let request = Request::parse(request)?;
            let file = target(&options.root, &project, &request.id)?;
            patch(
                &mut plan,
                &options.root,
                &file,
                &request.path,
                request.value,
            )?;
            ids.push(request.id);
        }
    } else {
        let args: Vec<_> = options.words.iter().map(String::as_str).collect();
        let (id, file, path, value) = match (options.unset, args.as_slice()) {
            (false, [id, pointer, value]) => (*id, target(&options.root, &project, id)?, pointer.to_string(), Some(serde_json::from_str(value).map_err(|e| format!("new value must be JSON: {e}"))?)),
            (true, [id, pointer]) => (*id, target(&options.root, &project, id)?, pointer.to_string(), None),
            (unset, args) if args.len() == if unset { 4 } else { 5 } => {
                let (id, entity, component, field) = (args[0], args[1], args[2], args[3]);
                let documents = prefab::documents(&options.root, &BTreeMap::new())?;
                let doc = documents.get(id).ok_or("expected a scene or prefab ID; generated entities must be edited at their generator")?;
                let schemas = doc.records.iter().map(|(n, r)| (n.clone(), r.schema.clone())).collect();
                let mut flat = Flattener::new(&documents, &schemas);
                let nodes = if doc.prefab { vec![flat.prefab(id).map_err(|e| e.0)?] } else { flat.scene(id, doc).map_err(|e| e.0)? };
                let matches: Vec<_> = nodes.iter().flat_map(|n| n.walk().into_iter().map(move |(p, child)| (if p.is_empty() { n.name.clone() } else { format!("{}/{p}", n.name) }, child))).filter(|(path, n)| n.name == entity || path == entity).collect();
                let [(_, node)] = matches.as_slice() else { return Err(format!("entity {entity:?} is missing or ambiguous; give its root/child path")); };
                let site = node.sites.get(&format!("{component}.{field}")).ok_or("field is generated, not source-bound; edit its generator")?;
                let value = if unset { None } else { Some(serde_json::from_str(args[4]).map_err(|e| format!("new value must be JSON: {e}"))?) };
                (id, site.file.clone(), site.path.clone(), value)
            }
            _ => return Err("use og set <id|project> <pointer> <json>, <scene> <entity> <component> <field> <json>, --unset without a value, or --batch file|-".into()),
        };
        let current = transaction::text(&plan, &options.root, &file)?;
        let source = Source::new(&file, &current);
        if let Err(diagnostic) = source.field(&path) {
            return Ok(
                json!({"ok":false,"code":diagnostic.code,"error":diagnostic.to_string(),"file":diagnostic.file,"line":diagnostic.location.line,"column":diagnostic.location.column,"path":diagnostic.path}),
            );
        }
        patch(&mut plan, &options.root, &file, &path, value)?;
        ids.push(id.into());
    }
    let files = transaction::commit(&options.root, &plan)?;
    ids.sort();
    ids.dedup();
    Ok(json!({"ok":true,"kind":"set","ids":ids,"files":files,"wired":[],"cooked":true}))
}

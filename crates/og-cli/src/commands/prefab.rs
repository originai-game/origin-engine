//! Prefab inspection shares the cook's checked native tree.
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_cook::cook::prefab::{self, Flattener, Node};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fmt::Write as _;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectPrefabReq {
    /// Prefab content ID to flatten and inspect.
    pub id: String,
    /// Optional scene content ID containing an instance of the prefab.
    #[serde(default)]
    pub scene: Option<String>,
    /// Instance name inside `scene` (must be paired with `scene`).
    #[serde(default)]
    pub instance: Option<String>,
}

pub struct InspectPrefabAction;

impl Action for InspectPrefabAction {
    type Req = InspectPrefabReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.prefab";
    const CLI_PATH: &'static str = "inspect prefab";
    const SUMMARY: &'static str = "Read a flattened prefab and value provenance";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "id",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: InspectPrefabReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let root = ctx.require_root()?;
        let all = prefab::documents(root, &Default::default())
            .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
        let schemas = all
            .values()
            .flat_map(|d| d.records.iter().map(|(n, r)| (n.clone(), r.schema.clone())))
            .collect();
        let mut f = Flattener::new(&all, &schemas);
        let node = match (req.scene.as_deref(), req.instance.as_deref()) {
            (Some(scene), Some(instance)) => {
                let doc = all.get(scene).filter(|d| !d.prefab).ok_or_else(|| {
                    OgCliError::new("CLI_NOT_FOUND", format!("no checked scene {scene}"))
                })?;
                f.scene(scene, doc)
                    .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e.0))?
                    .iter()
                    .flat_map(|r| r.walk())
                    .find(|(_, n)| {
                        n.name == instance
                            && n.link
                                .as_ref()
                                .is_some_and(|l| l.node == 0 && l.prefab == req.id)
                    })
                    .map(|(_, n)| n.clone())
                    .ok_or_else(|| {
                        OgCliError::new(
                            "CLI_NOT_FOUND",
                            format!("{scene} has no instance {instance:?} of {}", req.id),
                        )
                    })?
            }
            (None, None) => f
                .prefab(&req.id)
                .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e.0))?,
            _ => {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "--scene and --instance go together",
                ));
            }
        };
        let data = json!({
            "ok": true,
            "prefab": req.id,
            "scene": req.scene,
            "instance": req.instance,
            "tree": tree_json(&node),
            "orphans": f.orphans.iter().map(|orphan| json!({
                "source": orphan.source, "line": orphan.line, "instance": orphan.instance,
                "node": orphan.node, "field": orphan.field,
            })).collect::<Vec<_>>(),
        });
        let mut human = format_tree(&node);
        for orphan in &f.orphans {
            let _ = writeln!(human, "// warning: {orphan}");
        }
        Ok(ActionOutput::new(data).with_human(human))
    }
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
fn tree_json(node: &Node) -> Value {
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

fn format_tree(node: &Node) -> String {
    let mut out = String::new();
    for (path, n) in node.walk() {
        let depth = if path.is_empty() {
            0
        } else {
            path.matches('/').count() + 1
        };
        let pad = "  ".repeat(depth);
        let _ = writeln!(out, "{pad}entity {:?}", n.name);
        let origin = |c: &str, f: &str| {
            n.origins
                .get(&(c.into(), f.into()))
                .map_or("", String::as_str)
        };
        for (field, value) in [("model", n.model.as_ref()), ("scene", n.subscene.as_ref())] {
            if let Some(value) = value {
                let _ = writeln!(out, "{pad}  {field}: {value:?} // {}", origin(field, ""));
            }
        }
        if let Some(value) = n.static_model {
            let _ = writeln!(out, "{pad}  static: {value} // {}", origin("static", ""));
        }
        for (component, fields) in &n.components {
            let _ = writeln!(out, "{pad}  {component} {{");
            for (field, value) in fields {
                let _ = writeln!(
                    out,
                    "{pad}    {field}: {value} // {}",
                    origin(component, field)
                );
            }
            let _ = writeln!(out, "{pad}  }}");
        }
    }
    out
}

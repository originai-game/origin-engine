//! Asset queries (`og inspect assets`).
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_cook::cook::assets::Index;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::fmt::Write as _;
use std::path::Path;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectAssetsReq {
    /// Optional substring filter over asset IDs and source paths.
    #[serde(default)]
    pub query: Option<String>,
    /// Filter by asset kind or factory.
    #[serde(default)]
    pub kind: Option<String>,
    /// Filter by streaming/delivery group.
    #[serde(default)]
    pub group: Option<String>,
    /// Show only unreachable/unused assets.
    #[serde(default)]
    pub unused: bool,
    /// Include outgoing asset references.
    #[serde(default)]
    pub refs: bool,
    /// Include incoming referrers.
    #[serde(default)]
    pub by: bool,
    /// Report exact or perceptually near duplicate assets.
    #[serde(default)]
    pub dupes: bool,
    /// Hamming distance threshold (0..=64) for perceptual near-duplicates (requires `dupes`).
    #[serde(default)]
    pub near: Option<u32>,
    /// Read declarations only without cooking.
    #[serde(default)]
    pub no_cook: bool,
}

pub struct InspectAssetsAction;

impl Action for InspectAssetsAction {
    type Req = InspectAssetsReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.assets";
    const CLI_PATH: &'static str = "inspect assets";
    const SUMMARY: &'static str = "Query declarations or cooked assets and their references";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "query",
        required: false,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: InspectAssetsReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        if let Some(n) = req.near {
            if n > 64 {
                return Err(OgCliError::new("CLI_INVALID_ARGS", "--near must be 0..64"));
            }
            if !req.dupes {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "--near requires --dupes",
                ));
            }
        }
        let root = ctx.require_root()?;
        if req.no_cook {
            if req.dupes || req.near.is_some() || req.group.is_some() {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "--no-cook reads declarations only; duplicates and delivery groups require cooked facts",
                ));
            }
            let (data, human) = declarations(
                root,
                req.kind.as_deref(),
                req.query.as_deref(),
                req.unused,
                req.refs,
                req.by,
            )
            .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
            return Ok(ActionOutput::new(data).with_human(human));
        }

        crate::cook::cook(root, 0, false).map_err(|e| OgCliError::new("CLI_COOK_ERROR", e))?;
        let index = Index::read(root).map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
        let reachable = index.reachable();
        let text = req.query.as_deref().map(str::to_lowercase);
        let rows: Vec<_> = index
            .assets
            .iter()
            .filter(|a| {
                req.kind.as_deref().is_none_or(|k| a.kind == k)
                    && req
                        .group
                        .as_deref()
                        .is_none_or(|g| a.group.as_deref() == Some(g))
                    && (!req.unused || !reachable.contains(&a.id))
                    && text.as_ref().is_none_or(|t| {
                        a.id.to_lowercase().contains(t) || a.source.to_lowercase().contains(t)
                    })
            })
            .collect();
        let mut duplicates = Vec::new();
        if req.dupes {
            for (i, a) in rows.iter().enumerate() {
                for b in &rows[i + 1..] {
                    let distance = if a.file == b.file {
                        Some(0)
                    } else if a.kind == b.kind {
                        a.perceptual
                            .zip(b.perceptual)
                            .map(|(x, y)| (x ^ y).count_ones())
                    } else {
                        None
                    };
                    if a.file == b.file
                        || req.near.is_some_and(|n| distance.is_some_and(|d| d <= n))
                    {
                        duplicates.push(json!({"left": a.id, "right": b.id, "exact": a.file == b.file, "distance": distance}));
                    }
                }
            }
        }
        let assets: Vec<_> = rows
            .iter()
            .map(|a| {
                let mut value = json!(a);
                value["unused"] = json!(!reachable.contains(&a.id));
                value["perceptual"] = json!(a.perceptual.map(|h| format!("{h:016x}")));
                if !req.refs {
                    value.as_object_mut().expect("asset object").remove("refs");
                }
                if req.by {
                    value["by"] = json!(index.referenced_by(&a.id));
                }
                value
            })
            .collect();
        let data = json!({
            "ok": true,
            "assets": assets,
            "duplicates": duplicates,
            "computed": index.computed,
        });
        let mut human = String::new();
        if req.dupes {
            for pair in &duplicates {
                let _ = writeln!(
                    human,
                    "{}\t{}\t{}\tdistance {}",
                    pair["left"].as_str().unwrap(),
                    pair["right"].as_str().unwrap(),
                    if pair["exact"] == true {
                        "identical"
                    } else {
                        "near"
                    },
                    pair["distance"]
                );
            }
        } else {
            for a in &rows {
                let _ = writeln!(
                    human,
                    "{}\t{}\t{} bytes\t{}{}{}",
                    a.id,
                    a.kind,
                    a.bytes,
                    a.group.as_deref().unwrap_or("boot"),
                    a.provenance
                        .as_ref()
                        .map_or(String::new(), |p| format!("\t{}", p.licence)),
                    if reachable.contains(&a.id) {
                        ""
                    } else {
                        "\tunused"
                    }
                );
                if req.refs {
                    for id in &a.refs {
                        let _ = writeln!(human, "  -> {id}");
                    }
                }
                if req.by {
                    for id in index.referenced_by(&a.id) {
                        let _ = writeln!(human, "  <- {id}");
                    }
                }
            }
        }
        if !ctx.json {
            for c in &index.computed {
                eprintln!(
                    "{}:{}: {}; retaining {}",
                    c.source,
                    c.line,
                    c.reason,
                    if c.prefix.is_empty() {
                        "all assets".into()
                    } else {
                        format!("prefix {:?}", c.prefix)
                    }
                );
            }
        }
        Ok(ActionOutput::new(data).with_human(human))
    }
}

fn declarations(
    root: &Path,
    kind: Option<&str>,
    query: Option<&str>,
    unused: bool,
    refs: bool,
    by: bool,
) -> Result<(Value, String), String> {
    use og_cook::cook::{source_index, source_project, ts_refs};
    use std::collections::{BTreeMap, BTreeSet};
    let project = source_project::Project::open(root).map_err(|e| e.to_string())?;
    let index = source_index::Index::open(root, &project).map_err(|e| e.to_string())?;
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut roots = BTreeSet::new();
    for path in source_project::files(root)
        .map_err(|e| e.to_string())?
        .into_iter()
        .filter(|p| p.extension().is_some_and(|e| e == "ts" || e == "tsx"))
    {
        let file = path
            .strip_prefix(root)
            .map_err(|e| e.to_string())?
            .to_string_lossy()
            .replace('\\', "/");
        let owner = index
            .files
            .get(&file)
            .cloned()
            .unwrap_or_else(|| file.clone());
        let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
        for reference in ts_refs::parse(&path, &text)?.literals {
            let id = reference.value.split('#').next().unwrap_or("");
            if index.entries.contains_key(id) {
                edges
                    .entry(owner.clone())
                    .or_default()
                    .insert(id.to_owned());
                if !index.entries.contains_key(&owner) {
                    roots.insert(id.to_owned());
                }
            }
        }
    }
    let mut reachable = roots;
    loop {
        let before = reachable.len();
        for id in reachable.clone() {
            if let Some(deps) = edges.get(&id) {
                reachable.extend(deps.iter().cloned());
            }
        }
        if before == reachable.len() {
            break;
        }
    }
    let assets: Vec<Value> = index
        .entries
        .values()
        .filter(|e| {
            kind.is_none_or(|k| e.kind == k || e.factory == k)
                && query.is_none_or(|q| e.id.contains(q) || e.file.contains(q))
                && (!unused || !reachable.contains(&e.id))
        })
        .map(|e| {
            let mut value = json!({"id":e.id,"source":e.file,"kind":e.kind,"factory":e.factory,"unused":!reachable.contains(&e.id)});
            if refs {
                value["refs"] = json!(edges.get(&e.id).cloned().unwrap_or_default());
            }
            if by {
                value["by"] = json!(
                    edges
                        .iter()
                        .filter(|(_, v)| v.contains(&e.id))
                        .map(|(k, _)| k)
                        .collect::<Vec<_>>()
                );
            }
            value
        })
        .collect();
    let mut human = String::new();
    for e in &assets {
        let _ = writeln!(
            human,
            "{}\t{}\t{}",
            e["id"].as_str().unwrap_or(""),
            e["kind"].as_str().unwrap_or(""),
            e["source"].as_str().unwrap_or("")
        );
    }
    let data = json!({
        "ok": true,
        "assets": assets,
        "cooked": false,
        "references": "static literals",
    });
    Ok((data, human))
}

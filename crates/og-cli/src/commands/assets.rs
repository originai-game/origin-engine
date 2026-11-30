//! Asset queries and source moves.
use og_cook::cook::assets::Index;
use serde_json::json;
use std::path::PathBuf;
use std::process::ExitCode;

pub fn run(args: &[&str]) -> ExitCode {
    match query(args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("og inspect assets: {e}");
            ExitCode::from(2)
        }
    }
}

fn query(args: &[&str]) -> Result<(), String> {
    let mut root = PathBuf::from(".");
    let (mut kind, mut group, mut text) = (None, None, None);
    let (mut unused, mut refs, mut by, mut dupes, mut json_output) =
        (false, false, false, false, false);
    let mut near = None;
    let mut no_cook = false;
    let mut args = args.iter().copied();
    while let Some(arg) = args.next() {
        match arg {
            "--project" => root = PathBuf::from(args.next().ok_or("--project needs a directory")?),
            "--kind" => kind = Some(args.next().ok_or("--kind needs an asset kind")?),
            "--group" => group = Some(args.next().ok_or("--group needs a streaming group")?),
            "--unused" => unused = true,
            "--refs" => refs = true,
            "--by" => by = true,
            "--dupes" => dupes = true,
            "--json" => json_output = true,
            "--no-cook" => no_cook = true,
            "--near" => {
                let value: u32 = args
                    .next()
                    .ok_or("--near needs a Hamming distance (0..64)")?
                    .parse()
                    .map_err(|_| "--near needs a Hamming distance (0..64)")?;
                if value > 64 {
                    return Err("--near must be 0..64".into());
                }
                near = Some(value);
            }
            flag if flag.starts_with('-') => return Err(format!("unknown option {flag}")),
            value => {
                if text.replace(value).is_some() {
                    return Err("supply one search text".into());
                }
            }
        }
    }
    if near.is_some() && !dupes {
        return Err("--near requires --dupes".into());
    }
    if no_cook {
        if dupes || near.is_some() || group.is_some() {
            return Err("--no-cook reads declarations only; duplicates and delivery groups require cooked facts".into());
        }
        return declarations(&root, kind, text, unused, refs, by, json_output);
    }
    crate::cook::cook(&root, 0, false)?;
    let index = Index::read(&root)?;
    let reachable = index.reachable();
    let text = text.map(str::to_lowercase);
    let rows: Vec<_> = index
        .assets
        .iter()
        .filter(|a| {
            kind.is_none_or(|k| a.kind == k)
                && group.is_none_or(|g| a.group.as_deref() == Some(g))
                && (!unused || !reachable.contains(&a.id))
                && text.as_ref().is_none_or(|t| {
                    a.id.to_lowercase().contains(t) || a.source.to_lowercase().contains(t)
                })
        })
        .collect();
    let mut duplicates = Vec::new();
    if dupes {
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
                if a.file == b.file || near.is_some_and(|n| distance.is_some_and(|d| d <= n)) {
                    duplicates.push(json!({"left": a.id, "right": b.id, "exact": a.file == b.file, "distance": distance}));
                }
            }
        }
    }
    if json_output {
        let assets: Vec<_> = rows
            .iter()
            .map(|a| {
                let mut value = json!(a);
                value["unused"] = json!(!reachable.contains(&a.id));
                value["perceptual"] = json!(a.perceptual.map(|h| format!("{h:016x}")));
                if !refs {
                    value.as_object_mut().expect("asset object").remove("refs");
                }
                if by {
                    value["by"] = json!(index.referenced_by(&a.id));
                }
                value
            })
            .collect();
        println!(
            "{}",
            json!({"assets": assets, "duplicates": duplicates, "computed": index.computed})
        );
    } else {
        if dupes {
            for pair in duplicates {
                println!(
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
            for a in rows {
                println!(
                    "{}\t{}\t{} bytes\t{}{}",
                    a.id,
                    a.kind,
                    a.bytes,
                    a.group.as_deref().unwrap_or("boot"),
                    if reachable.contains(&a.id) {
                        ""
                    } else {
                        "\tunused"
                    }
                );
                if refs {
                    for id in &a.refs {
                        println!("  -> {id}");
                    }
                }
                if by {
                    for id in index.referenced_by(&a.id) {
                        println!("  <- {id}");
                    }
                }
            }
        }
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
    Ok(())
}

fn declarations(
    root: &std::path::Path,
    kind: Option<&str>,
    query: Option<&str>,
    unused: bool,
    refs: bool,
    by: bool,
    as_json: bool,
) -> Result<(), String> {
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
    let assets=index.entries.values().filter(|e|kind.is_none_or(|k|e.kind==k||e.factory==k) && query.is_none_or(|q|e.id.contains(q)||e.file.contains(q)) && (!unused||!reachable.contains(&e.id))).map(|e| {
        let mut value=json!({"id":e.id,"source":e.file,"kind":e.kind,"factory":e.factory,"unused":!reachable.contains(&e.id)});
        if refs {value["refs"]=json!(edges.get(&e.id).cloned().unwrap_or_default());}
        if by {value["by"]=json!(edges.iter().filter(|(_,v)|v.contains(&e.id)).map(|(k,_)|k).collect::<Vec<_>>());}
        value
    }).collect::<Vec<_>>();
    if as_json {
        println!(
            "{}",
            json!({"assets":assets,"cooked":false,"references":"static literals"})
        );
    } else {
        for e in assets {
            println!(
                "{}\t{}\t{}",
                e["id"].as_str().unwrap_or(""),
                e["kind"].as_str().unwrap_or(""),
                e["source"].as_str().unwrap_or("")
            );
        }
    }
    Ok(())
}

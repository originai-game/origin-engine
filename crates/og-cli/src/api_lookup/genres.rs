//! One page per creation genre: what its games usually need, with the API
//! entries that answer each need and the UI components its screens show.
//! The knowledge package owns the table (`genreGuides`); a name it lists
//! that the reference does not hold fails generation, so a page never
//! points at nothing.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use og_idl::search::{Entry, first_sentence};
use serde_json::Value;

/// Every genre's label, views and guide, as the knowledge package states them.
fn guides(root: &Path) -> Result<Vec<Value>, String> {
    let script = root
        .join("packages/knowledge/scripts/creation.ts")
        .canonicalize()
        .map_err(|e| format!("genre catalogue: {e}"))?;
    let output = std::process::Command::new("bun")
        .args(["--eval", "const { genreGuides } = await import(process.argv[1]); console.log(JSON.stringify(genreGuides()));"])
        .arg(crate::project::typescript_path(&script))
        .output()
        .map_err(|e| format!("genre catalogue: {}: {e}", crate::project::NO_BUN))?;
    if !output.status.success() {
        return Err(format!(
            "genre catalogue: {}",
            String::from_utf8_lossy(&output.stderr)
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|e| format!("genre catalogue: {e}"))
}

/// A UI component's group: the folder of the engine's components it is in.
fn group(body: &str) -> Option<&str> {
    body.split_once("(kit `")
        .and_then(|(_, s)| s.split_once('`'))
        .map(|(group, _)| group)
}

fn summary(body: &str) -> String {
    first_sentence(body.lines().find(|l| !l.trim().is_empty()).unwrap_or(""))
}

/// The entries a guide may name, each with its kind and first sentence. An
/// IDL name several entries share (a record and its column) is its most
/// general entry; members and columns are never named.
fn known(
    idl: &[Entry],
    files: &[(String, String)],
    components: &[(String, String)],
    behaviors: &[(String, String)],
    runtime: &[(String, String)],
) -> BTreeMap<String, (String, String)> {
    const ORDER: [&str; 6] = ["module", "record", "fn", "value", "type", "const"];
    let mut ranked: BTreeMap<String, (usize, String, String)> = BTreeMap::new();
    for entry in idl {
        let Some(rank) = ORDER.iter().position(|k| *k == entry.kind) else {
            continue;
        };
        if ranked.get(&entry.name).is_none_or(|(r, ..)| rank < *r) {
            let kind = if entry.name.starts_with("og.systems.") {
                "system".to_string()
            } else {
                entry.kind.clone()
            };
            ranked.insert(entry.name.clone(), (rank, kind, entry.summary.clone()));
        }
    }
    let mut out: BTreeMap<String, (String, String)> = ranked
        .into_iter()
        .map(|(name, (_, kind, summary))| (name, (kind, summary)))
        .collect();
    for (name, body) in files {
        out.insert(format!("file:{name}"), ("file".into(), summary(body)));
    }
    for (name, body) in behaviors {
        out.insert(name.clone(), ("behavior".into(), summary(body)));
    }
    for (name, body) in runtime {
        out.insert(name.clone(), ("ui".into(), summary(body)));
    }
    for (name, body) in components {
        let kind = match group(body) {
            Some("controls") => "control",
            _ => "component",
        };
        out.insert(name.clone(), (kind.into(), summary(body)));
    }
    out
}

fn strings<'a>(value: &'a Value, what: &str) -> Result<Vec<&'a str>, String> {
    value
        .as_array()
        .ok_or(format!("genre catalogue: {what} is not a list"))?
        .iter()
        .map(|v| {
            v.as_str()
                .ok_or(format!("genre catalogue: {what} holds a non-string"))
        })
        .collect()
}

/// The genre entries, in creation order.
pub fn entries(
    root: &Path,
    idl: &[Entry],
    files: &[(String, String)],
    components: &[(String, String)],
    behaviors: &[(String, String)],
    runtime: &[(String, String)],
) -> Result<Vec<Entry>, String> {
    let guides = guides(root)?;
    let known = known(idl, files, components, behaviors, runtime);
    let mut groups = BTreeMap::new();
    for (_, body) in components {
        if let Some(group) = group(body) {
            *groups.entry(group).or_insert(0) += 1;
        }
    }
    let every = groups
        .iter()
        .map(|(group, count)| format!("`{group}` ({count})"))
        .collect::<Vec<_>>()
        .join(", ");
    let mut out = Vec::new();
    for guide in &guides {
        let field = |key: &str| {
            guide[key]
                .as_str()
                .ok_or(format!("genre catalogue: a genre has no {key}"))
        };
        let id = field("id")?;
        let mut body = format!("{}: {}\n\n", field("label")?, field("description")?);
        let views = strings(&guide["views"], "views")?;
        if views.is_empty() {
            body.push_str("It has no view of its own: its segments frame themselves.\n\n");
        } else {
            let _ = writeln!(
                body,
                "Views, preferred first: {}.\n",
                views
                    .iter()
                    .map(|v| format!("`{v}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
        body.push_str("`og create` connects menus and a pause action in the HUD. In `src/ui.tsx`, give `mountUi` what stays on screen by its place in `Hud` (`topStart`, `bottom`) and what the player does as its `actions`: sockets with keys, or buttons under the thumbs on touch. The game chooses its rules and components. `og api show <name>` prints an entry in full.\n");
        let needs = guide["needs"]
            .as_array()
            .filter(|needs| !needs.is_empty())
            .ok_or(format!("genre catalogue: genre {id} has no guide"))?;
        for need in needs {
            let what = need["need"]
                .as_str()
                .ok_or(format!("genre catalogue: a need of {id} has no text"))?;
            let _ = write!(body, "\n**{what}**\n\n");
            for name in strings(&need["use"], "use")? {
                let (kind, summary) = known.get(name).ok_or(format!(
                    "genre catalogue: {id} names `{name}`, which the API reference does not hold"
                ))?;
                let _ = writeln!(body, "- `{name}` ({kind}) — {summary}");
            }
        }
        body.push_str(
            "\n**UI components**\n\nWhat its screens usually show. A control brings behaviour, not a look: its look is the game's skin (`og api show Skin`). Each is imported directly from `import { Name } from \"@origingame/engine/ui/controls\"` or authored in `src/ui/`.\n\n",
        );
        for name in strings(&guide["ui"], "ui")? {
            if let Some((kind, summary)) = known
                .get(name)
                .filter(|(kind, _)| matches!(kind.as_str(), "component" | "control"))
            {
                let _ = writeln!(body, "- `{name}` ({kind}) — {summary}");
            } else {
                return Err(format!(
                    "genre catalogue: {id} names the UI component `{name}`, which the engine does not have"
                ));
            }
        }
        let _ = write!(
            body,
            "\nEvery built-in component, by what it is for: {every}. `og api list --kind control` lists the controls, `og api list --kind component` the layout and screen pieces beside them and `og api list --kind behavior` what a component of the game's own is built from.\n"
        );
        out.push(super::catalogue::entry("genre", id, &body));
    }
    Ok(out)
}

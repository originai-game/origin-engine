//! One page per creation genre: what its games usually need, with the API
//! entries that answer each need and the UI components its screens show.
//! The knowledge package owns the table (`genreGuides`); a name it lists
//! that the reference does not hold fails generation, so a page never
//! points at nothing.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use og_idl::search::Entry;
use serde_json::Value;

/// Every genre's label, views and guide, and every thing a scene may show, as
/// the knowledge package states them.
fn guides(root: &Path) -> Result<Value, String> {
    let script = root
        .join("packages/knowledge/scripts")
        .canonicalize()
        .map_err(|e| format!("genre catalogue: {e}"))?;
    let output = std::process::Command::new("bun")
        .args(["--eval", "const at = process.argv[1]; const { genreGuides } = await import(`${at}/creation.ts`); const { SCENE_2D, SCENE_3D, SCENE_STYLISED } = await import(`${at}/scene.ts`); console.log(JSON.stringify({ guides: genreGuides(), scene: [...SCENE_2D, ...SCENE_3D, ...SCENE_STYLISED].flatMap((p) => Object.values(p.things)) }));"])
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

/// The entries a guide may name, each with its kind. An
/// IDL name several entries share (a record and its column) is its most
/// general entry; members and columns are never named.
fn known(
    idl: &[Entry],
    files: &[(String, String)],
    components: &[(String, String)],
    behaviors: &[(String, String)],
    runtime: &[(String, String)],
) -> BTreeMap<String, String> {
    const ORDER: [&str; 6] = ["module", "record", "fn", "value", "type", "const"];
    let mut ranked: BTreeMap<String, (usize, String)> = BTreeMap::new();
    for entry in idl {
        let Some(rank) = ORDER.iter().position(|k| *k == entry.kind) else {
            continue;
        };
        if ranked.get(&entry.name).is_none_or(|(r, _)| rank < *r) {
            let kind = if entry.name.starts_with("og.systems.") {
                "system".to_string()
            } else {
                entry.kind.clone()
            };
            ranked.insert(entry.name.clone(), (rank, kind));
        }
    }
    let mut out: BTreeMap<String, String> = ranked
        .into_iter()
        .map(|(name, (_, kind))| (name, kind))
        .collect();
    for (name, _) in files {
        out.insert(format!("file:{name}"), "file".into());
    }
    for (name, _) in behaviors {
        out.insert(name.clone(), "behavior".into());
    }
    for (name, _) in runtime {
        out.insert(name.clone(), "ui".into());
    }
    for (name, body) in components {
        let kind = match group(body) {
            Some("controls") => "control",
            _ => "component",
        };
        out.insert(name.clone(), kind.into());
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

/// One thing and the entries that answer it.
fn line(body: &mut String, what: &str, names: &[&str]) {
    let names: Vec<_> = names.iter().map(|name| format!("`{name}`")).collect();
    let _ = writeln!(body, "- {what}\n  {}", names.join(", "));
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
    let list = |key: &str| {
        guides[key]
            .as_array()
            .ok_or(format!("genre catalogue: it has no {key}"))
    };
    let known = known(idl, files, components, behaviors, runtime);
    // `og brief scene` prints these: a name the reference does not hold helps nobody.
    for thing in list("scene")? {
        for name in strings(&thing["use"], "use")? {
            // A field of a record: `og.PostEffects/ssr`.
            let field = (name.strip_prefix("og.")).and_then(|_| name.split_once('/'));
            let held = match field {
                Some((record, field)) => idl.iter().any(|entry| {
                    entry.name == record && super::brief::part(&entry.body, record, field).is_some()
                }),
                None => known.contains_key(name),
            };
            if !held {
                return Err(format!(
                    "scene.ts names `{name}`, which the API reference does not hold"
                ));
            }
        }
    }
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
    for guide in list("guides")? {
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
        body.push_str("`og create` makes a world and no interface. The HUD and the menus start as a picture, `og brief uiScreen \"<the idea of this game's interface>: <each element and its words>\"`: it prints the request for it, which needs no running game, then how the pieces are drawn from it, put together and looked at. What is not seen is the engine's: `defineScreenStack` connects title, play, pause and result and begins a new game, `defineSettings` applies and keeps the player's settings, and `Hud` places what stays on screen (`topStart`, `bottom`) and what the player does (`actions`: sockets with keys). A phone's stick and buttons are the game's own pieces, drawn with the rest and placed in its `touch`. The game chooses its rules and components.\n");
        let needs = guide["needs"]
            .as_array()
            .filter(|needs| !needs.is_empty())
            .ok_or(format!("genre catalogue: genre {id} has no guide"))?;
        // First, for it is what a game that starts from its rules leaves out.
        body.push_str("\n**What a picture of a realistic 3D one may hold, and what draws it.** Not a recipe: draw the picture first (`og brief scene` writes the request) and take what it shows. The same command prints the list for a stylised or a 2D game, which differs.\n\n");
        for thing in guide["scene"].as_array().into_iter().flatten() {
            let seen = thing["seen"].as_str().unwrap_or_default();
            line(&mut body, seen, &strings(&thing["use"], "use")?);
        }
        body.push_str("\n**What its games usually need**\n\n");
        for need in needs {
            let what = need["need"]
                .as_str()
                .ok_or(format!("genre catalogue: a need of {id} has no text"))?;
            let names = strings(&need["use"], "use")?;
            if let Some(name) = names.iter().find(|name| !known.contains_key(**name)) {
                return Err(format!(
                    "genre catalogue: {id} names `{name}`, which the API reference does not hold"
                ));
            }
            line(&mut body, what, &names);
        }
        let ui = strings(&guide["ui"], "ui")?;
        let shown = |name: &&&str| {
            known
                .get(**name)
                .is_some_and(|kind| matches!(kind.as_str(), "component" | "control"))
        };
        if let Some(name) = ui.iter().find(|name| !shown(name)) {
            return Err(format!(
                "genre catalogue: {id} names the UI component `{name}`, which the engine does not have"
            ));
        }
        body.push_str(
            "\n**UI components**\n\nA control brings behaviour, not a look: its look is the game's skin (`og api show Skin`). Each is imported directly from `import { Name } from \"@origingame/engine/ui/controls\"` or authored in `src/ui/`.\n\n",
        );
        line(&mut body, "What its screens usually show", &ui);
        let _ = write!(
            body,
            "\nEvery built-in component, by what it is for: {every}. `og api list --kind control` lists the controls, `og api list --kind component` the layout and screen pieces beside them and `og api list --kind behavior` what a component of the game's own is built from.\n"
        );
        out.push(super::catalogue::entry("genre", id, &body));
    }
    Ok(out)
}

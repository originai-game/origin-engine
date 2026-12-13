//! `og upgrade [project] [--to <version>] [--dry-run] [--json]`: moves a
//! game to another engine version.
//!
//! The installed engine package's `changelog.json` says what each version
//! between the pin (`og-project.json`'s `engine`) and the target (`--to`, else
//! the installed version) changed: `og upgrade` writes the target into
//! og-project.json's `engine` field (the one pin: a game has no package.json
//! dependency on the engine since 0.7.8), applies the
//! mechanical rewrites (`codemod`) of the breaking entries it crosses to the
//! game's source tree, and lists every place the other
//! breaking entries' identifiers (`find`) appear, with the change and its
//! fix. A breaking entry
//! without identifiers is listed under `review`. It never downgrades; the og
//! launcher's `og upgrade` installs the target version and runs this with
//! it. Versions are concrete x.y.z numbers, ordered numerically.
//!
//! Exit status: 0 done (nothing left to edit by hand), 3 done with places
//! to edit by hand (`manual`), 1 failed (nothing written), 2 usage.

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::{self, Project};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

/// The exit status of an upgrade that left places to edit by hand.
const NEEDS_EDITS: u8 = 3;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct UpgradeReq {
    /// Optional project directory.
    #[serde(default)]
    pub input: Option<String>,
    /// Target engine version (`x.y.z`; defaults to installed version).
    #[serde(default)]
    pub to: Option<String>,
    /// Compute upgrade report without writing any files.
    #[serde(default)]
    pub dry_run: bool,
}

pub struct UpgradeAction;

impl Action for UpgradeAction {
    type Req = UpgradeReq;
    type Resp = Value;

    const NAME: &'static str = "upgrade";
    const CLI_PATH: &'static str = "upgrade";
    const SUMMARY: &'static str = "Update the engine pin and apply current changelog edits";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(&self, ctx: &ProjectCtx, req: UpgradeReq) -> Result<ActionOutput<Value>, OgCliError> {
        let dir = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let dry = req.dry_run || ctx.dry_run;
        let report = upgrade(&dir, req.to.as_deref(), dry);
        let status = report["status"].as_str().unwrap_or("failed");
        let (code, ok) = match status {
            "done" => (0u8, true),
            "manual" => (NEEDS_EDITS, false),
            _ => (1u8, false),
        };
        let human = format_text(&report, dry);
        if status == "failed" && !ctx.json && ctx.stream_to_stdout {
            eprintln!(
                "og upgrade: {}",
                report["reason"].as_str().unwrap_or("failed")
            );
            return Ok(ActionOutput::new(stamp_ok(report, false))
                .with_human("")
                .with_exit_code(1));
        }
        Ok(ActionOutput::new(stamp_ok(report, ok))
            .with_human(human)
            .with_exit_code(code))
    }
}

fn failed(reason: String, extra: Value) -> Value {
    let mut v = json!({ "status": "failed", "reason": reason });
    if let (Some(o), Value::Object(e)) = (v.as_object_mut(), extra) {
        o.extend(e);
    }
    v
}

/// The whole upgrade as its report (written unless `dry`).
fn upgrade(dir: &Path, to: Option<&str>, dry: bool) -> Value {
    let p = match Project::open(dir) {
        Ok(p) if p.manifest => p,
        Ok(_) => return failed(format!("{}: no og-project.json", dir.display()), json!({})),
        Err(e) => return failed(e, json!({})),
    };
    let base = json!({ "project": p.root.display().to_string() });
    let Some(from) = p.engine.clone() else {
        return failed("og-project.json has no engine pin".into(), base);
    };
    let Some(package) = project::engine_package(Some(&p.root)) else {
        return failed(project::NO_ENGINE.into(), base);
    };
    let installed = project::package_version(&package).unwrap_or_default();
    let log: Value = match std::fs::read_to_string(package.join("changelog.json"))
        .map_err(|e| e.to_string())
        .and_then(|t| serde_json::from_str(&t).map_err(|e| e.to_string()))
    {
        Ok(v) => v,
        Err(e) => {
            return failed(
                format!(
                    "the engine package at {} has no readable changelog.json ({e}); run og upgrade with an engine of 0.6.2 or later (the og launcher's og upgrade does)",
                    package.display()
                ),
                base,
            );
        }
    };
    let to = to.map(str::to_string).unwrap_or_else(|| installed.clone());
    if !og_cook::cook::source_metadata::version(&to) {
        return failed(
            format!("{to} is not a concrete project engine version"),
            base,
        );
    }
    let (Some(f), Some(t)) = (project::semver(&from), project::semver(&to)) else {
        return failed(format!("not a version: {from} or {to}"), base);
    };
    let versions = log["versions"].as_array().cloned().unwrap_or_default();
    let known = |v: &str| versions.iter().any(|e| e["version"] == v);
    // Development commits have no release notes of their own. Only the
    // installed build can attest to its SHA; never invent an arbitrary pin.
    if !(known(&to) || to.contains('+') && to == installed) {
        return failed(
            format!(
                "{to} is not in the installed engine's changelog (the installed engine is {installed}): run og upgrade --to {to} through the og launcher, which installs {to} and runs its og upgrade"
            ),
            base,
        );
    }
    if t < f {
        return failed(
            format!(
                "{to} is older than the pinned {from}: og upgrade never downgrades (revert the upgrade's commit instead)"
            ),
            base,
        );
    }
    // The versions crossed, oldest first: after the pin, up to the target.
    let mut crossed: Vec<&Value> = versions
        .iter()
        .filter(|e| {
            e["version"]
                .as_str()
                .and_then(project::semver)
                .is_some_and(|v| v > f && v <= t)
        })
        .collect();
    crossed.reverse();
    let kind = if from == to {
        "none"
    } else if f.0 == t.0 && f.1 == t.1 {
        "patch"
    } else {
        "minor"
    };
    let simulation = if (from != to && (from.contains('+') || to.contains('+')))
        || crossed.iter().any(|e| e["simulation"] != "unchanged")
    {
        "changed"
    } else {
        "unchanged"
    };
    let sources = match game_sources(&p.root) {
        Ok(files) => files,
        Err(e) => return failed(format!("reading project sources: {e}"), base),
    };
    let mut texts: Vec<(PathBuf, String, bool)> = sources
        .iter()
        .filter_map(|f| {
            std::fs::read_to_string(f)
                .ok()
                .map(|t| (f.clone(), t, false))
        })
        .collect();
    let rel = |f: &Path| {
        f.strip_prefix(&p.root)
            .unwrap_or(f)
            .to_string_lossy()
            .replace('\\', "/")
    };
    let (mut codemods, mut manual, mut review) = (Vec::new(), Vec::new(), Vec::new());
    // The game's tsconfig.json, when a codemod rewrote it.
    let mut tsconfig: Option<(PathBuf, String)> = None;
    for e in &crossed {
        let version = e["version"].as_str().unwrap_or("");
        for b in e["breaking"].as_array().into_iter().flatten() {
            let member = b["member"].as_str().unwrap_or("");
            if b["codemod"]["kind"] == "flow-rename" {
                for (file, text, touched) in &mut texts {
                    if let Some((upgraded, renamed)) = flow_rename(text) {
                        *text = upgraded;
                        *touched = true;
                        for (from, to, n) in renamed {
                            codemods.push(json!({ "version": version, "member": member, "file": rel(file), "from": from, "to": to, "count": n }));
                        }
                    }
                }
                continue;
            }
            if b["codemod"]["kind"] == "raw-pads" {
                for (file, text, touched) in &mut texts {
                    let Some((upgraded, n, left)) = raw_pads(text) else {
                        continue;
                    };
                    if n > 0 {
                        codemods.push(json!({ "version": version, "member": member, "file": rel(file), "from": "gamepad buttons by name", "to": "raw button values", "count": n }));
                    }
                    for line in left {
                        manual.push(json!({
                            "version": version, "member": member, "change": b["change"], "fix": b["fix"],
                            "file": rel(file), "line": line, "text": upgraded.lines().nth(line - 1).unwrap_or("").trim(),
                        }));
                    }
                    *touched |= upgraded != *text;
                    *text = upgraded;
                }
                continue;
            }
            if b["codemod"]["kind"] == "engine-package" {
                let file = p.root.join("tsconfig.json");
                let Ok(text) = std::fs::read_to_string(&file) else {
                    continue;
                };
                match engine_package_tsconfig(&text) {
                    None => {}
                    Some(Ok(upgraded)) => {
                        codemods.push(json!({ "version": version, "member": member, "file": "tsconfig.json", "from": "paths into .og/engine", "to": "the engine package", "count": 1 }));
                        tsconfig = Some((file, upgraded));
                    }
                    Some(Err(line)) => manual.push(json!({
                        "version": version, "member": member, "change": b["change"], "fix": b["fix"],
                        "file": "tsconfig.json", "line": line, "text": text.lines().nth(line - 1).unwrap_or("").trim(),
                    })),
                }
                continue;
            }
            if b["codemod"]["kind"] == "light-mobility" {
                for (file, text, touched) in &mut texts {
                    let Some((upgraded, n)) = light_mobility(text) else {
                        continue;
                    };
                    codemods.push(json!({ "version": version, "member": member, "file": rel(file), "from": "static", "to": "mobility", "count": n }));
                    *touched = true;
                    *text = upgraded;
                }
                continue;
            }
            if let (Some(from_s), Some(to_s)) =
                (b["codemod"]["from"].as_str(), b["codemod"]["to"].as_str())
            {
                for (file, text, touched) in &mut texts {
                    let n = text.matches(from_s).count();
                    if n > 0 {
                        *text = text.replace(from_s, to_s);
                        *touched = true;
                        codemods.push(json!({ "version": version, "member": member, "file": rel(file), "from": from_s, "to": to_s, "count": n }));
                    }
                }
                continue;
            }
            let finds: Vec<&str> = b["find"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .collect();
            if finds.is_empty() {
                review.push(json!({ "version": version, "member": member, "change": b["change"], "fix": b["fix"] }));
                continue;
            }
            for (file, text, _) in &texts {
                for (n, line) in text.lines().enumerate() {
                    if finds.iter().any(|w| line.contains(w)) {
                        manual.push(json!({
                            "version": version, "member": member, "change": b["change"], "fix": b["fix"],
                            "file": rel(file), "line": n + 1, "text": line.trim(),
                        }));
                    }
                }
            }
        }
    }
    // The sole engine pin.
    let mut edited = Vec::new();
    let mut writes: Vec<(PathBuf, String)> = Vec::new();
    if kind != "none" {
        let manifest = p.root.join(og_cook::cook::source_metadata::FILE);
        let metadata = json!({"engine": to});
        writes.push((
            manifest,
            format!(
                "{}\n",
                serde_json::to_string_pretty(&metadata).expect("JSON metadata")
            ),
        ));
    }
    writes.extend(tsconfig);
    writes.extend(
        texts
            .into_iter()
            .filter(|(_, _, touched)| *touched)
            .map(|(f, t, _)| (f, t)),
    );
    for (file, text) in &writes {
        if !dry && let Err(e) = std::fs::write(file, text) {
            return failed(format!("{}: {e}", file.display()), base);
        }
        edited.push(rel(file));
    }
    let status = if manual.is_empty() { "done" } else { "manual" };
    json!({
        "status": status,
        "project": p.root.display().to_string(),
        "from": from,
        "to": to,
        "installed": installed,
        "kind": kind,
        "simulation": simulation,
        "versions": crossed.iter().map(|e| e["version"].clone()).collect::<Vec<_>>(),
        "dryRun": dry,
        "edited": edited,
        "codemods": codemods,
        "manual": manual,
        "review": review,
    })
}

/// How a name og.film gave must sit in the text to be one of its names.
#[derive(Clone, Copy)]
enum Sits {
    /// A whole name: no identifier character on either side
    /// (`FilmView`, never `MyFilmView` or `FilmViewProps`).
    Whole,
    /// The start of a name: no identifier character or `-` before it
    /// (`og-film`, `og-film-chapter`).
    Start,
    /// A whole quoted string (`"film.open"`), not an expression that
    /// reads a `film` of the game's.
    Quoted,
    /// A screen's name: a whole quoted string, the head of its strings'
    /// keys (`screen.film-choices.label`) or of its parts
    /// (`::part(film-choices.shade)`); never a file's path.
    Screen,
}

/// og.film's names as og.flow's (the flow-rename codemod).
const FLOW_NAMES: &[(&str, &str, Sits)] = &[
    ("og.film", "og.flow", Sits::Whole),
    ("og.Film", "og.Flow", Sits::Whole),
    ("FilmDesc", "FlowStartDesc", Sits::Whole),
    ("FilmInfo", "FlowInfo", Sits::Whole),
    ("FilmDeck", "FlowDeck", Sits::Whole),
    ("FilmHotspot", "FlowHotspot", Sits::Whole),
    ("FilmView", "FlowView", Sits::Whole),
    ("FilmChart", "FlowChart", Sits::Whole),
    ("FilmChartNode", "FlowChartNode", Sits::Whole),
    ("FilmChartLink", "FlowChartLink", Sits::Whole),
    ("FilmSegment", "FlowSegment", Sits::Whole),
    ("FilmChoice", "FlowChoice", Sits::Whole),
    ("FilmChapter", "FlowChapter", Sits::Whole),
    ("FilmEnded", "FlowEnded", Sits::Whole),
    ("FilmChoices", "FlowChoices", Sits::Whole),
    ("FilmChoicesProps", "FlowChoicesProps", Sits::Whole),
    ("FilmChaptersScreen", "FlowChaptersPanel", Sits::Whole),
    (
        "FilmChaptersScreenProps",
        "FlowChaptersPanelProps",
        Sits::Whole,
    ),
    ("FilmFlowchartScreen", "FlowChartPanel", Sits::Whole),
    (
        "FilmFlowchartScreenProps",
        "FlowChartPanelProps",
        Sits::Whole,
    ),
    ("FilmGalleryScreen", "FlowGalleryPanel", Sits::Whole),
    (
        "FilmGalleryScreenProps",
        "FlowGalleryPanelProps",
        Sits::Whole,
    ),
    ("film:choose", "flow:choose", Sits::Whole),
    ("film:play", "flow:play", Sits::Whole),
    ("film:pause", "flow:pause", Sits::Whole),
    ("film:skip", "flow:skip", Sits::Whole),
    ("og-film", "og-flow", Sits::Start),
    ("film.open", "flow.open", Sits::Quoted),
    ("film.lock", "flow.lock", Sits::Quoted),
    ("film.cut", "flow.cut", Sits::Quoted),
    ("film-choices", "flow-choices", Sits::Screen),
    ("film-chapters", "flow-chapters", Sits::Screen),
    ("film-flowchart", "flow-chart", Sits::Screen),
    ("film-gallery", "flow-gallery", Sits::Screen),
];

/// A name [`flow_rename`] rewrote: as it was, as it is, and how often.
type FlowRenamed = (&'static str, &'static str, usize);

/// og.film became og.flow: a game's text with every name of [`FLOW_NAMES`]
/// as it is now, and how often each was rewritten; `None` for a text that
/// names none. The game's own names stay (`FilmRef`, a `film` variable, a
/// file `film-view.tsx`), and so does the `film` field of og.FlowView,
/// og.FlowDeck and the events, which the type check names.
fn flow_rename(text: &str) -> Option<(String, Vec<FlowRenamed>)> {
    let ident = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '$';
    let quote = |c: char| matches!(c, '"' | '\'' | '`');
    let mut out = String::with_capacity(text.len());
    let mut counts = vec![0usize; FLOW_NAMES.len()];
    let mut i = 0;
    while let Some(c) = text[i..].chars().next() {
        let (head, rest) = text.split_at(i);
        let before = head.chars().next_back();
        let hit = FLOW_NAMES
            .iter()
            .enumerate()
            .filter(|(_, (from, _, sits))| {
                let Some(after) = rest.strip_prefix(from) else {
                    return false;
                };
                let after = after.chars().next();
                let quoted = before.is_some_and(quote) && after == before;
                match sits {
                    Sits::Whole => !before.is_some_and(ident) && !after.is_some_and(ident),
                    Sits::Start => !before.is_some_and(|c| ident(c) || c == '-'),
                    Sits::Quoted => quoted,
                    Sits::Screen => {
                        quoted
                            || (after == Some('.')
                                && (head.ends_with("screen.") || head.ends_with("part(")))
                    }
                }
            })
            .max_by_key(|(_, (from, ..))| from.len());
        match hit {
            Some((k, (from, to, _))) => {
                out.push_str(to);
                counts[k] += 1;
                i += from.len();
            }
            None => {
                out.push(c);
                i += c.len_utf8();
            }
        }
    }
    let renamed: Vec<_> = FLOW_NAMES
        .iter()
        .zip(counts)
        .filter(|(_, n)| *n > 0)
        .map(|((from, to, _), n)| (*from, *to, n))
        .collect();
    (!renamed.is_empty()).then_some((out, renamed))
}

/// A light's `static` mark moved to its mobility: on a code line inserting
/// or setting a light, `static: true` becomes `mobility: "stationary"`
/// (`static: false`, `"movable"`).
fn light_mobility(text: &str) -> Option<(String, usize)> {
    const LIGHTS: [&str; 3] = ["PointLight", "SpotLight", "RectLight"];
    let (mut out, mut n) = (String::with_capacity(text.len()), 0);
    for l in text.split_inclusive('\n') {
        let mut line = l.to_string();
        if LIGHTS.iter().any(|k| l.contains(&format!("og.{k}"))) {
            for (from, to) in [
                ("static: true", "mobility: \"stationary\""),
                ("static: false", "mobility: \"movable\""),
            ] {
                let k = line.matches(from).count();
                if k > 0 {
                    line = line.replace(from, to);
                    n += k;
                }
            }
        }
        out.push_str(&line);
    }
    (n > 0).then_some((out, n))
}

/// The `gamepad` events a game's code sends, moved to the raw form: on a
/// line naming `kind: "gamepad"`, `buttons: ["a", …]` becomes the values
/// by GamepadButton index, `triggers: [lt, rt]` folds into buttons 6 and
/// 7, and `device: "playstation"` becomes that vendor's `guid`. Lines of
/// an event spread over several lines (or built from variables) are left
/// for the author: their numbers come back.
fn raw_pads(text: &str) -> Option<(String, usize, Vec<usize>)> {
    const BUTTONS: [&str; 17] = [
        "a",
        "b",
        "x",
        "y",
        "leftBumper",
        "rightBumper",
        "leftTrigger",
        "rightTrigger",
        "back",
        "start",
        "leftStick",
        "rightStick",
        "up",
        "down",
        "left",
        "right",
        "home",
    ];
    // `key: [ … ]` or `"key": [ … ]` (or a string for `device`): the span
    // of the whole field (with a comma after it) and the value's text.
    fn field(line: &str, key: &str) -> Option<(usize, usize, String)> {
        let at = [format!("\"{key}\":"), format!("{key}:")]
            .iter()
            .find_map(|k| line.find(k.as_str()).map(|i| (i, i + k.len())))?;
        let rest = &line[at.1..];
        let lead = rest.len() - rest.trim_start().len();
        let v = &rest[lead..];
        let len = if v.starts_with('[') {
            v.find(']')? + 1
        } else {
            v.strip_prefix('"')?.find('"')? + 2
        };
        let mut end = at.1 + lead + len;
        let tail = &line[end..];
        if let Some(t) = tail.trim_start().strip_prefix(',') {
            end = line.len() - t.trim_start().len();
        }
        Some((at.0, end, v[..len].to_string()))
    }
    let is_pad = |l: &str| l.contains("kind: \"gamepad\"") || l.contains("\"kind\": \"gamepad\"");
    if !text.lines().any(is_pad) {
        return None;
    }
    let (mut out, mut n, mut left) = (String::with_capacity(text.len()), 0, Vec::new());
    for (i, l) in text.split_inclusive('\n').enumerate() {
        if !is_pad(l) {
            out.push_str(l);
            continue;
        }
        let quoted = l.contains("\"kind\"");
        let names = field(l, "buttons");
        let parsed: Option<Vec<usize>> = names.as_ref().and_then(|(_, _, v)| {
            let inner = v.trim_start_matches('[').trim_end_matches(']');
            inner
                .split(',')
                .map(str::trim)
                .filter(|x| !x.is_empty())
                .map(|x| {
                    BUTTONS
                        .iter()
                        .position(|b| x.trim_matches('"') == *b && x.starts_with('"'))
                })
                .collect()
        });
        let triggers = field(l, "triggers");
        let device = field(l, "device");
        if names.is_some() && parsed.is_none()
            || (names.is_none() && triggers.is_none() && device.is_none())
        {
            // Raw already, or built from variables: the author's.
            if triggers.is_some()
                || device.is_some()
                || names.as_ref().is_some_and(|f| f.2.contains('"'))
            {
                left.push(i + 1);
            }
            out.push_str(l);
            continue;
        }
        let mut values = [0.0f32; 17];
        for b in parsed.unwrap_or_default() {
            values[b] = 1.0;
        }
        if let Some((_, _, t)) = &triggers {
            let t: Vec<f32> = t
                .trim_matches(['[', ']'])
                .split(',')
                .filter_map(|x| x.trim().parse().ok())
                .collect();
            for (k, v) in t.iter().take(2).enumerate() {
                values[6 + k] = values[6 + k].max(*v);
            }
        }
        let count = values.iter().rposition(|v| *v != 0.0).map_or(0, |k| k + 1);
        let list = values[..count]
            .iter()
            .map(|v| v.to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let guid = device
            .as_ref()
            .and_then(|(_, _, d)| match d.trim_matches('"') {
                "xbox" => Some("030000005e0400000000000000000000"),
                "playstation" => Some("030000004c0500000000000000000000"),
                "switch" => Some("030000007e0500000000000000000000"),
                _ => None,
            });
        let key = |k: &str| {
            if quoted {
                format!("\"{k}\": ")
            } else {
                format!("{k}: ")
            }
        };
        // Cut the fields right to left so earlier spans stay valid.
        let mut cuts: Vec<(usize, usize, String)> = Vec::new();
        if let Some((s, e, _)) = &names {
            cuts.push((*s, *e, format!("{}[{list}], ", key("buttons"))));
        }
        if let Some((s, e, _)) = &triggers {
            let put = if names.is_none() {
                format!("{}[{list}], ", key("buttons"))
            } else {
                String::new()
            };
            cuts.push((*s, *e, put));
        }
        if let Some((s, e, _)) = &device {
            let put = guid.map_or(String::new(), |g| format!("{}\"{g}\", ", key("guid")));
            cuts.push((*s, *e, put));
        }
        cuts.sort_by_key(|c| std::cmp::Reverse(c.0));
        let mut line = l.to_string();
        for (s, e, put) in cuts {
            line.replace_range(s..e, &put);
        }
        // A field that ended the object leaves ", }": close it up.
        let line = line.replace(", }", " }").replace(",  }", " }");
        n += 1;
        out.push_str(&line);
    }
    Some((out, n, left))
}

/// Current project source text, including bootstrap helpers and modules;
/// the shared walker excludes installs, outputs and directory symlinks.
fn game_sources(root: &Path) -> std::io::Result<Vec<PathBuf>> {
    Ok(og_cook::cook::source_project::files(root)?
        .into_iter()
        .filter(|path| {
            path.extension()
                .and_then(|e| e.to_str())
                .is_some_and(|e| matches!(e, "ts" | "tsx" | "js" | "mjs" | "css" | "yarn"))
        })
        .collect())
}

/// A game's tsconfig.json with the engine resolved as a package: the
/// `paths` entries into the old `.og/engine` link (`@origingame/engine`
/// and its subpaths, `bun:test`) dropped, a `paths` block left empty with
/// them, and `bun:test`'s declarations named by `types`
/// (`@origingame/engine/bun-test`). Line by line, as og create writes it (one
/// entry a line), so the rest of the file stays as the author keeps it.
/// `None`: it names no `.og/engine`; `Err(line)`: a line the rewrite could
/// not take (the first that still names `.og/engine`, or 1 when the
/// result would not parse), for the author to edit.
fn engine_package_tsconfig(text: &str) -> Option<Result<String, usize>> {
    const LINK: &str = ".og/engine";
    if !text.contains(LINK) {
        return None;
    }
    let mut bun = false;
    let mut lines: Vec<String> = Vec::new();
    for l in text.lines() {
        let t = l.trim_start();
        if (t.starts_with("\"@origingame/engine") || t.starts_with("\"bun:test\""))
            && t.matches(LINK).count() == 1
            && t.matches('[').count() == 1
            && t.trim_end().trim_end_matches(',').ends_with(']')
        {
            bun |= t.starts_with("\"bun:test\"");
            continue;
        }
        lines.push(l.to_string());
    }
    if let Some(at) = lines.iter().position(|l| l.contains(LINK)) {
        return Some(Err(text
            .lines()
            .position(|l| l == lines[at])
            .map_or(1, |n| n + 1)));
    }
    // An empty `paths` block goes.
    if let Some(at) = lines
        .windows(2)
        .position(|w| w[0].trim() == "\"paths\": {" && w[1].trim().trim_end_matches(',') == "}")
    {
        lines.drain(at..at + 2);
    }
    if bun {
        const TYPES: &str = "\"@origingame/engine/bun-test\"";
        match lines
            .iter()
            .position(|l| l.trim_start().starts_with("\"types\":"))
        {
            Some(at) if lines[at].contains(TYPES) => {}
            Some(at) if lines[at].contains("[]") => {
                lines[at] = lines[at].replacen("[]", &format!("[{TYPES}]"), 1)
            }
            Some(at) if lines[at].contains('[') => {
                lines[at] = lines[at].replacen('[', &format!("[{TYPES}, "), 1)
            }
            Some(at) => return Some(Err(at + 1)),
            None => {
                let at = lines
                    .iter()
                    .position(|l| l.trim() == "\"compilerOptions\": {")?;
                let indent = lines[at].len() - lines[at].trim_start().len() + 2;
                lines.insert(
                    at + 1,
                    format!("{}\"types\": [{TYPES}],", " ".repeat(indent)),
                );
            }
        }
    }
    // A trailing comma before a block's close goes.
    for i in 0..lines.len() {
        let next = lines[i + 1..].iter().find(|l| !l.trim().is_empty());
        if lines[i].trim_end().ends_with(',')
            && next.is_some_and(|n| n.trim_start().starts_with(['}', ']']))
        {
            let end = lines[i].trim_end().len() - 1;
            lines[i].truncate(end);
        }
    }
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    if serde_json::from_str::<Value>(text).is_ok() && serde_json::from_str::<Value>(&out).is_err() {
        return Some(Err(1));
    }
    Some(Ok(out))
}

fn format_text(r: &Value, dry: bool) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
    if r["status"] == "failed" {
        let _ = writeln!(
            out,
            "og upgrade: {}",
            r["reason"].as_str().unwrap_or("failed")
        );
        return out;
    }
    let s = |v: &Value| v.as_str().unwrap_or("").to_string();
    if r["kind"] == "none" {
        let _ = writeln!(out, "og upgrade: already on {}", s(&r["to"]));
        return out;
    }
    let _ = writeln!(
        out,
        "og upgrade: {} -> {} ({}, simulation {}){}",
        s(&r["from"]),
        s(&r["to"]),
        s(&r["kind"]),
        s(&r["simulation"]),
        if dry {
            ", dry run: nothing written"
        } else {
            ""
        }
    );
    for f in r["edited"].as_array().into_iter().flatten() {
        let _ = writeln!(out, "  edited   {}", s(f));
    }
    for c in r["codemods"].as_array().into_iter().flatten() {
        let _ = writeln!(
            out,
            "  rewrote  {}: {} -> {} ({}x, {})",
            s(&c["file"]),
            s(&c["from"]),
            s(&c["to"]),
            c["count"],
            s(&c["version"])
        );
    }
    for m in r["manual"].as_array().into_iter().flatten() {
        let _ = writeln!(
            out,
            "  edit     {}:{}: {} ({}): {} Fix: {}",
            s(&m["file"]),
            m["line"],
            s(&m["member"]),
            s(&m["version"]),
            s(&m["change"]),
            s(&m["fix"])
        );
    }
    for m in r["review"].as_array().into_iter().flatten() {
        let _ = writeln!(
            out,
            "  review   {} ({}): {} Fix: {}",
            s(&m["member"]),
            s(&m["version"]),
            s(&m["change"]),
            s(&m["fix"])
        );
    }
    if !dry {
        let _ = writeln!(out, "  then: og check, og test");
    }
    out
}

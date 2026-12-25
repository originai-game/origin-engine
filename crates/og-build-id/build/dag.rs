//! Cargo workspace dependency DAG parser and automatic transitive closure
//! for `SIM_ABI_ID` and `COOK_AREA_ID[18]` (Seam 6).
//!
//! Zero external build-dependencies: parses path dependencies (`crates/*` and
//! `third_party/*`) directly from every workspace manifest so no manual area
//! list can ever omit a transitive dependency (e.g., `nsh-tailwind` under `ui`).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

/// Simulation core roots for `SIM_ABI_ID`: strictly deterministic simulation
/// crates + TS math (excludes CLI, probe, shell, preview, and host glue).
pub const SIM_ABI_ROOTS: &[&str] = &[
    "Cargo.lock",
    "Cargo.toml",
    "rust-toolchain.toml",
    "crates/og-core",
    "crates/og-core-derive",
    "crates/og-ecs",
    "crates/og-lanes",
    "crates/og-physics",
    "crates/og-physics-data",
    "crates/og-anim",
    "crates/og-ai",
    "crates/og-story",
    "crates/og-tilemap",
    "crates/og-timeline",
    "crates/og-tween",
    "crates/og-env",
    "crates/og-input",
    "crates/og-play",
    "crates/og-net",
    "crates/og-shared",
    "crates/og-generation",
    "crates/og-worldgen",
    // Patched in from Cargo.toml, so no manifest names their paths.
    "third_party/glamx",
    "third_party/rapier",
    "packages/engine/src/math.ts",
];

/// Shared cook roots included in every cook area. `og-author` can invoke
/// `og-generation` (and through it `og-worldgen`) for any generated input,
/// so those dependencies belong to the shared closure too.
pub const SHARED_COOK_ROOTS: &[&str] = &[
    "Cargo.lock",
    "Cargo.toml",
    "crates/og-core",
    "crates/og-core-derive",
    "crates/og-blob",
    "crates/og-bundle",
    "crates/og-idl",
    "crates/og-net",
    "crates/og-render-data",
    "crates/og-author",
    "crates/og-cook/src/cook/mod.rs",
    "crates/og-cook/src/cook/pipeline",
    "third_party/glamx",
    "third_party/nsh-jsx",
    "packages/engine/src/author.js",
    "packages/engine/src/schema.ts",
    "packages/engine/src/records.ts",
    "packages/engine/src/server-schema.ts",
];

/// Apply after expanding both Cargo dependencies and embedded files: the
/// bundle pulls in render-data transitively, and hooks embed WGSL directly.
pub fn cook_input(area: &str, path: &str) -> bool {
    if path.starts_with("crates/og-render-data/shaders/") {
        // shader_check validates composed modules, including effect hooks.
        // The Rust layouts stay shared. og-bake's own shaders stay in lighting.
        return matches!(area, "shader" | "effect");
    }
    if path.starts_with("crates/og-api/") {
        // The IDL shapes scene, data and procedural inputs (og-author's desc
        // schemas, procedural sounds, the UI's types). A texture or a video
        // is decoded and encoded without it, and the areas that read it
        // carry it in their own identity, so the container's, which is in
        // every stamp, leaves it out: an API comment does not encode every
        // texture again.
        return !matches!(area, "blob" | "texture" | "video");
    }
    if let Some(module) = path.strip_prefix("crates/og-net/src/") {
        // Pinned assets use HTTP, never the room or lockstep implementations.
        return matches!(module, "lib.rs" | "http.rs") || module.starts_with("http/");
    }
    true
}

/// The 18 cook source areas. Each entry lists its direct entry files/crates;
/// transitive workspace & `third_party` Cargo dependencies are expanded
/// automatically from `Cargo.toml` manifests (e.g., `og-ui` -> `nsh-tailwind`).
pub const AREAS: &[(&str, &[&str])] = &[
    ("blob", SHARED_COOK_ROOTS),
    (
        "texture",
        &[
            "crates/og-cook/src/cook/conform_core",
            "crates/og-cook/src/cook/formats/texture",
            "crates/og-cook/src/cook/formats/ktx2_source.rs",
            "crates/og-cook/src/cook/formats/texture_array.rs",
            "crates/og-cook/src/cook/conform/texture2d",
            "crates/og-cook/src/cook/conform/mesh.rs",
            "third_party/basis-universal",
            "third_party/basis-universal-sys",
        ],
    ),
    (
        "model",
        &[
            "crates/og-physics-data",
            "crates/og-shape",
            "crates/og-cook/src/cook/conform_core",
            "crates/og-interop",
            "crates/og-bake/src/impostor.rs",
            "crates/og-cook/src/cook/formats/model",
            "crates/og-cook/src/cook/conform/mesh",
        ],
    ),
    (
        "anim",
        &[
            "crates/og-anim",
            "crates/og-cook/src/cook/formats/anim",
            "crates/og-cook/src/cook/systems/rig2d.rs",
        ],
    ),
    (
        "fracture",
        &[
            "crates/og-physics-data",
            "crates/og-cook/src/cook/systems/fracture",
        ],
    ),
    (
        "audio",
        &[
            "crates/og-audio",
            "crates/og-cook/src/cook/formats/audio.rs",
            "crates/og-cook/src/cook/formats/sfx",
        ],
    ),
    (
        "font",
        &[
            "crates/og-text",
            "crates/og-draw",
            "crates/og-ui",
            "crates/og-cook/src/cook/formats/font",
            "crates/og-cook/src/cook/formats/icons.rs",
        ],
    ),
    (
        "video",
        &[
            "crates/og-video",
            "crates/og-cook/src/cook/formats/video",
            "crates/og-cook/src/cook/systems/flipbook",
        ],
    ),
    (
        "scene",
        &[
            "crates/og-cook/src/cook/formats/scene",
            "crates/og-cook/src/cook/formats/timeline.rs",
        ],
    ),
    (
        "data",
        &[
            "crates/og-story",
            "crates/og-tilemap",
            "crates/og-i18n",
            "crates/og-cook/src/cook/systems/table",
            "crates/og-cook/src/cook/systems/strings.rs",
            "crates/og-cook/src/cook/systems/story.rs",
            "crates/og-cook/src/cook/systems/tilemap.rs",
            "crates/og-cook/src/cook/systems/behaviour.rs",
        ],
    ),
    (
        "nav",
        &["crates/og-ai", "crates/og-cook/src/cook/systems/navmesh.rs"],
    ),
    (
        "look",
        &["crates/og-cook/src/cook/systems/look", "templates/looks"],
    ),
    (
        "shader",
        &["crates/og-cook/src/cook/systems/shader_check.rs"],
    ),
    (
        "ui",
        &[
            "crates/og-ui-model",
            "crates/og-ui",
            "crates/og-cook/src/cook/ui_packs.rs",
        ],
    ),
    (
        "effect",
        &[
            "crates/og-cook/src/cook/systems/effect",
            "crates/og-cook/src/cook/systems/vfx2d",
            "crates/og-cook/src/cook/systems/flipbook",
        ],
    ),
    (
        "lighting",
        &[
            "crates/og-bake",
            "crates/og-cook/src/cook/systems/environment.rs",
        ],
    ),
    ("terrain", &["crates/og-cook/src/cook/systems/terrain"]),
    ("hlod", &["crates/og-cook/src/cook/systems/hlod"]),
];

/// Directed graph mapping normalized relative crate directories
/// (`"crates/<name>"` or `"third_party/<name>"`) to their direct local path
/// dependencies (non-dev `[dependencies]` and `[build-dependencies]`).
pub type WorkspaceDag = BTreeMap<String, BTreeSet<String>>;

pub fn build_workspace_dag(root: &Path) -> WorkspaceDag {
    let mut dag = WorkspaceDag::new();
    for top in ["crates", "third_party"] {
        let dir = root.join(top);
        let Ok(entries) = fs::read_dir(&dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let manifest = path.join("Cargo.toml");
            if !manifest.is_file() {
                continue;
            }
            let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                continue;
            };
            let crate_dir = format!("{top}/{name}");
            let text = fs::read_to_string(&manifest).unwrap_or_default();
            let deps = parse_local_deps(&crate_dir, &text);
            dag.insert(crate_dir, deps);
        }
    }
    dag
}

/// Parses local `path = "..."` dependencies from non-dev dependency sections
/// of a `Cargo.toml` manifest, resolving them relative to `crate_dir`.
pub fn parse_local_deps(crate_dir: &str, manifest: &str) -> BTreeSet<String> {
    let mut deps = BTreeSet::new();
    let mut in_deps = false;
    for raw_line in manifest.lines() {
        let line = raw_line.split('#').next().unwrap_or("").trim();
        if line.is_empty() {
            continue;
        }
        if let Some(section) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            let section = section.trim();
            // Exclude dev-dependencies, include dependencies / build-dependencies / target.*.dependencies.
            let is_dev =
                section.ends_with("dev-dependencies") || section.contains("dev-dependencies.");
            in_deps = !is_dev
                && (section == "dependencies"
                    || section == "build-dependencies"
                    || section.ends_with(".dependencies")
                    || section.ends_with(".build-dependencies")
                    || section.contains("dependencies."));
            continue;
        }
        if !in_deps {
            continue;
        }
        if let Some(rel_path) = extract_path_attr(line) {
            let resolved = resolve_dir(crate_dir, rel_path);
            if resolved.starts_with("crates/") || resolved.starts_with("third_party/") {
                deps.insert(resolved);
            }
        }
    }
    deps
}

fn extract_path_attr(line: &str) -> Option<&str> {
    let idx = line.find("path")?;
    let rest = line[idx + 4..].trim_start();
    let rest = rest.strip_prefix('=')?.trim_start();
    let rest = rest.strip_prefix('"')?;
    let end = rest.find('"')?;
    Some(&rest[..end])
}

fn resolve_dir(base_dir: &str, rel: &str) -> String {
    let mut parts: Vec<&str> = base_dir.split('/').filter(|s| !s.is_empty()).collect();
    for seg in rel.split('/') {
        match seg {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            s => parts.push(s),
        }
    }
    parts.join("/")
}

/// Expands `inputs` by following all transitive local path dependencies in `dag`
/// for any input pointing to a `crates/<name>` or `third_party/<name>` directory.
pub fn expand_roots(dag: &WorkspaceDag, inputs: &[&str]) -> BTreeSet<String> {
    let mut expanded = BTreeSet::new();
    let mut queue: Vec<String> = Vec::new();
    for &inp in inputs {
        expanded.insert(inp.to_string());
        if let Some(crate_dir) = crate_root_of(inp)
            && dag.contains_key(&crate_dir)
        {
            queue.push(crate_dir);
        }
    }
    while let Some(curr) = queue.pop() {
        if let Some(deps) = dag.get(&curr) {
            for dep in deps {
                if expanded.insert(dep.clone()) {
                    queue.push(dep.clone());
                }
            }
        }
    }
    expanded
}

/// Extracts `"crates/<name>"` or `"third_party/<name>"` from an exact crate root
/// input (not a single file inside `crates/og-cook/src/...`, which stays scoped).
fn crate_root_of(input: &str) -> Option<String> {
    let parts: Vec<&str> = input.split('/').collect();
    if parts.len() == 2 && matches!(parts[0], "crates" | "third_party") {
        Some(input.to_string())
    } else {
        None
    }
}

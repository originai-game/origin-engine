// Single-source pure-Rust build identity generator (Seam 6).
// Emits 3-way identities with zero external crates and zero JS script duplication:
// - `OG_SIM_ABI_ID`: deterministic simulation crates + reflection layouts (Cargo DAG closure)
// - `OG_HOST_BUILD_ID` (and `OG_BUILD_ID`): full host + JS runtime ABI
// - `OG_BUILD_<AREA>` (18 areas): Cargo-DAG-derived cook area hashes (auto-covers `nsh-tailwind` etc.)

#[path = "build/dag.rs"]
mod dag;
#[path = "build/sha256.rs"]
mod sha256;

use std::collections::{BTreeSet, HashSet};
use std::fs;
use std::path::Path;

const EXCLUDED_ENGINE_FILES: &[&str] = &[
    "packages/engine/src/build-identity.ts",
    "packages/engine/src/node/probe-capture.ts",
    "packages/engine/src/node/ui-run.ts",
    "packages/engine/src/node/ui-check.ts",
];

fn has_tracked_ext(path: &str) -> bool {
    let Some((_, ext)) = path.rsplit_once('.') else {
        return false;
    };
    matches!(
        ext,
        "rs" | "toml"
            | "lock"
            | "wgsl"
            | "ts"
            | "tsx"
            | "js"
            | "json"
            | "c"
            | "h"
            | "cpp"
            | "hpp"
            | "cxx"
            | "inc"
            | "inl"
            | "css"
            | "glsl"
            | "html"
    )
}

fn walk(root: &Path, dir: &str, out: &mut Vec<String>) {
    let full = root.join(dir);
    let entries = fs::read_dir(&full)
        .unwrap_or_else(|e| panic!("og-build-id: cannot read {}: {e}", full.display()));
    for entry in entries {
        let entry = entry.expect("og-build-id: read_dir entry");
        let ft = entry.file_type().expect("og-build-id: file_type");
        if ft.is_symlink() {
            continue;
        }
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        if matches!(
            name,
            "target"
                | "node_modules"
                | ".git"
                | ".og"
                | "cooked"
                | "og-out"
                | "installs"
                | "references"
        ) {
            continue;
        }
        if dir == "crates" && matches!(name, "og-tests" | "og-tests-web") {
            continue;
        }
        if dir == "packages/engine/src/node" && name == "ui-check" {
            continue;
        }
        let rel = format!("{dir}/{name}");
        if ft.is_dir() {
            walk(root, &rel, out);
        } else if has_tracked_ext(&rel)
            && !rel.ends_with("og-assets.json")
            && !EXCLUDED_ENGINE_FILES.contains(&rel.as_str())
        {
            out.push(rel);
        }
    }
}

fn resolve_rel(owner: &str, rel_target: &str) -> String {
    let mut parts: Vec<&str> = match owner.rsplit_once('/') {
        Some((parent, _)) => parent.split('/').filter(|s| !s.is_empty()).collect(),
        None => Vec::new(),
    };
    for seg in rel_target.split('/') {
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

fn scan_includes(text: &str) -> Vec<String> {
    let bytes = text.as_bytes();
    let mut results = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        let matched = if bytes[i..].starts_with(b"include_str!(") {
            Some(b"include_str!(".len())
        } else if bytes[i..].starts_with(b"include_bytes!(") {
            Some(b"include_bytes!(".len())
        } else {
            None
        };
        if let Some(len) = matched {
            let mut j = i + len;
            while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                j += 1;
            }
            if j < bytes.len() && bytes[j] == b'"' {
                j += 1;
                let start = j;
                while j < bytes.len() && bytes[j] != b'"' {
                    j += 1;
                }
                if j < bytes.len() && bytes[j] == b'"' {
                    let lit = &text[start..j];
                    j += 1;
                    while j < bytes.len() && bytes[j].is_ascii_whitespace() {
                        j += 1;
                    }
                    if j < bytes.len() && bytes[j] == b')' {
                        results.push(lit.to_string());
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        i += 1;
    }
    results
}

fn matches_input(path: &str, input: &str) -> bool {
    if path == input {
        return true;
    }
    if let Some(rest) = path.strip_prefix(input)
        && (rest.starts_with('/') || rest == ".rs")
    {
        return true;
    }
    false
}

fn collect_matching_files(
    files: &[String],
    embedded: &[(String, String)],
    roots: &BTreeSet<String>,
) -> Vec<String> {
    let mut paths = BTreeSet::new();
    for path in files {
        if roots.iter().any(|input| matches_input(path, input)) {
            paths.insert(path.clone());
        }
    }
    for (owner, target) in embedded {
        if paths.contains(owner) {
            paths.insert(target.clone());
        }
    }
    paths.into_iter().collect()
}

fn main() {
    // Cargo's answer at this run, not env!'s at this script's compile: a copy of
    // the checkout with its target/ runs the script compiled for the original.
    let package = std::env::var_os("CARGO_MANIFEST_DIR").expect("run by cargo");
    let root = Path::new(&package).parent().unwrap().parent().unwrap();

    let mut sources: Vec<String> = vec![
        "Cargo.lock".into(),
        "Cargo.toml".into(),
        "rust-toolchain.toml".into(),
    ];
    walk(root, "crates", &mut sources);
    walk(root, "third_party", &mut sources);
    walk(root, "packages/engine/src", &mut sources);
    walk(root, "packages/engine/shell", &mut sources);

    let mut embedded: Vec<(String, String)> = Vec::new();
    for owner in &sources {
        if owner.starts_with("crates/") && owner.ends_with(".rs") {
            let text = fs::read_to_string(root.join(owner))
                .unwrap_or_else(|e| panic!("og-build-id: cannot read {owner}: {e}"));
            for target in scan_includes(&text) {
                embedded.push((owner.clone(), resolve_rel(owner, &target)));
            }
        }
    }

    let mut file_set = BTreeSet::new();
    for s in &sources {
        file_set.insert(s.clone());
    }
    for (_, path) in &embedded {
        file_set.insert(path.clone());
    }
    let files: Vec<String> = file_set.into_iter().collect();

    // From the package, so that a copied checkout watches its own files.
    println!("cargo:rerun-if-changed=../../crates");
    println!("cargo:rerun-if-changed=../../third_party");
    println!("cargo:rerun-if-changed=../../templates/looks");
    // Entry by entry, without the module written below: watching the directory
    // that holds it ran this again, and relinked every host, on the next build.
    for entry in fs::read_dir(root.join("packages/engine/src")).expect("og-build-id: engine src") {
        let name = entry.expect("og-build-id: read_dir entry").file_name();
        if name != "build-identity.ts" {
            println!(
                "cargo:rerun-if-changed=../../packages/engine/src/{}",
                name.display()
            );
        }
    }
    println!("cargo:rerun-if-changed=../../packages/engine/shell");
    println!("cargo:rerun-if-changed=../../rust-toolchain.toml");
    println!("cargo:rerun-if-changed=../../Cargo.lock");
    println!("cargo:rerun-if-changed=../../Cargo.toml");
    for (_, path) in &embedded {
        println!("cargo:rerun-if-changed=../../{path}");
    }

    let workspace_dag = dag::build_workspace_dag(root);

    // 1. HOST_BUILD_ID (and legacy env name OG_BUILD_ID): full host + JS runtime ABI.
    let host_build = sha256::digest_files(root, &files);
    println!("cargo:rustc-env=OG_HOST_BUILD_ID={host_build}");
    println!("cargo:rustc-env=OG_BUILD_ID={host_build}");

    // 2. SIM_ABI_ID: Cargo-DAG closure of deterministic simulation crates + TS math.
    let sim_roots = dag::expand_roots(&workspace_dag, dag::SIM_ABI_ROOTS);
    let sim_files = collect_matching_files(&files, &embedded, &sim_roots);
    let sim_abi = sha256::digest_files(root, &sim_files);
    println!("cargo:rustc-env=OG_SIM_ABI_ID={sim_abi}");

    // Write packages/engine/src/build-identity.ts directly from single Rust source of truth.
    let module = root.join("packages/engine/src/build-identity.ts");
    let ts_source = format!(
        "// Generated by og-build-id during Cargo builds.\nexport const HOST_BUILD_ID = \"{host_build}\";\nexport const SIM_ABI_ID = \"{sim_abi}\";\nexport const ENGINE_BUILD = HOST_BUILD_ID;\n"
    );
    if fs::read_to_string(&module).ok().as_deref() != Some(ts_source.as_str()) {
        fs::write(&module, &ts_source).expect("og-build-id: write build-identity.ts");
    }

    // 3. COOK_AREA_ID[18]: Cargo-DAG closure per cook area (auto-covers nsh-tailwind etc.).
    let owned: Vec<&str> = dag::AREAS
        .iter()
        .flat_map(|(_, inputs)| inputs.iter().copied())
        .collect();
    let common_cook: HashSet<&str> = files
        .iter()
        .map(String::as_str)
        .filter(|path| {
            path.starts_with("crates/og-cook/src/")
                && !owned.iter().any(|input| matches_input(path, input))
        })
        .collect();

    let shared_roots = dag::expand_roots(&workspace_dag, dag::SHARED_COOK_ROOTS);
    for (area, inputs) in dag::AREAS {
        let mut area_roots = dag::expand_roots(&workspace_dag, inputs);
        area_roots.extend(shared_roots.iter().cloned());
        area_roots.insert("crates/og-shape-formats".to_string());

        let mut paths = BTreeSet::new();
        for path in &files {
            if common_cook.contains(path.as_str())
                || area_roots.iter().any(|input| matches_input(path, input))
            {
                paths.insert(path.clone());
            }
        }
        for (owner, target) in &embedded {
            if paths.contains(owner) {
                paths.insert(target.clone());
            }
        }
        paths.retain(|path| dag::cook_input(area, path));
        let sorted: Vec<String> = paths.into_iter().collect();
        let hash = sha256::digest_files(root, &sorted);
        println!(
            "cargo:rustc-env=OG_BUILD_{}={}",
            area.to_ascii_uppercase(),
            &hash[..16]
        );
    }
}

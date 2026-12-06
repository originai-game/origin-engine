//! Scaffolds genre UI recipes from `templates/ui-recipes/recipes.json`
//! when invoked via `og add ui <recipe>`.

use serde::Deserialize;
use std::path::{Path, PathBuf};

#[derive(Debug, Deserialize)]
struct RecipeCatalog {
    recipes: Vec<RecipeEntry>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct RecipeEntry {
    pub name: String,
    #[allow(dead_code)]
    #[serde(default)]
    pub genre: String,
    pub file: String,
}

/// Output files to write into the project for a matched recipe: `(rel_path, bytes)`.
pub(crate) struct ScaffoldedRecipe {
    pub entry: RecipeEntry,
    pub files: Vec<(String, Vec<u8>)>,
}

/// Locates the `templates/ui-recipes` directory beside the engine package or repo root.
pub(crate) fn recipes_dir(project_root: &Path, engine_package: &Path) -> Option<PathBuf> {
    let candidates = [
        engine_package.join("templates/ui-recipes"),
        engine_package.join("ui-recipes"),
        engine_package.join("../../templates/ui-recipes"),
    ];
    for c in candidates {
        if c.join("recipes.json").is_file() {
            return Some(c);
        }
    }
    if let Some(repo) = crate::find_root(project_root) {
        let dir = repo.join("templates/ui-recipes");
        if dir.join("recipes.json").is_file() {
            return Some(dir);
        }
    }
    None
}

/// Attempts to match `query` against `recipes.json` (by PascalCase `name`,
/// kebab-case stem, or relative `file` path) and returns the files to write.
pub(crate) fn try_scaffold(
    project_root: &Path,
    engine_package: &Path,
    query: &str,
) -> Result<Option<ScaffoldedRecipe>, String> {
    let Some(dir) = recipes_dir(project_root, engine_package) else {
        return Ok(None);
    };
    let raw = std::fs::read_to_string(dir.join("recipes.json"))
        .map_err(|e| format!("reading recipes.json: {e}"))?;
    let catalog: RecipeCatalog =
        serde_json::from_str(&raw).map_err(|e| format!("invalid recipes.json: {e}"))?;

    let q_norm = normalize_name(query);
    let Some(entry) = catalog.recipes.into_iter().find(|r| {
        let stem = Path::new(&r.file)
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or("");
        let without_ext = r.file.trim_end_matches(".tsx");
        r.name.eq_ignore_ascii_case(query)
            || normalize_name(&r.name) == q_norm
            || stem.eq_ignore_ascii_case(query)
            || normalize_name(stem) == q_norm
            || without_ext.eq_ignore_ascii_case(query)
            || r.file.eq_ignore_ascii_case(query)
    }) else {
        return Ok(None);
    };

    let src_tsx = dir.join(&entry.file);
    let tsx_text =
        std::fs::read_to_string(&src_tsx).map_err(|e| format!("{}: {e}", src_tsx.display()))?;

    let mut files = Vec::new();
    let dst_rel = format!("src/ui/recipes/{}", entry.file);
    let mut rewritten = tsx_text;

    // Copy any sibling `*.strings.ts` tables in the recipe's directory that the recipe imports.
    if let Some(src_parent) = src_tsx.parent()
        && let Ok(entries) = std::fs::read_dir(src_parent)
    {
        let mut peers: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
        peers.sort();
        for peer in peers {
            let Some(file_name) = peer.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if !file_name.ends_with(".strings.ts") {
                continue;
            }
            let local_import = format!("./{file_name}");
            let bare_import = format!("./{}", file_name.trim_end_matches(".ts"));
            if !rewritten.contains(&local_import) && !rewritten.contains(&bare_import) {
                continue;
            }
            let bytes = std::fs::read(&peer).map_err(|e| format!("{}: {e}", peer.display()))?;
            let sub = Path::new(&entry.file)
                .parent()
                .and_then(|p| p.to_str())
                .unwrap_or("");
            let table_rel = if sub.is_empty() {
                format!("content/ui/recipes/{file_name}")
            } else {
                format!("content/ui/recipes/{sub}/{file_name}")
            };
            let import_rel = if sub.is_empty() {
                format!("../../../{table_rel}")
            } else {
                format!("../../../../{table_rel}")
            };
            rewritten = rewritten
                .replace(&format!("\"{local_import}\""), &format!("\"{import_rel}\""))
                .replace(&format!("'{local_import}'"), &format!("'{import_rel}'"))
                .replace(&format!("\"{bare_import}\""), &format!("\"{import_rel}\""))
                .replace(&format!("'{bare_import}'"), &format!("'{import_rel}'"));
            files.push((table_rel, bytes));
        }
    }

    files.insert(0, (dst_rel, rewritten.into_bytes()));
    Ok(Some(ScaffoldedRecipe { entry, files }))
}

fn normalize_name(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .map(|c| c.to_ascii_lowercase())
        .collect()
}

use og_cook::cook::materials::{Request, requests};
use std::path::{Path, PathBuf};

/// Checked requests, module assets and project root share cook's discovery.
pub(super) fn library(path: &str) -> Result<(Vec<Request>, PathBuf, PathBuf), String> {
    use og_cook::cook::{source_content, source_index, source_project};
    let abs = std::fs::canonicalize(path).map_err(|e| format!("{path}: {e}"))?;
    let root = abs
        .ancestors()
        .find(|d| d.join("og-project.json").is_file())
        .ok_or_else(|| format!("{path} is not under a project"))?
        .to_path_buf();
    let file = abs
        .strip_prefix(&root)
        .map_err(|e| e.to_string())?
        .to_string_lossy()
        .replace('\\', "/");
    let project = source_project::Project::open(&root).map_err(|e| e.to_string())?;
    let index = source_index::Index::open(&root, &project).map_err(|e| e.to_string())?;
    let entry = index
        .files
        .get(&file)
        .and_then(|id| index.entries.get(id))
        .filter(|e| e.factory == "materials")
        .ok_or_else(|| format!("{path} is not a file.materials declaration"))?;
    let content = source_content::Evaluator::default()
        .evaluate(&root, &project, entry, &Default::default(), None)
        .map_err(|e| e.to_string())?;
    let input = content.data().decode_file_value()?;
    let assets = root
        .join(&project.modules[&entry.module].root)
        .join("assets");
    Ok((requests(input)?, assets, root))
}

/// Walk only within assets/, never through a directory or file symlink.
pub(super) fn asset_path(assets: &Path, id: &str) -> Result<PathBuf, String> {
    let mut path = assets.parent().expect("owning module assets").to_path_buf();
    for part in Path::new("assets").join(id).components() {
        path.push(part);
        if std::fs::symlink_metadata(&path).is_ok_and(|m| m.file_type().is_symlink()) {
            return Err(format!(
                "{} is a symlink; material tools never follow asset symlinks",
                path.display()
            ));
        }
    }
    Ok(path)
}

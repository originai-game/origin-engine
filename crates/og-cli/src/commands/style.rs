//! Checked theme/pack declarations, addressed by canonical content IDs.
use std::path::Path;

pub mod review;

/// Each image of `layer` that declares its size, against its file: an
/// image put in a part's place keeps the size its slice is measured in.
fn sizes(
    layer: &og_ui_next::pack::Layer,
    textures: &std::collections::BTreeMap<String, std::path::PathBuf>,
) -> Vec<String> {
    let mut problems = Vec::new();
    let styles = og_cook::cook::look::styles_dir();
    for (part, image) in layer.images.iter() {
        let Some([w, h]) = image.size else { continue };
        let file = match image.src.strip_prefix("@styles/") {
            Some(rel) => styles.map(|d| d.join(rel)),
            // Canonical module identity, resolved through the checked input,
            // including computed declarations, never a guessed source literal.
            None => textures.get(&image.src).cloned(),
        };
        let Some(file) = file else {
            // Generated theme art is already decoded by the theme compiler.
            // Other unresolved image identities must not silently skip a check.
            if !image.src.contains('#') {
                problems.push(format!(
                    "images.{part}: {} has no checked source image",
                    image.src
                ));
            }
            continue;
        };
        match image::image_dimensions(&file) {
            Ok((fw, fh)) if (fw, fh) != (w, h) => problems.push(format!(
                "images.{part}: {} is {fw}x{fh}; the part is {w}x{h}, its slice measured on that: draw it at {w}x{h}",
                file.display()
            )),
            Ok(_) => {}
            Err(e) => problems.push(format!("images.{part}: {}: {e}", file.display())),
        }
    }
    problems.sort();
    problems.dedup();
    problems
}

/// Validate every project style's nine-slice dimensions and ground/ink pairs.
/// Returns (content identity, problem), without printing or cooking assets.
pub fn validate_project(root: &Path) -> Result<Vec<(String, String)>, String> {
    use og_cook::cook::{source_content, source_index, source_project, source_schemas};
    use og_ui_next::pack::{Layer, grounds_without_ink};
    let styles = og_cook::cook::ui_packs::project_styles(root)?;
    let project = source_project::Project::open(root).map_err(|e| e.to_string())?;
    let index = source_index::Index::open(root, &project).map_err(|e| e.to_string())?;
    let mut evaluator = source_content::Evaluator::default();
    let mut textures = std::collections::BTreeMap::new();
    for entry in index
        .entries
        .values()
        .filter(|e| e.factory == "import" && e.kind == "texture")
    {
        let content = evaluator
            .evaluate(root, &project, entry, &Default::default(), None)
            .map_err(|e| e.to_string())?;
        let input: source_schemas::world::import::ImportInput =
            content.data().decode_file_value()?;
        if let source_schemas::world::import::ImportInput::Texture(input) = input {
            textures.insert(
                entry.id.clone(),
                root.join(&project.modules[&entry.module].root)
                    .join(input.source),
            );
        }
    }
    let mut problems = Vec::new();
    for (id, style) in styles {
        if id.starts_with('@') {
            continue;
        }
        let mut found = sizes(&style.layer, &textures);
        // Theme compilation solves its inks; standalone packs must supply them.
        if style.theme.is_none() {
            found.extend(grounds_without_ink(&[Layer::default_pack()], &style.layer));
        }
        problems.extend(found.into_iter().map(|message| (id.clone(), message)));
    }
    Ok(problems)
}

/// Built-in native tables for release tooling; never evaluate author TS in Bun.
pub fn inspect(id: &str) -> Result<(), String> {
    use og_ui_next::pack::{Layer, Pack};
    let mut layers = vec![Layer::default_pack()];
    if id != "default" {
        layers.push(og_cook::cook::ui_packs::builtin(id)?.layer);
    }
    let pack = Pack::new(&layers);
    let theme: serde_json::Value =
        serde_json::from_str(&pack.theme_json()).map_err(|e| e.to_string())?;
    println!(
        "{}",
        serde_json::json!({"theme":theme,"fonts":pack.fonts,"variants":pack.variants()})
    );
    Ok(())
}

//! Checked theme/pack declarations, addressed by canonical content IDs.
use std::path::Path;

pub mod review;

/// Copies the engine's example recipe `from` into the project at `root` as
/// `content/styles/<name>.ts`: the game's own recipe from then on.
pub fn init(name: &str, root: &Path, from: &str) -> Result<(), String> {
    if name.is_empty()
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("a style name is letters, digits, `-` and `_`".into());
    }
    if !root.join("og-project.json").is_file() {
        return Err("no og-project.json".into());
    }
    let recipe = og_cook::cook::ui_themes::builtin_recipe(from).ok_or_else(|| {
        format!(
            "no example recipe `{from}`; the recipes are {}",
            og_cook::cook::ui_themes::builtin_slugs().join(", ")
        )
    })?;
    let target = root.join("content/styles").join(format!("{name}.ts"));
    if target.exists() {
        return Err(format!("{}: exists", target.display()));
    }
    let text =
        std::fs::read_to_string(&recipe).map_err(|e| format!("{}: {e}", recipe.display()))?;
    std::fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
    std::fs::write(&target, text).map_err(|e| format!("{}: {e}", target.display()))?;
    println!(
        "og add style: copied the `{from}` recipe to content/styles/{name}.ts, the game's own to edit. The game draws in it once project.ts has ui: {{pack: ref(\"base/styles/{name}\")}} (--activate writes that); og preview ui shows it."
    );
    Ok(())
}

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
        layers.push(
            og_cook::cook::ui_packs::builtin(id, &std::env::temp_dir().join("og-ui-art"))?.layer,
        );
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

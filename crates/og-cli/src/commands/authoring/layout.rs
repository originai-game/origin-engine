//! Project-owned declarative spatial layouts.
use super::{
    Options, paths, set,
    transaction::{self, Plan},
};
use og_cook::cook::{generator::source::Source, source_project, ui_layouts};

/// Install editable layout source and wire its project-owned reference.
pub(super) fn install(
    options: &Options,
    plan: &mut Plan,
    preset: &str,
) -> Result<Vec<String>, String> {
    if options.flag("--into").is_some() {
        return Err("layout does not take --into; layouts wire project.ts ui.layout".into());
    }
    let name = preset.strip_prefix("@layouts/").unwrap_or(preset);
    let available = ui_layouts::builtin_slugs();
    if !available.iter().any(|slug| slug == name) {
        return Err(format!(
            "unknown layout; available presets: {}",
            available
                .iter()
                .map(|name| format!("@layouts/{name}"))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    let dir = ui_layouts::layouts_dir().ok_or("engine layouts were not found")?;
    let bytes = std::fs::read(dir.join(format!("{name}.layout.ts"))).map_err(|e| e.to_string())?;
    let id = format!("base/layouts/{name}");
    let project = source_project::Project::open(&options.root).map_err(|e| e.to_string())?;
    let file = paths::content_file(&project, &id)?;
    transaction::put(plan, &options.root, &file, Some(bytes), options.force)?;

    // Use the same literal AST edits as other authoring operations: create
    // a missing ui parent, retain unrelated settings, and import ref through
    // the source editor rather than emitting an internal reference object.
    let text = transaction::text(plan, &options.root, "project.ts")?;
    let ui = Source::new("project.ts", &text)
        .field("/ui")
        .map_err(|e| e.to_string())?
        .value;
    if ui.is_none() || ui == Some(serde_json::Value::Null) {
        set::patch(
            plan,
            &options.root,
            "project.ts",
            "/ui",
            Some(serde_json::json!({})),
        )?;
    }
    let text = transaction::text(plan, &options.root, "project.ts")?;
    let old = Source::new("project.ts", &text)
        .field("/ui/layout")
        .map_err(|e| e.to_string())?
        .value;
    let value = serde_json::json!({"$ogRef": id});
    // Selecting the exact built-in is equivalent to selecting its new
    // project-owned copy; replacing a different selection requires --force.
    if old.as_ref().is_some_and(|v| {
        !v.is_null() && *v != value && *v != serde_json::json!(format!("@layouts/{name}"))
    }) && !options.force
    {
        return Err("project.ts /ui/layout is already wired; use --force to replace".into());
    }
    set::patch(plan, &options.root, "project.ts", "/ui/layout", Some(value))?;
    Ok(vec!["project.ts/ui/layout".into()])
}

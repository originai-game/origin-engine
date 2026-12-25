//! Per-file reference entries, generated directly from the checked inputs.
use super::source_schemas;
use og_core::reflect::source::{InputSchema, outline, typescript};

/// `(name, body)` entries for the shipped API reference: one a file kind, and one
/// (`vfx/beam`) a variant of what is too long for a page. Project-specific
/// component fields are bound by `og check`, not guessed from prose.
pub fn entries() -> Result<Vec<(String, String)>, String> {
    let mut out = Vec::new();
    for kind in source_schemas::all() {
        let document = (kind.schema)().document();
        // The schema's own doc and the words it is asked for by
        // (`x-og-aliases`) lead the entry, so `og api find` meets the kind
        // by what it makes and `og api show` says it before the types.
        let mut lead = String::new();
        match document.get("description").and_then(|d| d.as_str()) {
            Some(doc) => lead.push_str(&doc.split_whitespace().collect::<Vec<_>>().join(" ")),
            None => lead.push_str(&format!(
                "A `{}` content declaration, checked against the input below.",
                kind.name
            )),
        }
        lead.push_str("\n\n");
        if let Some(aliases) = document.get("x-og-aliases").and_then(|a| a.as_str()) {
            lead.push_str(&format!("Also known as: {aliases}\n\n"));
        }
        let name = format!("file:{}", kind.name);
        for page in outline(document, &name) {
            let (entry, text) = (kind.name, page.text);
            out.push(match page.variant {
                None => (
                    entry.to_string(),
                    format!(
                        "{lead}Checked `file[{entry:?}](input)` declaration from `@origingame/engine/author`. A field with `?` can be left out.\n\n```text\n{text}```\n"
                    ),
                ),
                Some(word) => (
                    format!("{entry}/{word}"),
                    format!("Part of a `file.{entry}` input (`og api show {name}`).\n\n```text\n{text}```\n"),
                ),
            });
        }
    }
    let scene = InputSchema::<source_schemas::world::scene::SceneInput>::new()?;
    let prefab = InputSchema::<source_schemas::world::scene::PrefabInput>::new()?;
    let table_schema = InputSchema::<source_schemas::world::table::TableInput>::new()?;
    for (name, schema) in [
        ("scene", scene.document()),
        ("prefab", prefab.document()),
        ("table", table_schema.document()),
        (
            "project",
            source_schemas::project::ProjectInput::schema().document(),
        ),
    ] {
        let (language, body) = if name == "project" {
            ("ts", typescript(schema, "Input")?)
        } else {
            // Unbound record roles deliberately reject input (`not: {}`).
            // Show that schema, not a permissive invented TypeScript shape.
            (
                "json",
                serde_json::to_string_pretty(schema).map_err(|e| e.to_string())?,
            )
        };
        out.push((name.into(), format!("Checked `{name}` input. Record roles and project-specific declarations are bound by `og check`.\n\n```{language}\n{body}\n```\n")));
    }
    out.push(("tsx".into(), "UI components use TSX from @origingame/engine/ui. Query named components with `og api show <Name>`; use `og check` to generate project screen prop and value types.".into()));
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

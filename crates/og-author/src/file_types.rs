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
        let name = format!("file:{}", kind.name);
        for page in outline(document, &name) {
            let entry = kind.name;
            // Its own doc and the words it is asked for by lead the entry, so
            // `og api find` meets it by what it makes and `og api show` says
            // that before the types.
            let mut lead = page.doc;
            if lead.is_empty() && page.variant.is_none() {
                lead = format!("A `{entry}` content declaration, checked against the input below.");
            }
            if !lead.is_empty() {
                lead.push_str("\n\n");
            }
            if !page.aliases.is_empty() {
                lead.push_str(&format!("Also known as: {}\n\n", page.aliases));
            }
            let text = page.text;
            out.push(match page.variant {
                None => (
                    entry.to_string(),
                    format!(
                        "{lead}Checked `file[{entry:?}](input)` declaration from `@origingame/engine/author`. A field with `?` can be left out.\n\n```text\n{text}```\n"
                    ),
                ),
                Some(word) => (
                    format!("{entry}/{word}"),
                    format!("{lead}Part of a `file.{entry}` input (`og api show {name}`).\n\n```text\n{text}```\n"),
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
        if name == "project" {
            let fields = &outline(schema, "file:project")[0].text;
            let ts = typescript(schema, "Input")?;
            out.push((name.into(), format!("Scenes in `project.ts`: to start in `content/scenes/harbor.ts`, import `ref` alongside `defineProject` and put this in `defineProject({{ … }})`:\n\n```ts\nscene: \"harbor\", scenes: {{ harbor: ref(\"base/scenes/harbor\") }},\n```\n\nFor the entities see `og api show file:scene`. A game that builds the scene in `start(world)` can omit both fields. `og brief scene` plans the picture; `og inspect scene frame.png` compares it with the project.\n\n```text\n{fields}```\n\n```ts\n{ts}\n```\n")));
            continue;
        }
        // Unbound record roles deliberately reject input (`not: {}`).
        // Show that schema, not a permissive invented TypeScript shape.
        let body = serde_json::to_string_pretty(schema).map_err(|e| e.to_string())?;
        out.push((name.into(), format!("Checked `{name}` input. Record roles and project-specific declarations are bound by `og check`.\n\n```json\n{body}\n```\n")));
    }
    out.push(("tsx".into(), "UI components use TSX from @origingame/engine/ui. Query named components with `og api show <Name>`; use `og check` to generate project screen prop and value types.".into()));
    out.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(out)
}

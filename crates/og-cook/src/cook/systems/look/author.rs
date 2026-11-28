//! Checked TS declarations enter look composition before binary asset discovery.
use super::*;
use crate::cook::generator::value::Value as Ir;
use crate::cook::{generator, source_content, source_index, source_project, source_schemas};
use std::collections::BTreeMap;

/// Engine presets are embedded TS, evaluated by the ordinary closed realm.
pub(super) fn builtin(id: &str, text: &str) -> Result<LookFile, String> {
    let file = format!("{id}.ts");
    let sources = BTreeMap::from([(file.clone(), text.into())]);
    let program = generator::Program::prepare_embedded(&sources, &file)?;
    let data = program.run_ir().map_err(|e| format!("{file}: {e}"))?;
    let ir = data.root();
    let (kind, value) = ir.unwrap_file().map_err(|e| format!("{file}: {e}"))?;
    let schema = source_schemas::schema_for_kind(kind, None).map_err(|e| format!("{file}: {e}"))?;
    schema
        .check(&value.to_validation_json(schema.array_summary_threshold()))
        .map_err(|e| format!("{file}: {e}"))?;
    if kind != "look" {
        return Err(format!(
            "{file}: an engine look layer must export file.look"
        ));
    }
    declaration(value, &|_| 0)
}

/// A canonical checked look patch, not a text serialization or parser.
pub(super) fn declaration(
    value: &Ir<'_>,
    line: &dyn Fn(&str) -> usize,
) -> Result<LookFile, String> {
    fn identity(value: &Ir<'_>) -> Option<String> {
        value
            .as_str()
            .or_else(|| value.get("$ogRef")?.as_str())
            .map(str::to_owned)
    }
    fn scalar(value: &Ir<'_>, word: bool) -> Result<Value, String> {
        match value {
            Ir::Number(x) => {
                if !x.is_finite() {
                    return Err("look number is not finite".into());
                }
                Ok(Value::Number(*x))
            }
            Ir::Bool(b) => Ok(Value::Word(b.to_string())),
            Ir::String(s) if word => Ok(Value::Word(s.clone())),
            _ => identity(value)
                .map(Value::String)
                .ok_or_else(|| "invalid checked look value".into()),
        }
    }
    let text = |key| value.get(key).and_then(Ir::as_str).map(str::to_owned);
    let extends = match value.get("extends") {
        Some(Ir::Array(items)) => items
            .iter()
            .map(|v| identity(v).ok_or_else(|| "invalid checked look base".into()))
            .collect::<Result<_, String>>()?,
        _ => Vec::new(),
    };
    let ui_seeds = match value.get("uiSeeds") {
        Some(Ir::Object(map)) => map
            .iter()
            .filter_map(|(key, value)| value.as_str().map(|v| (key.clone(), v.into())))
            .collect(),
        _ => Vec::new(),
    };
    let mut look = LookFile {
        name: text("name"),
        mood: text("mood"),
        variant: text("variant"),
        ui: value.get("ui").and_then(identity),
        antialias: text("antialias"),
        extends,
        ui_seeds,
        blocks: Vec::new(),
    };
    for resource in crate::look::LOOK_RESOURCES {
        let Some(Ir::Object(fields)) = value.get(resource) else {
            continue;
        };
        let record = og_records::RECORDS
            .iter()
            .find(|r| r.name == resource)
            .ok_or_else(|| format!("unknown look resource {resource}"))?;
        let mut block = crate::look::LookBlock {
            resource: resource.into(),
            fields: Vec::new(),
        };
        for (name, value) in fields {
            let field = record
                .fields
                .iter()
                .find(|f| f.name == name)
                .ok_or_else(|| format!("unknown look field {resource}.{name}"))?;
            let words = !field.variants.is_empty();
            let values = match value {
                Ir::Array(values) => values
                    .iter()
                    .map(|v| scalar(v, words))
                    .collect::<Result<_, _>>()?,
                Ir::Buffer(buf) => buf.numbers().map(Value::Number).collect(),
                other => vec![scalar(other, words)?],
            };
            block
                .fields
                .push((name.clone(), values, line(&format!("/{resource}/{name}"))));
        }
        look.blocks.push(block);
    }
    Ok(look)
}

/// Retain each evaluated entry for the complete content graph. Composition
/// sees canonical references; binding to produced asset IDs happens later.
pub(crate) struct Prepared {
    pub content: BTreeMap<String, source_content::Content>,
    pub looks: BTreeMap<String, LookFile>,
}

pub(crate) fn project(
    root: &Path,
    project: &source_project::Project,
) -> Result<Prepared, CookError> {
    let index = source_index::Index::open(root, project).map_err(|e| CookError(e.to_string()))?;
    let mut evaluator = source_content::Evaluator::default();
    let mut content = BTreeMap::new();
    let mut patches = BTreeMap::new();
    for entry in index.entries.values().filter(|e| e.factory == "look") {
        let checked = evaluator
            .evaluate(root, project, entry, &BTreeMap::new(), None)
            .map_err(|e| CookError(e.to_string()))?;
        let at = |path: &str| source_content::diagnostic(checked.source(), &entry.file, path, "");
        let ir = checked.data().root();
        let (_, value) = ir.unwrap_file().map_err(CookError)?;
        let patch = declaration(value, &|path| at(path).location.line)
            .map_err(|e| CookError(at("").to_string() + &e))?;
        drop(ir);
        patches.insert(entry.id.clone(), patch);
        content.insert(entry.id.clone(), checked);
    }
    let mut looks = BTreeMap::new();
    for id in patches.keys() {
        let look = flatten(id, &patches).map_err(|e| {
            CookError(
                source_content::diagnostic(
                    content[id].source(),
                    &index.entries[id].file,
                    "/extends",
                    e,
                )
                .to_string(),
            )
        })?;
        looks.insert(id.clone(), look);
    }
    if let Some(source_schemas::procedural::LookBase::Preset(slug)) = &project.metadata.look {
        let id = format!("@looks/{slug}");
        let patch = BTreeMap::from([(
            id.clone(),
            LookFile {
                extends: vec![slug.clone()],
                ..Default::default()
            },
        )]);
        looks.insert(id.clone(), flatten(&id, &patch).map_err(CookError)?);
    }
    Ok(Prepared { content, looks })
}

//! `og inspect i18n`: every og.i18n key a project's dialogues, quests and
//! tables show (`file.dialogue`, `file.quest`, `file.table`), with the arguments they pass and
//! where, checked against typed `file.strings` fragments aggregated per locale,
//! through the runtime's fallback chain and authored base text. Each use must
//! supply the arguments of the message that locale actually resolves.
//! [`write_base`] adds the keys the base table lacks to it, each
//! as its own key for a writer to replace.

use crate::cook::{
    generator, source_content, source_index, source_project, source_schemas, source_transaction,
};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Read a shipped declaration in the same closed evaluator as cook. Project
/// entries must instead use the module-aware reader below.
pub fn read_builtin(root: &Path, file: &str) -> Result<og_i18n::StringTable, String> {
    let program = generator::Program::prepare_value(root, file)?;
    let data = program.run_ir()?;
    let ir = data.root();
    let (kind, value) = ir.unwrap_file()?;
    let schema = source_schemas::schema_for_kind(kind, None).map_err(|e| e.to_string())?;
    schema
        .check(&value.to_validation_json(schema.array_summary_threshold()))
        .map_err(|e| e.to_string())?;
    if kind != "strings" {
        return Err(format!("{file}: expected file.strings"));
    }
    super::strings::declaration(value.deserialize()?)
}

/// Discover every locale across project modules without executing game code.
/// Paths and font refs retain their author identities for diagnostics/editing.
pub fn read_tables(
    root: &Path,
    project: &source_project::Project,
    index: &source_index::Index,
) -> Result<Vec<(String, og_i18n::StringTable)>, String> {
    let mut evaluator = source_content::Evaluator::default();
    index
        .entries
        .values()
        .filter(|e| e.factory == "strings")
        .map(|entry| {
            let content = evaluator
                .evaluate(root, project, entry, &BTreeMap::new(), None)
                .map_err(|e| e.to_string())?;
            let input = content.data().decode_file_value()?;
            let table = super::strings::declaration(input).map_err(|e| {
                source_content::diagnostic(content.source(), &entry.file, "", e).to_string()
            })?;
            Ok((entry.file.clone(), table))
        })
        .collect()
}

/// A key the stories show.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Key {
    /// Base-language text extracted from Yarn, when present.
    pub text: Option<String>,
    /// The argument names passed, across every place it is shown.
    pub args: Vec<String>,
    /// Where it is shown: `assets/story/smith.yarn:12` (`:0` for a header line).
    pub sources: Vec<String>,
}

/// One translation use, never a union of the arguments other uses supply.
#[derive(Clone, Debug, PartialEq)]
pub struct Use {
    pub key: String,
    /// Known argument names; None for a dynamic TS/TSX argument object.
    /// Story and table uses always carry Some, including an empty list.
    pub args: Option<Vec<String>>,
    /// Author declaration and line, retaining each occurrence independently.
    pub source: String,
}

impl Use {
    /// Required message arguments absent at this use. Dynamic argument objects
    /// are unknown, not evidence that an argument is missing.
    pub fn missing_arguments(&self, message: &og_i18n::Message) -> Vec<String> {
        let Some(args) = &self.args else {
            return Vec::new();
        };
        message
            .arguments()
            .into_iter()
            .filter(|arg| !args.contains(arg))
            .collect()
    }
}

/// One locale's effective catalogue against the extracted keys.
#[derive(Clone, Debug, PartialEq)]
pub struct Table {
    pub locale: String,
    pub base: bool,
    /// Its path under the project, `content/strings/ja.ts`.
    pub path: String,
    /// Keys absent after combining locale fragments, fallback tables and
    /// authored base strings.
    pub missing: Vec<String>,
    /// `(key, argument)`: its message takes an argument absent at a use.
    /// Repeated failures at separate uses remain separate entries.
    pub unpassed: Vec<(String, String)>,
}

/// What [`extract`] found.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Extract {
    pub keys: BTreeMap<String, Key>,
    /// Individual dialogue, quest, and table text occurrences. `keys.args`
    /// remains a summary for extraction/writing, never validation evidence.
    pub uses: Vec<Use>,
    /// The dialogues and quests read, by path.
    pub stories: Vec<String>,
    /// Stories that do not parse: (path, error).
    pub errors: Vec<(String, String)>,
    pub tables: Vec<Table>,
}

impl Extract {
    /// Whether every checked locale resolves every key, with its arguments passed.
    pub fn complete(&self) -> bool {
        self.errors.is_empty()
            && !self.tables.is_empty()
            && self
                .tables
                .iter()
                .all(|t| t.missing.is_empty() && t.unpassed.is_empty())
    }

    /// Shared by content extraction and the CLI after it adds TS/TSX uses.
    /// Preserve each failing use; presentation may deduplicate diagnostics.
    pub fn check_locales(
        &mut self,
        tables: &[(String, og_i18n::StringTable)],
        locales: impl IntoIterator<Item = String>,
    ) -> Result<(), String> {
        let parsed: Vec<_> = tables.iter().map(|(_, t)| t.clone()).collect();
        let base = og_i18n::base_table(&parsed);
        let base_locale = base.map(|t| t.locale.as_str()).unwrap_or("en");
        let base_path = tables
            .iter()
            .find(|(_, t)| Some(t) == base)
            .map(|(path, _)| path);
        let mut merged: BTreeMap<String, og_i18n::StringTable> = BTreeMap::new();
        for (_, fragment) in tables {
            let table = merged
                .entry(fragment.locale.clone())
                .or_insert_with(|| fragment.clone());
            table.base |= fragment.base;
            if fragment.fallback.is_some() {
                table.fallback.clone_from(&fragment.fallback);
            }
            table.entries.extend(fragment.entries.clone());
        }
        let mut locales: BTreeSet<_> = locales
            .into_iter()
            .map(|l| og_i18n::locale::canonical(&l))
            .collect();
        locales.extend(merged.keys().cloned());
        let mut catalog = og_i18n::Catalog::default();
        for table in merged.into_values() {
            catalog.insert(table);
        }
        // Dialogue and data-table base text is registered by the runtime too.
        // Explicit translations win over it, including their ICU arguments.
        let authored = self
            .keys
            .iter()
            .filter_map(|(key, value)| value.text.as_ref().map(|text| (key.clone(), text.clone())))
            .collect();
        catalog.extend_base(base_locale, &authored)?;
        self.tables.clear();
        for locale in locales {
            catalog.request(&[&locale]);
            let mut missing = Vec::new();
            let mut messages = BTreeMap::new();
            for key in self.keys.keys() {
                match catalog.source(key) {
                    Some(source) => {
                        messages.insert(
                            key.clone(),
                            og_i18n::Message::parse(source).map_err(|e| e.to_string())?,
                        );
                    }
                    None => missing.push(key.clone()),
                }
            }
            let mut unpassed = Vec::new();
            for usage in &self.uses {
                if let Some(message) = messages.get(&usage.key) {
                    for arg in usage.missing_arguments(message) {
                        unpassed.push((usage.key.clone(), arg));
                    }
                }
            }
            let path = tables
                .iter()
                .find(|(path, t)| t.locale == locale && Some(path) == base_path)
                .or_else(|| tables.iter().find(|(_, t)| t.locale == locale))
                .map(|(path, _)| path.clone())
                .unwrap_or_else(|| "project.ts".into());
            self.tables.push(Table {
                base: locale == base_locale,
                locale,
                path,
                missing,
                unpassed,
            });
        }
        Ok(())
    }
}

/// Read only explicit story declarations and module-aware typed locale tables.
pub fn extract(project: &Path) -> Result<Extract, String> {
    let source = crate::cook::source_project::Project::open(project).map_err(|e| e.to_string())?;
    let functions = super::story_functions::read(&source.input.story_functions)?;
    let mut x = Extract::default();
    let index = source_index::Index::open(project, &source).map_err(|e| e.to_string())?;
    let tables = read_tables(project, &source, &index)?;
    let mut evaluator = source_content::Evaluator::default();
    for entry in index
        .entries
        .values()
        .filter(|e| matches!(e.factory.as_str(), "dialogue" | "quest"))
    {
        let rel = entry.file.clone();
        let keys = (|| {
            let content = evaluator
                .evaluate(project, &source, entry, &BTreeMap::new(), None)
                .map_err(|e| e.to_string())?;
            let ir = content.data().root();
            let (kind, value) = ir.unwrap_file()?;
            let asset = if kind == "dialogue" {
                let input: source_schemas::media::story::Dialogue = value.deserialize()?;
                input.build(functions.clone())?
            } else {
                let input: source_schemas::media::story::Quest = value.deserialize()?;
                og_story::asset::Asset::Quest(input.into())
            };
            asset.validate()?;
            Ok::<_, String>(match asset {
                og_story::asset::Asset::Dialogue(d) => {
                    for (key, text) in &d.strings {
                        x.keys.entry(key.clone()).or_default().text = Some(text.clone());
                    }
                    d.keys()
                }
                og_story::asset::Asset::Quest(q) => q.keys(),
            })
        })();
        match keys {
            Ok(keys) => {
                for (key, args, line) in keys {
                    let source = format!("{rel}:{line}");
                    let k = x.keys.entry(key.clone()).or_default();
                    for a in &args {
                        if !k.args.contains(a) {
                            k.args.push(a.clone());
                        }
                    }
                    k.sources.push(source.clone());
                    x.uses.push(Use {
                        key,
                        args: Some(args),
                        source,
                    });
                }
                x.stories.push(rel);
            }
            Err(e) => x.errors.push((rel, e)),
        }
    }
    let records = crate::cook::source_records::Records::open(project, &source)?;
    for entry in index.entries.values().filter(|e| e.factory == "table") {
        let result = evaluator.evaluate(
            project,
            &source,
            entry,
            &BTreeMap::new(),
            records.contexts[&entry.module].schema("table"),
        );
        match result {
            Ok(content) => {
                let input: source_schemas::world::table::TableInput =
                    content.data().decode_file_value()?;
                for (i, row) in input.rows.iter().enumerate() {
                    for (name, value) in &row.values {
                        let cells = value
                            .as_array()
                            .map(Vec::as_slice)
                            .unwrap_or_else(|| std::slice::from_ref(value));
                        for (j, cell) in cells.iter().enumerate() {
                            let Some(text) = cell.get("text") else {
                                continue;
                            };
                            let key = text["key"].as_str().expect("checked text");
                            let base = text["base"].as_str().expect("checked text");
                            let k = x.keys.entry(key.into()).or_default();
                            k.text = Some(base.into());
                            let mut pointer = format!(
                                "/rows/{i}/values/{}",
                                name.replace('~', "~0").replace('/', "~1")
                            );
                            if value.is_array() {
                                pointer.push_str(&format!("/{j}"));
                            }
                            let at = source_content::diagnostic(
                                content.source(),
                                &entry.file,
                                &pointer,
                                "",
                            );
                            let source = format!("{}:{}", entry.file, at.location.line);
                            k.sources.push(source.clone());
                            x.uses.push(Use {
                                key: key.into(),
                                args: Some(Vec::new()),
                                source,
                            });
                        }
                    }
                }
                x.stories.push(entry.file.clone());
            }
            Err(e) => x.errors.push((entry.file.clone(), e.to_string())),
        }
    }
    let locales = source
        .input
        .create
        .as_ref()
        .and_then(|c| c.lang.as_ref())
        .into_iter()
        .flatten()
        .cloned();
    x.check_locales(&tables, locales)?;
    Ok(x)
}

/// Adds the keys the base table lacks to it (each written as its own key,
/// with its arguments, for a writer to replace), creating
/// `content/strings/en.ts` as the base when the project has no table.
/// Answers the base table's path and how many keys it added.
pub fn write_base(project: &Path, x: &Extract) -> Result<(String, usize), String> {
    let configuration = source_project::Project::open(project).map_err(|e| e.to_string())?;
    let index = source_index::Index::open(project, &configuration).map_err(|e| e.to_string())?;
    let tables = read_tables(project, &configuration, &index)?;
    // The authoring command can select a non-base locale for synchronization.
    let selected = x.tables.iter().find(|table| table.base);
    let locale = selected.map(|table| table.locale.as_str()).unwrap_or("en");
    let path = selected
        .map(|table| table.path.clone())
        .unwrap_or_else(|| "content/strings/en.ts".into());
    let present: BTreeSet<_> = tables
        .iter()
        .filter(|(_, table)| table.locale == locale)
        .flat_map(|(_, table)| table.entries.keys())
        .collect();
    // Sync materializes author text even when runtime fallback already renders
    // it. A sibling fragment's keys must not be copied into this declaration.
    let missing: Vec<_> = x
        .keys
        .keys()
        .filter(|key| !present.contains(key))
        .cloned()
        .collect();
    if missing.is_empty() {
        return Ok((path, 0));
    }
    let mut entries = BTreeMap::new();
    for k in &missing {
        let args: String = x.keys[k].args.iter().map(|a| format!(" {{{a}}}")).collect();
        let msg = x.keys[k]
            .text
            .clone()
            .unwrap_or_else(|| format!("{k}{args}"));
        og_i18n::Message::parse(&msg).map_err(|e| format!("{path}: {k}: {e}"))?;
        entries.insert(k.clone(), msg);
    }
    if tables.iter().any(|(file, _)| *file == path) {
        let entry = index
            .entries
            .values()
            .find(|e| e.file == path)
            .ok_or_else(|| format!("{path}: table no longer exists; extract again"))?;
        let content = source_content::Evaluator::default()
            .evaluate(project, &configuration, entry, &BTreeMap::new(), None)
            .map_err(|e| e.to_string())?;
        let edits: Vec<_> = entries
            .into_iter()
            .map(|(key, message)| generator::source::Edit {
                path: format!("/entries/{}", key.replace('~', "~0").replace('/', "~1")),
                expected: None,
                value: message.into(),
            })
            .collect();
        let source = content.source();
        let current = std::fs::read_to_string(project.join(&path)).map_err(|e| e.to_string())?;
        let text = source.patch(&current, &edits).map_err(|e| e.to_string())?;
        source_transaction::commit(
            project,
            &[source_transaction::FileEdit {
                file: path.clone(),
                digest: source.digest(),
                text,
            }],
            |files| {
                let overlay = files
                    .iter()
                    .map(|f| (f.file.clone(), f.text.clone()))
                    .collect();
                let candidate =
                    source_index::Index::open_with_overlay(project, &configuration, &overlay)
                        .map_err(|e| vec![e])?;
                source_content::Evaluator::default()
                    .evaluate(
                        project,
                        &configuration,
                        &candidate.entries[&entry.id],
                        &overlay,
                        None,
                    )
                    .map(|_| ())
                    .map_err(|e| vec![e])
            },
        )
        .map_err(|e| {
            e.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n")
        })?;
    } else {
        use std::io::Write;
        let value = serde_json::json!({"locale":"en", "base":true, "entries":entries});
        let text = format!(
            "import {{ file }} from '@origingame/engine/author';\nexport default file.strings({});\n",
            serde_json::to_string_pretty(&value).expect("string table JSON")
        );
        let file = project.join(&path);
        if let Some(dir) = file.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&file)
            .and_then(|mut f| f.write_all(text.as_bytes()))
            .map_err(|e| format!("{}: {e}", file.display()))?;
    }
    Ok((path, missing.len()))
}

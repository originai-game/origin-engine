//! Project content contract validation (`OG9115`–`OG9118`, `OG9122`, `OG9124`,
//! `OG9125`): prefabs, translations, flow cuts, tables and WGSL, with clickable source locations.

use super::codes::{
    BAD_FLOW_CUT, BAD_PREFAB, BAD_STRINGS, BAD_TABLE, BAD_WGSL, UNREADABLE_CONTENT,
};
use super::{Diagnostic, Report};
use crate::project::Project;
use std::path::Path;

/// Parse an embedded `path:line[:col]: message` prefix when a validator reports
/// a source position inside its string (common for prefab and i18n errors).
fn split_embedded_location(text: &str) -> Option<(String, u32, Option<u32>)> {
    let (head, rest) = text.split_once(':')?;
    if head.is_empty() || head.contains(' ') {
        return None;
    }
    let mut parts = rest.splitn(3, ':');
    let line = parts.next()?.trim().parse::<u32>().ok()?;
    let col = parts.next().and_then(|c| c.trim().parse::<u32>().ok());
    Some((head.to_string(), line, col))
}

/// Resolve a 1-based `(line, col)` for `file` under `root`, optionally locating
/// `needle` (such as a missing translation key, flow node title, or style token).
/// Falls back to `(Some(1), Some(1))` when `file` exists on disk so file-scoped
/// OG9115–OG9118 diagnostics always carry a clickable source location.
fn locate_in_file(root: &Path, file: &str, needle: Option<&str>) -> (Option<u32>, Option<u32>) {
    let path = root.join(file);
    let Ok(src) = std::fs::read_to_string(&path) else {
        return (None, None);
    };
    if let Some(needle) = needle.filter(|n| !n.is_empty()) {
        for (idx, line) in src.lines().enumerate() {
            if let Some(byte_col) = line.find(needle) {
                let col = line[..byte_col].chars().count() as u32 + 1;
                return (Some(idx as u32 + 1), Some(col));
            }
        }
    }
    (Some(1), Some(1))
}

pub(super) fn error_at(
    root: &Path,
    report: &mut Report,
    code: u32,
    mut file: Option<String>,
    needle: Option<&str>,
    message: String,
) {
    let (mut line, mut col) = (None, None);
    if let Some((parsed_file, l, c)) = split_embedded_location(&message) {
        if file.is_none() {
            file = Some(parsed_file);
        }
        line = Some(l);
        col = c.or(Some(1));
    }
    if line.is_none()
        && let Some(ref f) = file
    {
        if let Some((parsed_file, l, c)) = split_embedded_location(f) {
            file = Some(parsed_file);
            line = Some(l);
            col = c.or(Some(1));
        } else {
            (line, col) = locate_in_file(root, f, needle);
        }
    }
    if report
        .diagnostics
        .iter()
        .any(|d| d.file == file && d.line == line && d.col == col && d.message == message)
    {
        return;
    }
    let loc = match (file.as_deref(), line, col) {
        (Some(f), Some(l), Some(c)) => format!("{f}({l},{c})"),
        (Some(f), Some(l), None) => format!("{f}({l},1)"),
        (Some(f), None, _) => f.to_string(),
        (None, _, _) => "project.ts".to_string(),
    };
    report
        .raw
        .push_str(&format!("{loc}: error OG{code}: {message}\n"));
    report.diagnostics.push(Diagnostic {
        file,
        line,
        col,
        code,
        message,
    });
}

/// All content contracts in the project gate. Findings retain cut facts;
/// source/contract failures enter the refusing diagnostics.
/// No cook or gameplay process is started here.
pub(super) fn content_with(
    p: &Project,
    source_project: Option<&og_cook::cook::source_project::Project>,
    source_index: Option<&og_cook::cook::source_index::Index>,
    report: &mut Report,
) -> Vec<serde_json::Value> {
    if !p.manifest {
        return Vec::new();
    }
    match crate::prefab::validate(&p.root) {
        Ok(problems) => {
            for message in problems {
                error_at(&p.root, report, BAD_PREFAB, None, None, message);
            }
        }
        Err(message) => error_at(&p.root, report, BAD_PREFAB, None, None, message),
    }
    match crate::i18n::extract(&p.root) {
        Ok(x) => {
            for (file, message) in x.errors {
                error_at(&p.root, report, BAD_STRINGS, Some(file), None, message);
            }
            if x.keys.values().any(|k| k.text.is_none()) && x.tables.is_empty() {
                error_at(
                    &p.root,
                    report,
                    BAD_STRINGS,
                    Some("project.ts".into()),
                    None,
                    "translations are used but no string table is declared; run `og apply` with `syncStrings`".into(),
                );
            }
            for table in x.tables {
                for key in table.missing {
                    let needle = x
                        .keys
                        .get(&key)
                        .and_then(|k| k.sources.first())
                        .map(|_| key.as_str());
                    error_at(
                        &p.root,
                        report,
                        BAD_STRINGS,
                        Some(table.path.clone()),
                        needle,
                        format!("{}: missing translation `{key}`", table.locale),
                    );
                }
                for (key, arg) in table.unpassed {
                    error_at(
                        &p.root,
                        report,
                        BAD_STRINGS,
                        Some(table.path.clone()),
                        Some(key.as_str()),
                        format!(
                            "{}: `{key}` requires argument {{{arg}}}, absent at a known use",
                            table.locale
                        ),
                    );
                }
            }
        }
        Err(message) => error_at(&p.root, report, BAD_STRINGS, None, None, message),
    }
    let mut findings = Vec::new();
    match og_cook::cook::flow::check_cuts(&p.root) {
        Ok(facts) => {
            for flow in facts["flows"].as_array().into_iter().flatten() {
                for cut in flow["cuts"].as_array().into_iter().flatten() {
                    if let Some(message) = cut["error"].as_str() {
                        let from = cut["from"].as_str().map(|f| format!("title: {f}"));
                        error_at(
                            &p.root,
                            report,
                            BAD_FLOW_CUT,
                            flow["file"].as_str().map(str::to_owned),
                            from.as_deref(),
                            format!("{} -> {}: {message}", cut["from"], cut["to"]),
                        );
                    }
                    findings.push(serde_json::json!({
                        "severity": "info",
                        "code": "flow-cut",
                        "dialogue": flow["dialogue"],
                        "file": flow["file"],
                        "cut": cut,
                    }));
                }
            }
        }
        // Reading the flows reads every declaration: no cut has been looked at.
        Err(message) => error_at(&p.root, report, UNREADABLE_CONTENT, None, None, message),
    }
    validate_tables(&p.root, source_project, source_index, report);
    if let (Some(project), Some(index)) = (source_project, source_index) {
        validate_wgsl(&p.root, project, index, report);
    }
    findings
}

/// Compiles the WGSL that content declares (`OG9125`), which a cook would
/// refuse only after everything else it makes.
fn validate_wgsl(
    root: &Path,
    project: &og_cook::cook::source_project::Project,
    index: &og_cook::cook::source_index::Index,
    report: &mut Report,
) {
    let mut evaluator = og_cook::cook::source_content::Evaluator::default();
    let written = ["shader", "post", "ui-material", "model"];
    let entries = index.entries.values();
    for entry in entries.filter(|e| written.contains(&e.factory.as_str())) {
        // What cannot be read has been said (`OG9124`).
        let Ok(content) = evaluator.evaluate(root, project, entry, &Default::default(), None)
        else {
            continue;
        };
        for e in og_cook::cook::check_wgsl(&content) {
            let holds = |file: &&str| {
                let text = std::fs::read_to_string(root.join(file));
                (e.line.as_ref()).is_some_and(|l| text.is_ok_and(|t| t.contains(l)))
            };
            let file = content.files().find(holds).unwrap_or(&entry.file);
            let message = format!("{}: {}", entry.id, e.message);
            let file = Some(file.to_owned());
            error_at(root, report, BAD_WGSL, file, e.line.as_deref(), message);
        }
    }
}

/// Evaluate all `file.table` declarations and validate unique row IDs,
/// component schemas, and cross-table `TableRow` references without running
/// full asset cooking (`OG9122`).
fn validate_tables(
    root: &Path,
    preloaded_project: Option<&og_cook::cook::source_project::Project>,
    preloaded_index: Option<&og_cook::cook::source_index::Index>,
    report: &mut Report,
) {
    use og_cook::cook::{
        source_content::Evaluator, source_index::Index, source_project::Project as SourceProject,
        source_records::Records,
    };
    use std::collections::{BTreeMap, BTreeSet};

    let owned_project;
    let project = match preloaded_project {
        Some(p) => p,
        None => {
            let Ok(p) = SourceProject::open(root) else {
                return;
            };
            owned_project = p;
            &owned_project
        }
    };
    let owned_index;
    let index = match preloaded_index {
        Some(i) => i,
        None => {
            let Ok(i) = Index::open(root, project) else {
                return;
            };
            owned_index = i;
            &owned_index
        }
    };
    let table_entries: Vec<_> = index
        .entries
        .values()
        .filter(|e| e.factory == "table")
        .collect();
    if table_entries.is_empty() {
        return;
    }
    let records = match Records::open(root, project) {
        Ok(r) => r,
        Err(e) => {
            error_at(root, report, BAD_TABLE, Some("project.ts".into()), None, e);
            return;
        }
    };
    let mut evaluator = Evaluator::default();
    let mut evaluated = Vec::new();
    let mut row_ids: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for entry in &table_entries {
        let contextual = records
            .contexts
            .get(&entry.module)
            .and_then(|c| c.schema("table"));
        match evaluator.evaluate(root, project, entry, &BTreeMap::new(), contextual) {
            Ok(content) => {
                let Ok(json) = content.data().decode::<serde_json::Value>() else {
                    continue;
                };
                let value = json.get("value").unwrap_or(&json);
                let mut ids = BTreeSet::new();
                if let Some(rows) = value.get("rows").and_then(|v| v.as_array()) {
                    for (idx, row) in rows.iter().enumerate() {
                        let id = row.get("id").and_then(|v| v.as_str()).unwrap_or("");
                        if id.is_empty() {
                            error_at(
                                root,
                                report,
                                BAD_TABLE,
                                Some(entry.file.clone()),
                                None,
                                format!("{}: row {idx} has an empty id", entry.id),
                            );
                        } else if !ids.insert(id.to_owned()) {
                            error_at(
                                root,
                                report,
                                BAD_TABLE,
                                Some(entry.file.clone()),
                                Some(id),
                                format!("{}: duplicate row id '{id}'", entry.id),
                            );
                        }
                    }
                }
                row_ids.insert(entry.id.clone(), ids);
                evaluated.push((entry, value.clone()));
            }
            Err(diag) => {
                error_at(
                    root,
                    report,
                    BAD_TABLE,
                    Some(format!(
                        "{}:{}:{}",
                        diag.file, diag.location.line, diag.location.column
                    )),
                    None,
                    diag.message,
                );
            }
        }
    }
    // Cross-table TableRow reference integrity check.
    for (entry, value) in &evaluated {
        let Some(record_name) = value.get("record").and_then(|v| v.as_str()) else {
            continue;
        };
        let declared = records.declarations.get(record_name);
        // The engine's own records (og.Spot) are declared in no schema file.
        let builtin = og_records::RECORDS.iter().find(|r| r.schema == record_name);
        if declared.is_none() && builtin.is_none() {
            error_at(
                root,
                report,
                BAD_TABLE,
                Some(entry.file.clone()),
                Some(record_name),
                format!(
                    "{}: record '{record_name}' is not declared in project.schemas",
                    entry.id
                ),
            );
            continue;
        }
        let Some(rows) = value.get("rows").and_then(|v| v.as_array()) else {
            continue;
        };
        for row in rows {
            let row_id = row.get("id").and_then(|v| v.as_str()).unwrap_or("");
            let Some(values) = row.get("values").and_then(|v| v.as_object()) else {
                continue;
            };
            for (field, val) in values {
                let is_table_row = builtin.is_some_and(|r| {
                    r.fields
                        .iter()
                        .any(|f| f.name == field && f.column == "TableRow")
                }) || declared.is_some_and(|decl| {
                    decl.record
                        .fields
                        .iter()
                        .any(|f| f.name == *field && f.kind == "TableRow")
                        || ["", "/items"].iter().any(|of| {
                            decl.schema
                                .pointer(&format!("/properties/{field}{of}/x-og-handle-column"))
                                .and_then(|v| v.as_str())
                                == Some("TableRow")
                        })
                });
                if !is_table_row {
                    continue;
                }
                let items: Vec<&serde_json::Value> = if let Some(arr) = val.as_array() {
                    arr.iter().collect()
                } else {
                    vec![val]
                };
                for item in items {
                    let Some(target_row) = item.get("row").and_then(|v| v.as_str()) else {
                        continue;
                    };
                    let target_table = item
                        .get("table")
                        .and_then(|t| t.get("$ogRef"))
                        .and_then(|v| v.as_str())
                        .unwrap_or(&entry.id);
                    if !row_ids
                        .get(target_table)
                        .is_some_and(|ids| ids.contains(target_row))
                    {
                        error_at(
                            root,
                            report,
                            BAD_TABLE,
                            Some(entry.file.clone()),
                            Some(target_row),
                            format!(
                                "{}: row '{row_id}' field '{field}' references missing row '{target_row}' in table '{target_table}'",
                                entry.id
                            ),
                        );
                    }
                }
            }
        }
    }
}

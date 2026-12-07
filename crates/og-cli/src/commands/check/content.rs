//! Project content contract validation (`OG9115`–`OG9118`): prefabs,
//! styles, translations, and flow cuts, with clickable source locations.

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

/// Resolve a content identity (such as a style id returned by `style::validate_project`)
/// to its project-relative source file path when indexed.
fn content_file(root: &Path, id: &str) -> String {
    if root.join(id).is_file() {
        return id.to_string();
    }
    if let Ok(project) = og_cook::cook::source_project::Project::open(root)
        && let Ok(index) = og_cook::cook::source_index::Index::open(root, &project)
        && let Some(entry) = index.entries.get(id)
    {
        let module_root = &project.modules[&entry.module].root;
        let rel = if module_root == "." || module_root.is_empty() {
            entry.file.clone()
        } else {
            format!("{}/{}", module_root.trim_end_matches('/'), entry.file)
        };
        return rel;
    }
    id.to_string()
}

/// All content contracts in the project gate. Findings retain cut facts;
/// source/contract failures enter the refusing diagnostics.
/// No cook or gameplay process is started here.
pub fn content(p: &Project, report: &mut Report) -> Vec<serde_json::Value> {
    if !p.manifest {
        return Vec::new();
    }
    match crate::prefab::validate(&p.root) {
        Ok(problems) => {
            for message in problems {
                error_at(&p.root, report, 9115, None, None, message);
            }
        }
        Err(message) => error_at(&p.root, report, 9115, None, None, message),
    }
    match crate::style::validate_project(&p.root) {
        Ok(problems) => {
            for (id, message) in problems {
                let file = content_file(&p.root, &id);
                let token = message
                    .split('\'')
                    .nth(1)
                    .or_else(|| message.split('`').nth(1))
                    .map(str::to_owned);
                error_at(&p.root, report, 9116, Some(file), token.as_deref(), message);
            }
        }
        Err(message) => error_at(&p.root, report, 9116, None, None, message),
    }
    match crate::i18n::extract(&p.root) {
        Ok(x) => {
            for (file, message) in x.errors {
                error_at(&p.root, report, 9117, Some(file), None, message);
            }
            if x.keys.values().any(|k| k.text.is_none()) && x.tables.is_empty() {
                error_at(
                    &p.root,
                    report,
                    9117,
                    Some("project.ts".into()),
                    None,
                    "translations are used but no string table is declared; run `og add strings --sync`".into(),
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
                        9117,
                        Some(table.path.clone()),
                        needle,
                        format!("{}: missing translation `{key}`", table.locale),
                    );
                }
                for (key, arg) in table.unpassed {
                    error_at(
                        &p.root,
                        report,
                        9117,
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
        Err(message) => error_at(&p.root, report, 9117, None, None, message),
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
                            9118,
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
        Err(message) => error_at(&p.root, report, 9118, None, None, message),
    }
    findings
}

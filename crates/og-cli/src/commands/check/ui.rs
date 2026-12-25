//! UI checks run by `og check`: Tailwind class resolution (OG9105), looks
//! written outside the skin (OG9111) and missing companion declarations
//! (OG9106).

use super::*;

/// The theme's names a class may end in (colours, radii, shadows, type
/// steps…, and the pack's images), for [`nearest_class`].
fn theme_names(pack: &og_ui::pack::Pack) -> Vec<String> {
    let theme = pack.theme();
    let mut out: Vec<String> = [
        "colors",
        "radius",
        "shadow",
        "insetShadow",
        "textShadow",
        "fontSize",
        "tracking",
        "leading",
        "blur",
        "fontWeight",
        "fontFamily",
        "duration",
        "ease",
    ]
    .iter()
    .filter_map(|k| theme.get(*k)?.as_object())
    .flat_map(|m| m.keys().cloned())
    .collect();
    out.extend(pack.images().keys().cloned());
    out.sort();
    out.dedup();
    out
}

/// The class nearest an unknown one that resolves: its utility with the
/// name after one of its `-`s replaced by the theme's name nearest it
/// (two edits at most), under the same variants. `og check` names it.
fn nearest_class(
    class: &str,
    names: &[String],
    classes: &mut og_ui::classes::Classes,
) -> Option<String> {
    let cut = class.rfind(':').map_or(0, |i| i + 1);
    let (variants, utility) = class.split_at(cut);
    let edits = |a: &str, b: &str| -> usize {
        let b: Vec<char> = b.chars().collect();
        let mut row: Vec<usize> = (0..=b.len()).collect();
        for (i, ca) in a.chars().enumerate() {
            let mut prev = row[0];
            row[0] = i + 1;
            for (j, cb) in b.iter().enumerate() {
                let next = (row[j + 1] + 1)
                    .min(row[j] + 1)
                    .min(prev + usize::from(ca != *cb));
                prev = row[j + 1];
                row[j + 1] = next;
            }
        }
        row[b.len()]
    };
    let mut best: Option<(usize, String)> = None;
    for (i, _) in utility.match_indices('-') {
        let (prefix, rest) = (&utility[..i], &utility[i + 1..]);
        for n in names {
            let d = edits(rest, n);
            if d == 0 || d > 2 || best.as_ref().is_some_and(|(b, _)| *b <= d) {
                continue;
            }
            let candidate = format!("{variants}{prefix}-{n}");
            if classes.unknown(&candidate).is_empty() {
                best = Some((d, candidate));
            }
        }
    }
    best.map(|(_, c)| c)
}

fn class_resolver(pack: &og_ui::pack::Pack) -> Result<og_ui::classes::Classes, String> {
    use og_ui::classes::{Classes, nine_slice};
    let (mut classes, _) = Classes::new(Some(&pack.theme_json()))?;
    classes.set_effects(pack, |_| None, |_| None);
    classes.set_images(
        pack.images()
            .iter()
            .map(|(n, i)| (n.clone(), nine_slice(i, 0)))
            .collect(),
    );
    Ok(classes)
}

/// Check against the engine's built-in Tailwind design tokens using the same
/// class resolver as runtime rather than a parallel parser contract.
pub(super) fn unknown_classes(p: &Project, report: &mut Report) {
    let mut files = Vec::new();
    crate::project::sources(p.entry.parent().unwrap_or(&p.root), &mut files);
    crate::project::sources(&p.root.join("assets/ui"), &mut files);
    files.retain(|f| {
        f.extension()
            .is_some_and(|e| matches!(e.to_str(), Some("tsx" | "jsx" | "ts")))
    });
    files.sort();
    files.dedup();
    if files.is_empty() {
        return;
    }
    let pack = og_ui::pack::Pack::default_pack();
    let Ok(mut classes) = class_resolver(&pack) else {
        return;
    };
    let names = theme_names(&pack);
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let file = typescript_path(path.strip_prefix(&p.root).unwrap_or(&path));
        let found =
            nsh_jsx::unknown_classes_with(&path.to_string_lossy(), &text, |s| classes.unknown(s));
        let mut tell = |u: &nsh_jsx::UnknownClass, code: u32, message: String| {
            report.raw.push_str(&format!(
                "{file}({},{}): error OG{code}: {message}\n",
                u.line, u.column
            ));
            report.diagnostics.push(Diagnostic {
                file: Some(file.clone()),
                line: Some(u.line as u32),
                col: Some(u.column as u32),
                code,
                message,
            });
        };
        for u in found {
            let message = match nearest_class(&u.class, &names, &mut classes) {
                Some(near) => format!("unknown class `{}`: use `{near}`", u.class),
                None => format!("unknown class `{}`", u.class),
            };
            tell(&u, UNKNOWN_CLASS, message);
        }
        if nsh_jsx::writes_skin(&path.to_string_lossy(), &text) {
            continue;
        }
        for u in
            nsh_jsx::unknown_classes_with(&path.to_string_lossy(), &text, |s| classes.paints(s))
        {
            let message = format!(
                "`{}` is a look, which the skin says: write it in a part of the skin given to setSkin and name the part here (`part=\"…\"`)",
                u.class
            );
            tell(&u, LOOK, message);
        }
    }
}

/// The diagnostic code of an unknown class in a game's TSX.
const UNKNOWN_CLASS: u32 = 9105;

/// The diagnostic code of a class that paints, written outside a skin.
const LOOK: u32 = 9111;

/// The diagnostic code of a string table a source imports that is not there.
const MISSING_TABLE: u32 = 9106;

/// Companion locale string table imports (`*.strings.ts`) parsed via `oxc_parser`,
/// each with its 1-based line and column.
fn table_imports(path: &Path, text: &str) -> Vec<(u32, u32, String)> {
    let alloc = oxc_allocator::Allocator::default();
    let source_type = oxc_span::SourceType::from_path(path).unwrap_or_else(|_| {
        if path.extension().and_then(|e| e.to_str()) == Some("tsx") {
            oxc_span::SourceType::tsx()
        } else {
            oxc_span::SourceType::ts()
        }
    });
    let parsed = oxc_parser::Parser::new(&alloc, text, source_type).parse();
    let mut out = Vec::new();
    for stmt in &parsed.program.body {
        let oxc_ast::ast::Statement::ImportDeclaration(decl) = stmt else {
            continue;
        };
        let Some(spec) = decl.source.value.as_str() else {
            continue;
        };
        if !spec.ends_with(".strings.ts") {
            continue;
        }
        let offset = (decl.source.span.start as usize).min(text.len());
        let prefix = &text[..offset];
        let line = prefix.bytes().filter(|&b| b == b'\n').count() as u32 + 1;
        let col = prefix
            .rsplit_once('\n')
            .map_or(prefix.len(), |(_, tail)| tail.len()) as u32
            + 1;
        out.push((line, col, spec.to_owned()));
    }
    out
}

/// Each companion a TS or TSX source under `dirs` imports relatively that does
/// not exist: an error naming the importer. The cook fails the whole asset
/// that bundles it (every component's table with it), so a bad import stops
/// at its author's check instead.
pub(super) fn missing_tables(root: &Path, files: &[(PathBuf, String)], report: &mut Report) {
    for (path, text) in files {
        let dir = path.parent().unwrap_or(root);
        for (line, col, spec) in table_imports(path, text) {
            if !spec.starts_with('.') || dir.join(&spec).is_file() {
                continue;
            }
            let file = typescript_path(path.strip_prefix(root).unwrap_or(path));
            let message = format!(
                "`{spec}` does not exist relative to this file: import a typed locale declaration under content/"
            );
            report.raw.push_str(&format!(
                "{file}({line},{col}): error OG{MISSING_TABLE}: {message}\n"
            ));
            report.diagnostics.push(Diagnostic {
                file: Some(file),
                line: Some(line),
                col: Some(col),
                code: MISSING_TABLE,
                message,
            });
        }
    }
}

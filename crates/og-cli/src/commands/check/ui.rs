//! UI checks run by `og check`: Tailwind class resolution (OG9105) and
//! missing companion declarations (OG9106).

use super::*;

/// The theme's names a class may end in (colours, radii, shadows, type
/// steps…, and the pack's images), for [`nearest_class`].
fn theme_names(pack: &og_ui_next::pack::Pack) -> Vec<String> {
    use og_ui_next::pack::Scheme;
    let theme = pack.theme(Scheme::Dark);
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
    out.extend(
        Scheme::ALL
            .iter()
            .flat_map(|s| pack.images(*s).keys().cloned()),
    );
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
    classes: &mut og_ui_next::classes::Classes,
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

fn class_resolver(pack: &og_ui_next::pack::Pack) -> Result<og_ui_next::classes::Classes, String> {
    use og_ui_next::{
        classes::{Classes, nine_slice},
        pack::Scheme,
    };
    let (mut classes, _) = Classes::new(Some(&pack.theme_json(Scheme::Dark)))?;
    classes.set_variants(pack.variants().clone());
    classes.set_effects(pack, Scheme::Dark, |_| None, |_| None);
    classes.set_images(
        [Scheme::Light, Scheme::Dark]
            .into_iter()
            .flat_map(|s| {
                pack.images(s)
                    .iter()
                    .map(|(n, i)| (n.clone(), nine_slice(i, 0)))
            })
            .collect(),
    );
    Ok(classes)
}

/// The default layer and the exact pack ID declared by the active look.
fn project_style_layers(project_root: &Path) -> Result<Vec<og_ui_next::pack::Layer>, ()> {
    use og_ui_next::pack::Layer;
    let mut layers = vec![Layer::default_pack()];
    let look_style = og_cook::cook::look::project_ui_style(project_root).map_err(|_| ())?;
    if let Some(style_id) = look_style.as_deref() {
        let mut styles = og_cook::cook::ui_packs::project_styles(project_root).map_err(|_| ())?;
        layers.push(styles.remove(style_id).ok_or(())?.layer);
    }
    Ok(layers)
}

/// Check against the default pack under the project look's theme/style and the
/// game's own pack, using the same class resolver as runtime rather than a
/// parallel parser contract.
pub(super) fn unknown_classes(p: &Project, report: &mut Report) {
    // The game's code and its UI components, where the template's
    // tsconfig reads TSX.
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
    let Ok(layers) = project_style_layers(&p.root) else {
        // The cook refuses the malformed pack/theme and says why.
        return;
    };
    let pack = og_ui_next::pack::Pack::new(&layers);
    let Ok(mut classes) = class_resolver(&pack) else {
        return;
    };
    let names = theme_names(&pack);
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let file = typescript_path(path.strip_prefix(&p.root).unwrap_or(&path));
        // A `definePrimitive` slot's default classes resolve like any
        // class (`crate::ui_slots`), in `.ts` files too.
        for slot in crate::ui_slots::declared(&path, &text) {
            let Some((class, at)) = slot.class else {
                continue;
            };
            for u in classes.unknown(&class) {
                let off = at as usize + class.find(&u).unwrap_or(0);
                let before = &text[..off.min(text.len())];
                let line = before.matches('\n').count() as u32 + 1;
                let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) as u32 + 1;
                let near = nearest_class(&u, &names, &mut classes)
                    .map_or(String::new(), |n| format!(": use `{n}`"));
                let message = format!(
                    "unknown class `{u}` in the default classes of slot `{}`{near}",
                    slot.key
                );
                report.raw.push_str(&format!(
                    "{file}({line},{col}): error OG{UNKNOWN_CLASS}: {message}\n"
                ));
                report.diagnostics.push(Diagnostic {
                    file: Some(file.clone()),
                    line: Some(line),
                    col: Some(col),
                    code: UNKNOWN_CLASS,
                    message,
                });
            }
        }
        if path.extension().is_some_and(|e| e == "ts") {
            continue;
        }
        let found =
            nsh_jsx::unknown_classes_with(&path.to_string_lossy(), &text, |s| classes.unknown(s));
        for u in found {
            let message = match nearest_class(&u.class, &names, &mut classes) {
                Some(near) => format!("unknown class `{}`: use `{near}`", u.class),
                None => format!("unknown class `{}`", u.class),
            };
            report.raw.push_str(&format!(
                "{file}({},{}): error OG{UNKNOWN_CLASS}: {message}\n",
                u.line, u.column
            ));
            report.diagnostics.push(Diagnostic {
                file: Some(file.clone()),
                line: Some(u.line as u32),
                col: Some(u.column as u32),
                code: UNKNOWN_CLASS,
                message,
            });
        }
    }
}

/// The diagnostic code of an unknown class in a game's TSX.
const UNKNOWN_CLASS: u32 = 9105;

/// The diagnostic code of a string table a source imports that is not there.
const MISSING_TABLE: u32 = 9106;

/// Companion declarations a source imports for their effect (locale TS tables
/// or the not-yet-migrated built-in particle documents),
/// each with its 1-based line and column.
fn table_imports(text: &str) -> Vec<(u32, u32, &str)> {
    let mut out = Vec::new();
    for (i, line) in text.lines().enumerate() {
        // A statement, not an import a comment or a string quotes.
        let Some(stmt) = line.trim_start().strip_prefix("import") else {
            continue;
        };
        let mut rest = stmt.trim_start();
        // A default import of the table (`import strings from "./x.en.strings.ts"`).
        if !rest.starts_with(['"', '\''])
            && let Some(at) = rest.find(" from ")
        {
            rest = rest[at + " from ".len()..].trim_start();
        }
        let Some(quote) = rest.chars().next().filter(|c| *c == '"' || *c == '\'') else {
            continue;
        };
        let body = &rest[1..];
        let Some(end) = body.find(quote) else {
            continue;
        };
        let spec = &body[..end];
        if spec.ends_with(".ogt") || spec.ends_with(".strings.ts") {
            let col = line.len() - rest.len() + 1;
            out.push((i as u32 + 1, col as u32 + 1, spec));
        }
    }
    out
}

/// Each companion a TS or TSX source under `dirs` imports relatively that does
/// not exist: an error naming the importer. The cook fails the whole asset
/// that bundles it (every component's table with it), so a bad import stops
/// at its author's check instead.
pub(super) fn missing_tables(root: &Path, dirs: &[PathBuf], report: &mut Report) {
    let mut files = Vec::new();
    for d in dirs {
        crate::project::sources(d, &mut files);
    }
    files.sort();
    files.dedup();
    for path in files {
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let dir = path.parent().unwrap_or(root);
        for (line, col, spec) in table_imports(&text) {
            if !spec.starts_with('.') || dir.join(spec).is_file() {
                continue;
            }
            let file = typescript_path(path.strip_prefix(root).unwrap_or(&path));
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

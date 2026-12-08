//! Optional font coverage resolution for cooked bundles (repertoire & CJK font-pack pruning).

use super::{CookError, Source, source_project};
use std::collections::BTreeSet;

/// Resolve optional font coverage from the project's languages and reached
/// text. Return the same repertoire for the face jobs and the indexes that
/// decide whether to fetch them.
pub(crate) fn fonts(
    sources: &mut Vec<Source>,
    project: &source_project::Project,
    code: &super::CodeGraph,
) -> Result<String, CookError> {
    use icu_properties::{CodePointMapData, props::Script};
    let mut languages: Vec<String> = project
        .input
        .create
        .as_ref()
        .and_then(|c| c.lang.clone())
        .unwrap_or_else(|| vec!["en".into()]);
    languages.extend(
        sources
            .iter()
            .filter(|s| !s.rel.starts_with("@ui/"))
            .filter_map(|s| s.strings.as_ref().map(|t| t.locale.clone())),
    );
    let text = super::font::game_text(sources, &languages, code);
    let repertoire = super::font::repertoire(&text);
    let scripts = CodePointMapData::<Script>::new();
    let mut wanted: BTreeSet<String> = languages
        .iter()
        .filter_map(|l| {
            let mut locale: icu_locale::Locale = l.parse().ok()?;
            icu_locale::LocaleExpander::new_extended().maximize(&mut locale.id);
            locale.id.script.map(|s| s.to_string())
        })
        .collect();
    if wanted
        .iter()
        .any(|s| matches!(s.as_str(), "Hans" | "Hant" | "Jpan" | "Kore"))
    {
        wanted.insert("Hani".into());
    }
    if wanted.contains("Jpan") {
        wanted.extend(["Hira".into(), "Kana".into()]);
    }
    if wanted.contains("Kore") {
        wanted.insert("Hang".into());
    }
    // The scanner supplies the engine's automatic Han coverage, but a
    // project without that language or text must not ship its dictionary
    // and face. Explicitly installed packs have project identities instead.
    if !wanted.contains("Hani") && !text.iter().any(|&c| scripts.get(c) == Script::Han) {
        sources.retain(|s| !s.rel.starts_with("@fonts/"));
    }
    for pack in sources.iter_mut().filter_map(|s| s.font_pack.as_mut()) {
        pack.restrict_coverage(&repertoire);
    }
    Ok(repertoire.into_iter().collect())
}

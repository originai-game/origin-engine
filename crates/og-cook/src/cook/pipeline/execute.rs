use super::*;

pub(crate) fn run(
    p: &Planned,
    options: &CookOptions,
    schemas: &BTreeMap<String, Schema>,
    known: &BTreeSet<String>,
    prefab_texts: &BTreeMap<String, std::sync::Arc<scene::Document>>,
    budgets: &stats::Budgets,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    p.work.as_ref().expect("planned work").cook(
        p,
        &Exec {
            options,
            schemas,
            known,
            prefab_texts,
            budgets,
        },
    )
}

/// The bytes of the asset at `rel` under `assets/` beside `s`.
pub(crate) fn read_sibling_bytes(s: &Source, rel: &str) -> Result<Vec<u8>, String> {
    let root = crate::cook::assets_root(s);
    let checked = crate::cook::source_path::checked(&root, rel)
        .map_err(|e| format!("'{rel}' is not a valid path under assets/: {e}"))?;
    std::fs::read(checked).map_err(|e| format!("{e}"))
}

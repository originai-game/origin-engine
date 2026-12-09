//! Single-file API reference index (`packages/knowledge/api.tsv`): every
//! public IDL module and item produces a clean, self-contained entry with zero
//! HTML anchors or `.md#` links, internal modules stay excluded, and
//! `SearchIndex` round-trips losslessly through `to_text` / `from_text`.

use std::path::{Path, PathBuf};

fn idl_path() -> PathBuf {
    match std::env::var("OG_API_TEST_IDL") {
        Ok(p) => PathBuf::from(p),
        Err(_) => Path::new(env!("CARGO_MANIFEST_DIR")).join("../og-api/api"),
    }
}

#[test]
fn every_idl_item_span_resolves_and_entries_contain_no_wiki_markup() {
    let api = og_idl::read(&idl_path()).unwrap_or_else(|e| panic!("{e}"));
    let entries = og_idl::api_entries(&api);
    assert!(entries.len() > 500, "only {} entries", entries.len());

    let mut checked = 0usize;
    for m in &api.modules {
        assert!(
            m.line >= 1 && m.line <= api.source.len(),
            "module {} line {} out of range",
            m.name,
            m.line
        );
        let has_module = entries
            .iter()
            .any(|e| e.kind == "module" && e.name == m.name);
        if m.visibility == og_idl::model::Visibility::Internal {
            assert!(
                !has_module,
                "internal module {} should not appear in public API entries",
                m.name
            );
            assert!(
                !entries.iter().any(|e| e.module == m.name),
                "internal module {} leaked items into public API entries",
                m.name
            );
            continue;
        }
        assert!(has_module, "missing module entry for {}", m.name);

        for item in &m.items {
            let line = match item {
                og_idl::model::Item::Fn(x) => x.line,
                og_idl::model::Item::Value(x) => x.line,
                og_idl::model::Item::Column(x) => x.line,
                og_idl::model::Item::Const(x) => x.line,
                og_idl::model::Item::Handle(x) => x.line,
                og_idl::model::Item::Struct(x) => x.line,
                og_idl::model::Item::Enum(x) => x.line,
                og_idl::model::Item::Union(x) => x.line,
                og_idl::model::Item::Interface(x) => x.line,
                og_idl::model::Item::Callback(x) => x.line,
                og_idl::model::Item::Record(x) => x.line,
            };
            assert!(
                line >= m.line && line <= api.source.len(),
                "{}.{}: line {line} outside module range",
                m.name,
                item.name()
            );
            checked += 1;
        }
    }
    assert!(checked > 100, "only {checked} IDL items checked");

    for e in &entries {
        assert!(
            !e.body.contains("<a id="),
            "{}: leaked HTML anchor in entry body",
            e.name
        );
        assert!(
            !e.body.contains(".md#"),
            "{}: leaked relative wiki .md# link in entry body",
            e.name
        );
        assert!(
            !e.body.contains("<sub>Module `"),
            "{}: leaked raw IDL module citation",
            e.name
        );
        assert!(
            !e.body.contains("Binding symbol `"),
            "{}: leaked internal binding symbol line",
            e.name
        );
        assert!(
            !e.body.contains("```rust\n"),
            "{}: leaked raw Rust IDL quote block",
            e.name
        );
    }
}

#[test]
fn search_index_round_trips_losslessly_with_inline_bodies() {
    let api = og_idl::read(&idl_path()).unwrap_or_else(|e| panic!("{e}"));
    let entries = og_idl::api_entries(&api);
    let built = og_idl::search::SearchIndex::build(&entries);
    let serialized = built.to_text();
    let parsed =
        og_idl::search::SearchIndex::from_text(&serialized).expect("parse serialized api.tsv");
    assert_eq!(parsed.docs.len(), built.docs.len());
    assert_eq!(parsed.terms.len(), built.terms.len());
    assert_eq!(parsed, built);
}

use super::content::error_at;
use super::*;

fn empty_report() -> Report {
    Report {
        tool: "tsrs",
        version: "test".into(),
        config: "tsconfig.json".into(),
        ms: 0.0,
        diagnostics: Vec::new(),
        raw: String::new(),
    }
}

#[test]
fn error_at_resolves_line_and_col_for_og9115_through_og9118() {
    let dir = std::env::temp_dir().join(format!("og-check-loc-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("content/strings")).unwrap();
    std::fs::write(
        dir.join("content/strings/ui.en.ts"),
        "export default {\n  play: \"Play\",\n  greet: \"Hi {name}\",\n};\n",
    )
    .unwrap();

    let mut report = empty_report();
    // Embedded path:line:col message (e.g. prefab OG9115).
    error_at(
        &dir,
        &mut report,
        9115,
        None,
        None,
        "content/prefabs/hero.ts:12:4: orphaned override".into(),
    );
    // Needle lookup in file on disk (e.g. i18n OG9117).
    error_at(
        &dir,
        &mut report,
        9117,
        Some("content/strings/ui.en.ts".into()),
        Some("greet"),
        "en: `greet` requires argument {name}".into(),
    );
    assert_eq!(report.diagnostics.len(), 2);
    assert_eq!(
        (
            report.diagnostics[0].file.as_deref(),
            report.diagnostics[0].line,
            report.diagnostics[0].col
        ),
        (Some("content/prefabs/hero.ts"), Some(12), Some(4))
    );
    assert_eq!(
        (
            report.diagnostics[1].file.as_deref(),
            report.diagnostics[1].line,
            report.diagnostics[1].col
        ),
        (Some("content/strings/ui.en.ts"), Some(3), Some(3))
    );
    assert!(
        report
            .raw
            .contains("content/strings/ui.en.ts(3,3): error OG9117:")
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn run_incremental_checks_code_contracts_like_og_check() {
    let dir = std::env::temp_dir().join(format!("og-check-dev-parity-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("src")).unwrap();
    std::fs::write(
        dir.join("src/main.ts"),
        "let leakyCounter = 0;\nexport function tick() { leakyCounter += 1; }\n",
    )
    .unwrap();
    let project = Project::open(&dir.join("src/main.ts")).unwrap();
    let mut report = empty_report();
    let _ = run_incremental(&project, &mut report);
    assert!(
        report.diagnostics.iter().any(|d| d.code == 9101),
        "expected OG9101 module state diagnostic, got {:?}",
        report.diagnostics
    );
    let _ = std::fs::remove_dir_all(&dir);
}

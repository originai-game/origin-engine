//! `og check [project|entry|tsconfig] [--json] [--checkers N] [--tool tsrs|tsgo]`:
//! the static/code and content contract gate, with diagnostics as values.
//! Prefabs, styles and translations are checked without running gameplay.
//! Footage cuts report facts, never taste thresholds.
//!
//! The checker is tsrs (the Rust port of TypeScript 7), a pinned binary run
//! as a child process, never linked: an upgrade is a new pinned binary, not
//! a rebuilt engine (docs/ci.md §Toolchain). It is found in
//! this order: `OG_TSRS` (a file), `node_modules/@tsrs/<platform>/tsrs`
//! beside the engine package (its `optionalDependencies`), `tsrs` on `PATH`
//! (`scripts/install-tools.sh`). Without one (Windows, Intel macOS) the
//! check falls back to tsgo, `bun x --package typescript@TSGO_VERSION tsc`,
//! and says so; both report through the same parser and the same JSON.
//! An install of it that bun x left incomplete (an interrupted install) is
//! an error naming the directory and the fix, found before tsgo runs
//! (`tsgo_install`) or read from tsgo's panic, never a Go stack trace.
//!
//! Projects check isolated module configurations under `.og/types/author/`,
//! extending their own `tsconfig.json` or using the template's options. The engine
//! resolves as a package either way: through the link `og` keeps in the
//! project's `node_modules` (project::LINK), by the package's `exports`
//! (`moduleResolution "bundler"`), so no configuration names an engine
//! file. A bare entry (no og-project.json) is checked alone with the same
//! options where a `node_modules` above it resolves the engine (an engine
//! checkout's own link), and refused elsewhere.
//!
//! The run is `-p <config> --noEmit --pretty false --checkers N` in the
//! project directory, with compiler-owned incremental state under `.og/check`
//! when available. A per-config file lock serializes its readers/writers;
//! `OG_SESSION=0` and the cancellable dev checks stay stateless.
//! N is `min(4, cores)` unless `--checkers` or `OG_CHECKERS` say otherwise.
//! Exit status 0 is clean; 1 to 4 is a finished check whose
//! diagnostics are on stdout; anything else, a signal, or a non-zero
//! status with nothing parsed, is the checker failing, never "no errors".
//!
//! `og run`, `og test` and `og build` check before they bundle (`gate`),
//! and stop on a type error unless `--no-check`; `og dev` checks each
//! rebuild beside the bundle and reports without refusing the reload.

use crate::project::{self, Project, typescript_path};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode, Stdio};
use std::time::Instant;

mod fields;

/// The TypeScript (tsgo) version tsrs is held to
/// (`scripts/tsrs-diff.sh` reads it here) and the fallback where tsrs has
/// no package (Windows, Intel macOS).
pub const TSGO_VERSION: &str = "7.0.2";

/// The template's compiler options: the options of a project without a
/// tsconfig.json of its own.
const TEMPLATE_TSCONFIG: &str = include_str!("../../../../packages/create/template/tsconfig.json");

const USAGE: &str = "usage: og check [project|entry|tsconfig.json] [--json] [--checkers N] [--tool tsrs|tsgo] [--require-checked]";

mod tsgo;
mod ui;
pub(crate) use tsgo::settled_tsgo_fault;
pub use tsgo::{Checker, NO_TSRS, Tool, default_checkers, locate_tsrs, platform};
use ui::{missing_tables, unknown_classes};

/// One diagnostic, as the checker printed it.
#[derive(Clone, Debug, PartialEq)]
pub struct Diagnostic {
    /// Relative to the project directory, as printed; none for a global one.
    pub file: Option<String>,
    /// 1-based.
    pub line: Option<u32>,
    pub col: Option<u32>,
    pub code: u32,
    /// The message, its continuation lines joined with `\n`.
    pub message: String,
}

/// What one check found.
#[derive(Clone, Debug)]
pub struct Report {
    pub tool: &'static str,
    pub version: String,
    /// The configuration checked, relative to the project directory.
    pub config: String,
    pub ms: f64,
    pub diagnostics: Vec<Diagnostic>,
    /// The checker's stdout, for the text mode (editor-clickable lines).
    pub raw: String,
}

/// What is checked: a configuration, run from a directory.
#[derive(Clone, Debug)]
pub struct Target {
    pub root: PathBuf,
    pub config: PathBuf,
}

impl Target {
    fn display_config(&self) -> String {
        typescript_path(self.config.strip_prefix(&self.root).unwrap_or(&self.config))
    }

    /// Refresh module-local declarations before any project check, including
    /// run/build gates and dev reloads. Bare entries keep their single target.
    pub fn all(p: &Project) -> Result<Vec<Target>, String> {
        if p.manifest {
            crate::author_types::ensure(&p.root)
        } else {
            Ok(vec![Self::of(p)?])
        }
    }

    /// A tsconfig file, or a directory holding `tsconfig.json`, as is.
    pub fn config(path: &Path) -> Result<Target, String> {
        let config = if path.is_dir() {
            path.join("tsconfig.json")
        } else {
            path.to_path_buf()
        };
        let config = config
            .canonicalize()
            .map_err(|e| format!("{}: {e}", config.display()))?;
        Ok(Target {
            root: config.parent().unwrap_or(Path::new(".")).to_path_buf(),
            config,
        })
    }

    /// The configuration of a project (see the module doc).
    pub fn of(p: &Project) -> Result<Target, String> {
        let root = PathBuf::from(typescript_path(
            &p.root.canonicalize().unwrap_or_else(|_| p.root.clone()),
        ));
        let own = root.join("tsconfig.json");
        if own.is_file() {
            return Ok(Target { root, config: own });
        }
        // The engine resolves as a package, through the project's link
        // (project::LINK) or one in a node_modules above it (an engine
        // checkout's own). A bare entry has no link of its own.
        if !p.manifest && !root.ancestors().any(|d| d.join(project::LINK).exists()) {
            return Err(format!(
                "{} is in no project (no og-project.json above it): the engine resolves for a type check through a project's {}; check it in a project (og create), or pass --no-check",
                p.entry.display(),
                project::LINK
            ));
        }
        let template: serde_json::Value = serde_json::from_str(TEMPLATE_TSCONFIG)
            .expect("packages/create/template/tsconfig.json");
        let include: Vec<String> = if p.manifest {
            template["include"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|s| s.as_str())
                .map(|s| typescript_path(&root.join(s)))
                .collect()
        } else {
            let entry = p.entry.canonicalize().unwrap_or_else(|_| p.entry.clone());
            vec![typescript_path(&entry)]
        };
        let config = serde_json::json!({ "compilerOptions": template["compilerOptions"], "include": include });
        let dir = p.work_dir();
        std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let path = dir.join("tsconfig.check.json");
        let text = format!(
            "// Written by og check (crates/og-cli/src/check.rs): the type-check configuration\n// of a project without a tsconfig.json, the template's. Do not edit; it is rewritten.\n{}\n",
            serde_json::to_string_pretty(&config).expect("json")
        );
        if std::fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))?;
        }
        Ok(Target { root, config: path })
    }
}

impl Report {
    pub fn combine(
        reports: impl IntoIterator<Item = Result<Self, String>>,
    ) -> Result<Self, String> {
        let mut reports = reports.into_iter();
        let mut report = reports.next().expect("a check has at least one target")?;
        for other in reports {
            let other = other?;
            report.config = "project.ts (isolated module configurations)".into();
            report.ms += other.ms;
            report.diagnostics.extend(other.diagnostics);
            report.raw.push_str(&other.raw);
        }
        Ok(report)
    }

    pub fn ok(&self) -> bool {
        self.diagnostics.is_empty()
    }

    pub fn files(&self) -> usize {
        let mut f: Vec<&str> = self
            .diagnostics
            .iter()
            .filter_map(|d| d.file.as_deref())
            .collect();
        f.sort_unstable();
        f.dedup();
        f.len()
    }

    /// The `check` event: one JSON line.
    pub fn json(&self) -> serde_json::Value {
        serde_json::json!({
            "event": "check",
            "ok": self.ok(),
            "uncheckedCount": 0,
            "tool": self.tool,
            "version": self.version,
            "config": self.config,
            "ms": self.ms,
            "diagnostics": self.diagnostics.iter().map(|d| serde_json::json!({
                "file": d.file, "line": d.line, "col": d.col, "code": d.code, "message": d.message,
            })).collect::<Vec<_>>(),
        })
    }

    /// The short form carried by `og dev`'s reload and `og test`'s result.
    pub fn brief(&self) -> serde_json::Value {
        serde_json::json!({ "ok": self.ok(), "ms": self.ms, "errors": self.diagnostics.len() })
    }

    /// `og check: ok (tsrs, 41 ms)` or `og check: N error(s) in M file(s) (tsrs, 41 ms)`.
    pub fn summary(&self) -> String {
        let what = format!("({}, {:.0} ms)", self.tool, self.ms);
        if self.ok() {
            format!("og check: ok {what}")
        } else {
            format!(
                "og check: {} error(s) in {} file(s) {what}",
                self.diagnostics.len(),
                self.files()
            )
        }
    }
}

/// The check `og run`, `og test` and `og build` make before bundling:
/// prints the diagnostics (the `check` event with `json`) and returns the
/// report; `Err` when no checker could check.
pub fn gate(p: &Project, package: &Path, json: bool) -> Result<Report, String> {
    let (checker, note) = Checker::find(Some(package), None)?;
    if let Some(n) = note {
        eprintln!("og check: {n}");
    }
    let targets = Target::all(p)?;
    let mut report = Report::combine(targets.iter().map(|t| checker.check(t, default_checkers())))?;
    let findings = project_contracts(p, &mut report);
    if json {
        let mut event = report.json();
        event["findings"] = serde_json::json!(findings);
        println!("{event}");
    } else {
        eprint!("{}", report.raw);
        print_findings(&findings, true);
        eprintln!("{}", report.summary());
    }
    Ok(report)
}

/// The directories whose sources a project's check reads.
fn project_dirs(p: &Project) -> Vec<PathBuf> {
    let mut dirs = vec![p.entry.parent().unwrap_or(&p.root).to_path_buf()];
    if p.manifest
        && let Ok(project) = og_cook::cook::source_project::Project::open(&p.root)
    {
        dirs.extend(
            project
                .modules
                .values()
                .map(|m| p.root.join(&m.root).join("src")),
        );
    }
    dirs.sort();
    dirs.dedup();
    dirs
}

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

fn error_at(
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
                error_at(
                    &p.root,
                    report,
                    9116,
                    Some(file),
                    token.as_deref(),
                    message,
                );
            }
        }
        Err(message) => error_at(&p.root, report, 9116, None, None, message),
    }
    match crate::i18n::extract(&p.root) {
        Ok(x) => {
            for (file, message) in x.errors {
                error_at(&p.root, report, 9117, Some(file), None, message);
            }
            if !x.keys.is_empty() && x.tables.is_empty() {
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
                    findings.push(serde_json::json!({"severity":"info", "code":"flow-cut", "dialogue":flow["dialogue"], "file":flow["file"], "cut":cut}));
                }
            }
        }
        Err(message) => error_at(&p.root, report, 9118, None, None, message),
    }
    findings
}

/// Full project code + content contract suite shared by `og check`, `og dev`,
/// `og run`, `og test` and `og build` so dev reloads never silently diverge
/// from the static gate (`OG9101`–`OG9119`).
pub fn run_incremental(p: &Project, report: &mut Report) -> Vec<serde_json::Value> {
    project_contracts(p, report)
}

fn project_contracts(p: &Project, report: &mut Report) -> Vec<serde_json::Value> {
    let dir = p.entry.parent().unwrap_or(&p.root);
    for (file, f) in crate::module_state::check(&p.root, dir) {
        let message = f.message();
        report.raw.push_str(&format!(
            "{file}({},{}): error OG{}: {message}\n",
            f.line,
            f.col,
            crate::module_state::CODE
        ));
        report.diagnostics.push(Diagnostic {
            file: Some(file),
            line: Some(f.line),
            col: Some(f.col),
            code: crate::module_state::CODE,
            message,
        });
    }
    unknown_classes(p, report);
    let dirs = project_dirs(p);
    missing_tables(&p.root, &dirs, report);
    let dirs: Vec<_> = dirs.iter().map(PathBuf::as_path).collect();
    crate::ui_data::check(&p.root, &dirs, report);
    crate::ui_styles::check(&p.root, &dirs, report);
    let assets_ui = p.root.join("assets/ui");
    let mut length_dirs = dirs.clone();
    length_dirs.push(&assets_ui);
    crate::ui_lengths::check(&p.root, &length_dirs, report);
    fields::check(p, report);
    content(p, report)
}

fn print_findings(findings: &[serde_json::Value], to_stderr: bool) {
    for f in findings {
        let text = if f["code"] == "flow-cut" {
            format!("flow cut {}: {}", f["dialogue"], f["cut"])
        } else {
            format!(
                "{}: {}{}",
                f["severity"].as_str().unwrap_or("info"),
                f["message"].as_str().unwrap_or(""),
                f["fix"]
                    .as_str()
                    .map(|fix| format!("; {fix}"))
                    .unwrap_or_default()
            )
        };
        if to_stderr {
            eprintln!("{text}");
        } else {
            println!("{text}");
        }
    }
}

/// `gate`, and `Err` on a type error as well: what stops a bundle.
pub fn require(p: &Project, package: &Path, json: bool) -> Result<Report, String> {
    let report = gate(p, package, json)?;
    if report.ok() {
        Ok(report)
    } else {
        Err(refusal(&report))
    }
}

pub fn refusal(report: &Report) -> String {
    format!(
        "{} error(s) in the check; fix them or pass --no-check",
        report.diagnostics.len()
    )
}

pub fn run(args: &[&str]) -> ExitCode {
    let mut path = ".".to_string();
    let mut json = false;
    let mut checkers = None;
    let mut tool = None;
    let mut i = 0;
    while i < args.len() {
        match args[i] {
            "--json" => json = true,
            "--require-checked" => {} // Type checking never skips a GPU check.
            flag @ ("--checkers" | "--tool") => {
                let Some(v) = args.get(i + 1) else {
                    eprintln!("og check: {flag} needs a value. {USAGE}");
                    return ExitCode::from(2);
                };
                if flag == "--checkers" {
                    match v.parse::<usize>() {
                        Ok(n) if n > 0 => checkers = Some(n),
                        _ => {
                            eprintln!("og check: --checkers takes a number above 0. {USAGE}");
                            return ExitCode::from(2);
                        }
                    }
                } else {
                    tool = match *v {
                        "tsrs" => Some(Tool::Tsrs),
                        "tsgo" => Some(Tool::Tsgo),
                        _ => {
                            eprintln!("og check: --tool is tsrs or tsgo. {USAGE}");
                            return ExitCode::from(2);
                        }
                    };
                }
                i += 1;
            }
            a if a.starts_with('-') => {
                eprintln!("og check: unknown option `{a}`. {USAGE}");
                return ExitCode::from(2);
            }
            a => path = a.to_string(),
        }
        i += 1;
    }
    let fail = |e: String| {
        eprintln!("og check: {e}");
        ExitCode::FAILURE
    };
    let path = Path::new(&path);
    let author_root = crate::author_types::root(path);
    // Standalone configurations stay as is; projects use all isolated modules
    // and still run the same game diagnostics as bare entries.
    let as_config = author_root.is_none()
        && (path.extension().is_some_and(|e| e == "json")
            || (path.is_dir()
                && !path.join("og-project.json").is_file()
                && path.join("tsconfig.json").is_file()));
    let mut project = None;
    let (targets, package) = if as_config {
        let target = match Target::config(path) {
            Ok(t) => t,
            Err(e) => return fail(e),
        };
        let package = project::engine_package(Some(&target.root));
        (vec![target], package)
    } else {
        let path = if path.extension().is_some_and(|e| e == "json") {
            author_root.as_deref().unwrap_or(path)
        } else {
            path
        };
        let p = match Project::open(path) {
            Ok(p) => p,
            Err(e) => return fail(e),
        };
        let package = project::engine_package(Some(&p.root));
        let targets = match Target::all(&p) {
            Ok(t) => t,
            Err(e) => return fail(e),
        };
        project = Some(p);
        (targets, package)
    };
    let (checker, note) = match Checker::find(package.as_deref(), tool) {
        Ok(c) => c,
        Err(e) => return fail(e),
    };
    if let Some(n) = note {
        eprintln!("og check: {n}");
    }
    let mut report = match Report::combine(
        targets
            .iter()
            .map(|target| checker.check(target, checkers.unwrap_or_else(default_checkers))),
    ) {
        Ok(r) => r,
        Err(e) => return fail(e),
    };
    let findings = if let Some(p) = &project {
        project_contracts(p, &mut report)
    } else {
        // A configuration (packages/engine): every source under it, so an
        // engine component's bad import fails the engine's own typecheck.
        let target = &targets[0];
        missing_tables(
            &target.root,
            std::slice::from_ref(&target.root),
            &mut report,
        );
        crate::ui_data::check(&target.root, &[&target.root], &mut report);
        crate::ui_styles::check(&target.root, &[&target.root], &mut report);
        crate::ui_lengths::check(&target.root, &[&target.root], &mut report);
        Vec::new()
    };
    if json {
        let mut event = report.json();
        event["findings"] = serde_json::json!(findings);
        println!("{event}");
    } else {
        print!("{}", report.raw);
        print_findings(&findings, false);
        println!("{}", report.summary());
    }
    if report.ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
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
        let dir = std::env::temp_dir().join(format!(
            "og-check-loc-{}",
            std::process::id()
        ));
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
        assert!(report.raw.contains("content/strings/ui.en.ts(3,3): error OG9117:"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn run_incremental_checks_code_contracts_like_og_check() {
        let dir = std::env::temp_dir().join(format!(
            "og-check-dev-parity-{}",
            std::process::id()
        ));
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
}

//! `og check [project|entry|tsconfig] [--json] [--checkers N] [--tool tsrs|tsgo]`:
//! the static/code and content contract gate, with diagnostics as values.
//! Prefabs, styles and translations are checked without running gameplay.
//! Footage cuts report facts, never taste thresholds.
//!
//! The checker is tsrs (the Rust port of TypeScript 7), a pinned binary run
//! as a child process, never linked: an upgrade is a new pinned binary, not
//! a rebuilt engine. It is found in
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
//! cancellable dev checks stay stateless.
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
use std::process::{Command, Stdio};
use std::time::Instant;

pub(crate) mod codes;
mod content;
mod fields;
mod icons;
mod names;
mod parts;
pub mod system_access;
mod touch;
mod tsgo;
mod ui;

#[cfg(test)]
mod tests;

/// The TypeScript (tsgo) version tsrs is held to
/// (`scripts/tsrs-diff.sh` reads it here) and the fallback where tsrs has
/// no package (Windows, Intel macOS).
pub const TSGO_VERSION: &str = "7.0.2";

/// The template's compiler options: the options of a project without a
/// tsconfig.json of its own.
const TEMPLATE_TSCONFIG: &str =
    include_str!("../../../../../packages/create/template/tsconfig.json");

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
            "// Written by og check (crates/og-cli/src/commands/check/mod.rs): the type-check configuration\n// of a project without a tsconfig.json, the template's. Do not edit; it is rewritten.\n{}\n",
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

    /// Where the first of the engine's own codes is explained, if one was found.
    fn explained(&self) -> String {
        let own = |d: &&Diagnostic| codes::PAGES.iter().any(|(code, _)| *code == d.code);
        self.diagnostics
            .iter()
            .find(own)
            .map_or_else(String::new, |d| {
                format!("; `og api show OG{}` explains the code", d.code)
            })
    }

    /// `og check: ok (tsrs, 41 ms)` or `og check: N error(s) in M file(s) (tsrs, 41 ms)`.
    pub fn summary(&self) -> String {
        let what = format!("({}, {:.0} ms)", self.tool, self.ms);
        if self.ok() {
            format!("og check: ok {what}")
        } else {
            format!(
                "og check: {} error(s) in {} file(s) {what}{}",
                self.diagnostics.len(),
                self.files(),
                self.explained()
            )
        }
    }
}

/// `gate`, routing the `check` event through `ctx.emit_event` (zero direct stdout in MCP/Code Mode).
pub fn gate_with_ctx(
    p: &Project,
    package: &Path,
    ctx: &crate::action::ProjectCtx,
    events: &mut Vec<serde_json::Value>,
) -> Result<Report, String> {
    let (checker, note) = Checker::find(Some(package), None)?;
    if let Some(n) = note {
        eprintln!("og check: {n}");
    }
    let targets = Target::all(p)?;
    let mut report = Report::combine(targets.iter().map(|t| checker.check(t, default_checkers())))?;
    let findings = project_contracts(p, &mut report);
    if ctx.json || !ctx.stream_to_stdout {
        let mut event = report.json();
        event["findings"] = serde_json::json!(findings);
        ctx.emit_event(&event, events);
    } else {
        eprint!("{}", report.raw);
        print_findings(&findings, true);
        eprintln!("{}", report.summary());
    }
    Ok(report)
}

/// `gate_with_ctx`, returning `Err` on diagnostics so callers stop before bundling.
pub fn require_with_ctx(
    p: &Project,
    package: &Path,
    ctx: &crate::action::ProjectCtx,
    events: &mut Vec<serde_json::Value>,
) -> Result<Report, String> {
    let report = gate_with_ctx(p, package, ctx, events)?;
    if report.ok() {
        Ok(report)
    } else {
        Err(refusal(&report))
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
fn project_dirs(
    p: &Project,
    source_project: Option<&og_cook::cook::source_project::Project>,
) -> Vec<PathBuf> {
    let mut dirs = vec![p.entry.parent().unwrap_or(&p.root).to_path_buf()];
    if let Some(project) = source_project {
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

fn read_project_sources(dirs: &[PathBuf]) -> Vec<(PathBuf, String)> {
    let mut files = Vec::new();
    for d in dirs {
        crate::project::sources(d, &mut files);
    }
    files.sort();
    files.dedup();
    files
        .into_iter()
        .filter_map(|path| std::fs::read_to_string(&path).ok().map(|text| (path, text)))
        .collect()
}

/// Full project code + content contract suite shared by `og check`, `og dev`,
/// `og run`, `og test` and `og build` so dev reloads never silently diverge
/// from the static gate ([`codes`]).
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
            codes::MODULE_STATE
        ));
        report.diagnostics.push(Diagnostic {
            file: Some(file),
            line: Some(f.line),
            col: Some(f.col),
            code: codes::MODULE_STATE,
            message,
        });
    }
    let source_project = p
        .manifest
        .then(|| og_cook::cook::source_project::Project::open(&p.root).ok())
        .flatten();
    let source_index = source_project
        .as_ref()
        .and_then(|sp| og_cook::cook::source_index::Index::open(&p.root, sp).ok());
    let dirs = project_dirs(p, source_project.as_ref());
    let cached_sources = read_project_sources(&dirs);
    unknown_classes(p, report);
    missing_tables(&p.root, &cached_sources, report);
    icons::check_files(&p.root, &cached_sources, report);
    parts::check_files(&p.root, &cached_sources, report);
    crate::ui_data::check_files(&p.root, &cached_sources, report);
    crate::ui_styles::check_files(&p.root, &cached_sources, report);
    fields::check(p, report);
    system_access::check_files(&p.root, &cached_sources, report);
    let uses = |sp: &og_cook::cook::source_project::Project| {
        (sp.input.cook.as_ref()).is_some_and(|c| !c.uses.is_empty())
    };
    // What another bundle provides is not declared here.
    let declared = source_index
        .as_ref()
        .filter(|_| !source_project.as_ref().is_some_and(uses));
    names::check_files(&p.root, &cached_sources, declared, report);
    let mut findings =
        content::content_with(p, source_project.as_ref(), source_index.as_ref(), report);
    if source_project
        .as_ref()
        .and_then(|sp| sp.input.create.as_ref())
        .is_some_and(touch::on_a_phone)
    {
        findings.extend(touch::unreached(&cached_sources));
    }
    findings
}

fn format_findings(findings: &[serde_json::Value]) -> String {
    use std::fmt::Write as _;
    let mut out = String::new();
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
        let _ = writeln!(out, "{text}");
    }
    out
}

fn print_findings(findings: &[serde_json::Value], to_stderr: bool) {
    let text = format_findings(findings);
    if to_stderr {
        eprint!("{text}");
    } else {
        print!("{text}");
    }
}

pub fn refusal(report: &Report) -> String {
    format!(
        "{} error(s) in the check; fix them or pass --no-check",
        report.diagnostics.len()
    )
}

use og_core::reflect::source::schemars::{self, JsonSchema};

#[derive(Clone, Debug, Default, serde::Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CheckReq {
    /// Optional project directory, entry file, or `tsconfig.json` path.
    #[serde(default)]
    pub input: Option<String>,
    /// Number of parallel checker workers (default auto).
    #[serde(default)]
    pub checkers: Option<usize>,
    /// Type-checker backend: `"tsrs"` or `"tsgo"`.
    #[serde(default)]
    pub tool: Option<String>,
    /// Kept for checked-gate flag parity (type checking never skips GPU checks).
    #[serde(default)]
    pub require_checked: bool,
}

pub struct CheckAction;

impl crate::action::Action for CheckAction {
    type Req = CheckReq;
    type Resp = serde_json::Value;

    const NAME: &'static str = "check";
    const CLI_PATH: &'static str = "check";
    const SUMMARY: &'static str = "Type-check and validate project sources";
    const SCOPE: crate::action::Scope = crate::action::Scope::Author;
    const POSITIONALS: &'static [crate::action::PositionalArg] = &[crate::action::PositionalArg {
        field: "input",
        required: false,
        variadic: false,
    }];
    const LAUNCHER_INPUT_INDEX: Option<usize> = Some(0);

    fn run(
        &self,
        ctx: &crate::action::ProjectCtx,
        req: CheckReq,
    ) -> Result<crate::action::ActionOutput<serde_json::Value>, crate::output_error::OgCliError>
    {
        use crate::output_error::OgCliError;
        let _ = req.require_checked;
        if let Some(0) = req.checkers {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "--checkers takes a number above 0",
            ));
        }
        let tool = match req.tool.as_deref() {
            None => None,
            Some("tsrs") => Some(Tool::Tsrs),
            Some("tsgo") => Some(Tool::Tsgo),
            Some(_) => {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "--tool is tsrs or tsgo",
                ));
            }
        };
        let path = match req.input.as_deref() {
            Some(p) => ctx.resolve_caller_path(p),
            None => ctx.root.clone().unwrap_or_else(|| ctx.caller_cwd.clone()),
        };
        let author_root = crate::author_types::root(&path);
        let as_config = author_root.is_none()
            && (path.extension().is_some_and(|e| e == "json")
                || (path.is_dir()
                    && !path.join("og-project.json").is_file()
                    && path.join("tsconfig.json").is_file()));
        let mut project = None;
        let (targets, package) = if as_config {
            let target =
                Target::config(&path).map_err(|e| OgCliError::new("CLI_CHECK_ERROR", e))?;
            let package = project::engine_package(Some(&target.root));
            (vec![target], package)
        } else {
            let path = if path.extension().is_some_and(|e| e == "json") {
                author_root.as_deref().unwrap_or(&path)
            } else {
                &path
            };
            let p = Project::open(path).map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
            let package = project::engine_package(Some(&p.root));
            let targets = Target::all(&p).map_err(|e| OgCliError::new("CLI_CHECK_ERROR", e))?;
            project = Some(p);
            (targets, package)
        };
        let (checker, note) = Checker::find(package.as_deref(), tool)
            .map_err(|e| OgCliError::new("CLI_CHECK_ERROR", e))?;
        if let Some(n) = note {
            eprintln!("og check: {n}");
        }
        let mut report =
            Report::combine(targets.iter().map(|target| {
                checker.check(target, req.checkers.unwrap_or_else(default_checkers))
            }))
            .map_err(|e| OgCliError::new("CLI_CHECK_ERROR", e))?;
        let findings = if let Some(p) = &project {
            project_contracts(p, &mut report)
        } else {
            let target = &targets[0];
            let cached_sources = read_project_sources(std::slice::from_ref(&target.root));
            missing_tables(&target.root, &cached_sources, &mut report);
            icons::check_files(&target.root, &cached_sources, &mut report);
            crate::ui_data::check_files(&target.root, &cached_sources, &mut report);
            crate::ui_styles::check_files(&target.root, &cached_sources, &mut report);
            Vec::new()
        };
        let ok = report.ok();
        let mut event = report.json();
        event["findings"] = serde_json::json!(findings);
        event["ok"] = serde_json::json!(ok);
        let mut human = format!(
            "{}{}{}\n",
            report.raw,
            format_findings(&findings),
            report.summary()
        );
        if ok
            && !ctx.json
            && let Some(p) = project
            && let Some(lines) = super::scene::starts(&p.root)
        {
            human.push_str(&lines);
            human.push('\n');
        }
        Ok(crate::action::ActionOutput::new(event)
            .with_human(human)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

//! What the game's code reaches, read from the bundler's import graph.
//!
//! The engine's bundler (`packages/engine/src/node/build.ts`) resolves every
//! import from the game's entry and writes the files it reached beside the
//! bundle (`<bundle>.graph.json`: the engine package's root and every file,
//! by absolute path). The cook takes that graph as an input
//! ([`super::CookOptions::code`]): the built-in UI a game draws, the string
//! tables of the engine components it imports, whether it raycasts and
//! whether it hyphenates are read from the modules the bundle holds, never from the files that happen
//! to sit in the project.
use super::ts_refs;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The cook's reading of the bundler's graph (see the module doc).
#[derive(Clone, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct CodeGraph {
    /// The code imports the engine's TSX UI (a module under the engine's
    /// `src/ui/`), which draws with the default face and the default pack's
    /// images.
    pub tsx: bool,
    /// The engine declarations the bundle holds, by the id the bundle names
    /// them by (`@ui/components/hud/bar.en.strings.ts`), with the file each is
    /// read from: its components' string tables, and the emitters they
    /// draw (`@ui/components/hud/fx/sparks.particles.ts`).
    pub tables: BTreeMap<String, PathBuf>,
    /// Canonical content imports and built-in `@ui/` and `@styles/` IDs.
    pub ids: BTreeSet<String>,
    /// Reached code's text participates in font-demand planning and its cache key.
    #[serde(default)]
    pub text: BTreeSet<String>,
    /// Conservative prefixes of computed or escaped asset loads.
    #[serde(default)]
    pub prefixes: BTreeSet<String>,
    /// The code reads `raycast` (og.render.raycast): its models carry a
    /// cooked raycast BVH.
    pub raycast: bool,
    /// A string the code writes holds a `hyphens-auto` class (under any
    /// variant): its text hyphenates, so its locales' hyphenation
    /// dictionaries ship ([`hyphens_auto`]).
    pub hyphens: bool,
    /// The classes the code writes that name something of the default pack
    /// (`nine-<image>`, `effect-<name>`, `material-<name>`, `font-<role>`):
    /// what of it joins the bundle, and which faces boot ([`CodeGraph::names`]).
    #[serde(default)]
    pub classes: BTreeSet<String>,
    /// The game's own code draws icons ([`ts_refs::References::icons`]): the
    /// default icon set boots, so its first screen has them.
    #[serde(default)]
    pub icons: bool,
    /// The game's own code the bundle holds (its modules outside the
    /// engine), by absolute path: what the asset index reads for the
    /// assets the code loads ([`super::assets::add_code`]).
    pub files: Vec<PathBuf>,
}

/// The id a bundled engine string table registers under: its path under
/// the engine's `src/ui/`, as build.ts names it.
const TABLE_PREFIX: &str = "@ui/";

/// The classes that name something of the default pack.
const PACK_CLASSES: [&str; 4] = ["nine-", "effect-", "material-", "font-"];

impl CodeGraph {
    /// Whether a class the code writes with `prefix` may name `name`. What
    /// follows the prefix is matched as a prefix itself, so a class cut
    /// short by a substitution (`effect-${kind}` writes `effect-`) names
    /// everything it may write.
    pub fn names(&self, prefix: &str, name: &str) -> bool {
        self.classes
            .iter()
            .filter_map(|class| class.strip_prefix(prefix))
            .any(|written| name.starts_with(written))
    }

    /// The default faces its bundle holds: all of them behind a UI; without
    /// one the face the engine's loading screen writes the game's name in.
    pub(super) fn faces(&self) -> Vec<&'static str> {
        match self.tsx {
            true => og_ui::pack::DEFAULT_FONT_ASSETS.to_vec(),
            false if self.tables.is_empty() => Vec::new(),
            false => og_ui::pack::role_face("sans").into_iter().collect(),
        }
    }

    /// The graph the bundler wrote at `path` for the project at `project`.
    pub fn read(path: &Path, project: &Path) -> Result<CodeGraph, String> {
        #[derive(serde::Deserialize)]
        struct Reached {
            engine: PathBuf,
            files: Vec<PathBuf>,
        }
        let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
        let reached: Reached =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
        Self::from_files(&reached.engine, project, reached.files)
    }

    /// Scans the module import graph starting at `entry` in pure Rust using
    /// `oxc_parser`, resolving relative TS/TSX/JS imports and `@origingame/engine`
    /// package exports without spawning Bun or loading the native addon.
    pub fn scan(
        entry: &Path,
        project: &Path,
        engine: &Path,
        locales: &[String],
    ) -> Result<CodeGraph, String> {
        let entry = entry
            .canonicalize()
            .map_err(|e| format!("{}: {e}", entry.display()))?;
        let project_canon = project
            .canonicalize()
            .map_err(|e| format!("{}: {e}", project.display()))?;
        let engine_dir = engine
            .canonicalize()
            .map_err(|e| format!("{}: {e}", engine.display()))?;
        let in_project = project_canon.starts_with(&engine_dir);
        let is_engine_code = |file: &Path| {
            file.starts_with(&engine_dir) && !(in_project && file.starts_with(&project_canon))
        };
        let exports = EngineExports::load(&engine_dir);
        let ui = engine_dir.join("src/ui");
        let languages: BTreeSet<_> = locales
            .iter()
            .map(|l| og_i18n::locale::language(l))
            .collect();
        let mut visited: BTreeSet<PathBuf> = BTreeSet::new();
        let mut queue: std::collections::VecDeque<PathBuf> = std::collections::VecDeque::new();
        visited.insert(entry.clone());
        queue.push_back(entry);
        // build.ts bundles the engine's loading screen with every game.
        let screen = ui.join("loading.en.strings.ts");
        if screen.is_file() {
            visited.insert(screen.clone());
            queue.push_back(screen);
        }
        while let Some(file) = queue.pop_front() {
            let ext = file.extension().and_then(|e| e.to_str());
            if !matches!(
                ext,
                Some("ts" | "tsx" | "js" | "jsx" | "mts" | "mjs" | "cts" | "cjs")
            ) {
                continue;
            }
            // Match `packages/engine/src/node/build.ts` native bundling: non-TSX/JSX
            // engine modules stay external so `import { og } from "@origingame/engine"`
            // does not drag in internal `src/runtime/engine.ts` -> `src/ui/` hooks.
            // Direct imports of `@origingame/engine/ui` remain recorded in `visited`.
            if is_engine_code(&file) && !matches!(ext, Some("tsx" | "jsx")) {
                // build.ts imports translations only for reached English UI tables.
                if file.starts_with(&ui)
                    && let Some(prefix) = file
                        .file_name()
                        .and_then(|n| n.to_str())
                        .and_then(|n| n.strip_suffix("en.strings.ts"))
                    && prefix.ends_with('.')
                {
                    let dir = file.parent().unwrap();
                    let entries =
                        std::fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
                    for entry in entries {
                        let entry = entry.map_err(|e| format!("{}: {e}", dir.display()))?;
                        let name = entry.file_name();
                        if let Some(tag) = name
                            .to_str()
                            .and_then(|n| n.strip_prefix(prefix))
                            .and_then(|n| n.strip_suffix(".strings.ts"))
                            && let Ok(locale) = tag.parse::<icu_locale::Locale>()
                            && languages.contains(locale.id.language.as_str())
                        {
                            visited.insert(entry.path());
                        }
                    }
                }
                continue;
            }
            let text = match std::fs::read_to_string(&file) {
                Ok(t) => t,
                Err(e) => return Err(format!("{}: {e}", file.display())),
            };
            for spec in parse_specifiers(&file, &text)? {
                let resolved = if spec.starts_with('.') {
                    resolve_relative(&file, &spec)
                } else if spec == "@origingame/engine" || spec.starts_with("@origingame/engine/") {
                    exports.resolve(&engine_dir, &spec)
                } else {
                    None
                };
                if let Some(target) = resolved
                    && let Ok(canon) = target.canonicalize()
                    && visited.insert(canon.clone())
                {
                    queue.push_back(canon);
                }
            }
        }
        Self::from_files(&engine_dir, project, visited.into_iter().collect())
    }

    /// Builds a [`CodeGraph`] from the reached `files` and `engine` package root.
    ///
    /// A file is the engine's when it sits under the engine package, unless
    /// the project sits there too and the file is the project's: the deeper
    /// root owns it. A game in the engine's checkout (its test fixtures)
    /// keeps its code, and an installed engine
    /// (`<project>/node_modules/@origingame/engine`) stays the engine's.
    pub fn from_files(
        engine_path: &Path,
        project: &Path,
        files: Vec<PathBuf>,
    ) -> Result<CodeGraph, String> {
        let canonical = |p: &Path| {
            p.canonicalize()
                .map_err(|e| format!("{}: {e}", p.display()))
        };
        let (root, engine) = (canonical(project)?, canonical(engine_path)?);
        let in_project = root.starts_with(&engine);
        let engine_code = |file: &Path| {
            (file.starts_with(engine_path) || file.starts_with(&engine))
                && !(in_project && (file.starts_with(&root) || file.starts_with(project)))
        };
        let ui = engine.join("src").join("ui");
        let ui_raw = engine_path.join("src").join("ui");
        let mut graph = CodeGraph::default();
        let mut paths = BTreeSet::new();
        for file in files {
            if let Some(rel) = file
                .strip_prefix(&ui)
                .ok()
                .or_else(|| file.strip_prefix(&ui_raw).ok())
            {
                // A table alone (the development inspector's) draws nothing;
                // the component importing it does.
                if rel.to_string_lossy().ends_with(".strings.ts") {
                    let id = format!("{TABLE_PREFIX}{}", rel.to_string_lossy().replace('\\', "/"));
                    graph.tables.insert(id, file);
                    continue;
                }
                graph.tsx = true;
                if rel.to_string_lossy().ends_with(".particles.ts") {
                    let id = format!("{TABLE_PREFIX}{}", rel.to_string_lossy().replace('\\', "/"));
                    graph.tables.insert(id, file);
                } else if rel.extension().is_some_and(|e| e == "tsx" || e == "ts")
                    && let Ok(text) = std::fs::read_to_string(&file)
                    && let Ok(refs) = ts_refs::parse(&file, &text)
                {
                    // The engine's components write classes too.
                    graph.hyphens |= hyphens_auto(&refs);
                    graph.classes.extend(pack_classes(strings(&refs)));
                    graph.text.extend(strings(&refs).map(str::to_owned));
                }
                continue;
            }
            if engine_code(&file)
                || !matches!(
                    file.extension().and_then(|e| e.to_str()),
                    Some("ts" | "tsx" | "js" | "jsx" | "mts" | "mjs" | "cts" | "cjs")
                )
            {
                continue;
            }
            graph.tsx |= matches!(
                file.extension().and_then(|e| e.to_str()),
                Some("tsx" | "jsx")
            );
            let text =
                std::fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
            // Code that does not parse does not bundle either.
            let refs = ts_refs::parse(&file, &text)?;
            graph.raycast |= refs.names.contains("raycast")
                || refs.literals.iter().any(|l| l.value == "raycast");
            graph.hyphens |= hyphens_auto(&refs);
            graph.icons |= refs.icons;
            graph.classes.extend(pack_classes(strings(&refs)));
            graph.text.extend(strings(&refs).map(str::to_owned));
            graph
                .prefixes
                .extend(refs.computed.iter().map(|c| c.prefix.clone()));
            paths.extend(refs.paths);
            graph.ids.extend(
                refs.literals
                    .into_iter()
                    .map(|l| l.value)
                    .filter(|v| v.starts_with(TABLE_PREFIX) || v.starts_with("@styles/")),
            );
            graph.files.push(file);
        }
        // Content imports are replaced by IDs by the bundler (notably the
        // game's string tables). Their original TS need not name its own ID.
        let project =
            super::super::source_project::Project::open(&root).map_err(|e| e.to_string())?;
        // The engine's loading screen writes it.
        graph.text.insert(project.input.name.clone());
        let index =
            super::super::source_index::Index::open(&root, &project).map_err(|e| e.to_string())?;
        graph.prefixes.extend(
            paths
                .into_iter()
                .filter(|p| index.entries.values().any(|e| e.id.starts_with(p.as_str()))),
        );
        for entry in index.entries.values() {
            if graph.files.contains(&root.join(&entry.file)) {
                graph.ids.insert(entry.id.clone());
            }
        }
        Ok(graph)
    }
}

/// Extracts value module specifiers (imports, re-exports, static dynamic imports)
/// from one TS/TSX/JS file using `oxc_parser`.
fn parse_specifiers(path: &Path, text: &str) -> Result<Vec<String>, String> {
    use oxc_allocator::Allocator;
    use oxc_ast::ast::{Expression, ImportExpression, ImportOrExportKind, Statement};
    use oxc_ast_visit::{Visit, walk};
    use oxc_parser::Parser;
    use oxc_span::SourceType;

    let allocator = Allocator::default();
    let source_type = SourceType::from_path(path).map_err(|e| e.to_string())?;
    let parsed = Parser::new(&allocator, text, source_type).parse();
    if !parsed.diagnostics.is_empty() {
        return Err(format!(
            "{}: cannot analyse module imports in invalid TypeScript",
            path.display()
        ));
    }
    struct SpecVisitor {
        specs: Vec<String>,
    }
    impl<'a> Visit<'a> for SpecVisitor {
        fn visit_import_expression(&mut self, expr: &ImportExpression<'a>) {
            if let Expression::StringLiteral(s) = expr.source.get_inner_expression()
                && let Some(v) = s.value.as_str()
            {
                self.specs.push(v.to_owned());
            }
            walk::walk_import_expression(self, expr);
        }
    }
    let mut visitor = SpecVisitor { specs: Vec::new() };
    for stmt in &parsed.program.body {
        match stmt {
            Statement::ImportDeclaration(d) if d.import_kind != ImportOrExportKind::Type => {
                if let Some(v) = d.source.value.as_str() {
                    visitor.specs.push(v.to_owned());
                }
            }
            Statement::ExportFromDeclaration(d) if d.export_kind != ImportOrExportKind::Type => {
                if let Some(v) = d.source.value.as_str() {
                    visitor.specs.push(v.to_owned());
                }
            }
            Statement::ExportAllDeclaration(d) if d.export_kind != ImportOrExportKind::Type => {
                if let Some(v) = d.source.value.as_str() {
                    visitor.specs.push(v.to_owned());
                }
            }
            _ => {}
        }
    }
    visitor.visit_program(&parsed.program);
    Ok(visitor.specs)
}

fn probe_file(base: &Path) -> Option<PathBuf> {
    if base.is_file() {
        return Some(base.to_path_buf());
    }
    // Standard TS ESM imports use `.js`/`.jsx` for `.ts`/`.tsx` sources.
    if let Some(ext) = base.extension().and_then(|e| e.to_str()) {
        let alts: &[&str] = match ext {
            "js" => &["ts", "tsx"],
            "jsx" => &["tsx", "ts"],
            "mjs" => &["mts"],
            "cjs" => &["cts"],
            _ => &[],
        };
        for alt in alts {
            let p = base.with_extension(alt);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    for ext in ["ts", "tsx", "mts", "js", "jsx", "mjs"] {
        let mut s = base.as_os_str().to_os_string();
        s.push(".");
        s.push(ext);
        let p = PathBuf::from(s);
        if p.is_file() {
            return Some(p);
        }
    }
    if base.is_dir() {
        for idx in ["index.ts", "index.tsx", "index.js", "index.jsx"] {
            let p = base.join(idx);
            if p.is_file() {
                return Some(p);
            }
        }
    }
    None
}

fn resolve_relative(from: &Path, spec: &str) -> Option<PathBuf> {
    let dir = from.parent()?;
    probe_file(&dir.join(spec))
}

struct EngineExports {
    exact: BTreeMap<String, String>,
    patterns: Vec<(String, String, String)>,
}

impl EngineExports {
    fn load(engine: &Path) -> Self {
        let mut exact = BTreeMap::new();
        let mut patterns = Vec::new();
        let Ok(text) = std::fs::read_to_string(engine.join("package.json")) else {
            return Self { exact, patterns };
        };
        let Ok(pkg) = serde_json::from_str::<serde_json::Value>(&text) else {
            return Self { exact, patterns };
        };
        let Some(map) = pkg.get("exports").and_then(|v| v.as_object()) else {
            return Self { exact, patterns };
        };
        let target_of = |v: &serde_json::Value| -> Option<String> {
            if let Some(s) = v.as_str() {
                return Some(s.to_owned());
            }
            let obj = v.as_object()?;
            for key in ["og-source", "bun", "import", "default"] {
                if let Some(s) = obj.get(key).and_then(|x| x.as_str()) {
                    return Some(s.to_owned());
                }
            }
            None
        };
        for (k, v) in map {
            let Some(target) = target_of(v) else {
                continue;
            };
            if let Some((pre, suf)) = k.split_once('*') {
                patterns.push((pre.to_owned(), suf.to_owned(), target));
            } else {
                exact.insert(k.clone(), target);
            }
        }
        Self { exact, patterns }
    }

    fn resolve(&self, engine: &Path, spec: &str) -> Option<PathBuf> {
        let sub = if spec == "@origingame/engine" {
            ".".to_string()
        } else {
            format!("./{}", spec.strip_prefix("@origingame/engine/")?)
        };
        if let Some(target) = self.exact.get(&sub) {
            return probe_file(&engine.join(target));
        }
        for (pre, suf, target) in &self.patterns {
            if let Some(mid) = sub
                .strip_prefix(pre.as_str())
                .and_then(|s| s.strip_suffix(suf.as_str()))
            {
                let replaced = target.replace('*', mid);
                if let Some(found) = probe_file(&engine.join(replaced)) {
                    return Some(found);
                }
            }
        }
        // Fallback: direct subpath under engine root or src/.
        if let Some(rest) = spec.strip_prefix("@origingame/engine/") {
            if let Some(found) = probe_file(&engine.join(rest)) {
                return Some(found);
            }
            if let Some(found) = probe_file(&engine.join("src").join(rest)) {
                return Some(found);
            }
        }
        None
    }
}

/// Whether a string `refs` holds writes a `hyphens-auto` class: a
/// whitespace-separated token whose utility, after its variants
/// (`md:hyphens-auto`) and an important mark, is `hyphens-auto`.
fn hyphens_auto(refs: &ts_refs::References) -> bool {
    strings(refs)
        .flat_map(str::split_ascii_whitespace)
        .any(|class| {
            let utility = class.rsplit(':').next().unwrap_or(class);
            utility.trim_matches('!') == "hyphens-auto"
        })
}

/// The strings the code writes: its literals and its templates' text.
fn strings(refs: &ts_refs::References) -> impl Iterator<Item = &str> {
    refs.literals
        .iter()
        .map(|l| l.value.as_str())
        .chain(refs.fragments.iter().map(String::as_str))
}

/// The [`PACK_CLASSES`] in the code's strings, without a class's variants
/// (`hover:nine-plate`) and important mark.
fn pack_classes<'a>(texts: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    texts
        .flat_map(|t| t.split(|c: char| c.is_ascii_whitespace() || c == '"'))
        .map(|class| class.rsplit(':').next().unwrap_or(class).trim_matches('!'))
        .filter(|class| PACK_CLASSES.iter().any(|prefix| class.starts_with(prefix)))
        .map(str::to_owned)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::CodeGraph;
    use std::path::PathBuf;

    fn engine_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("..")
            .join("packages")
            .join("engine")
    }

    #[test]
    fn scan_stops_at_non_tsx_engine_modules() {
        let engine = engine_dir();
        let tmp =
            std::env::temp_dir().join(format!("og-cook-graph-scan-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(&tmp).unwrap();
        std::fs::write(tmp.join("og-project.json"), "{\"engine\":\"0.9.0\"}\n").unwrap();
        std::fs::write(
            tmp.join("project.ts"),
            "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'t',id:'t',entry:'plain.ts'});\n",
        )
        .unwrap();

        let plain_ts = tmp.join("plain.ts");
        std::fs::write(
            &plain_ts,
            format!(
                "import {{ og }} from '@origingame/engine';\nimport {{ calls }} from {:?};\nexport default og;\nvoid calls;\n",
                engine.join("src/runtime.ts")
            ),
        )
        .unwrap();
        let g_plain = CodeGraph::scan(&plain_ts, &tmp, &engine, &[]).unwrap();
        assert!(
            !g_plain.tsx,
            "plain .ts importing @origingame/engine and src/runtime.ts must not mark tsx"
        );

        let ui_ts = tmp.join("with-ui.ts");
        std::fs::write(
            &ui_ts,
            "import { og } from '@origingame/engine';\nimport { mount } from '@origingame/engine/ui';\nexport default [og, mount];\n",
        )
        .unwrap();
        let g_ui = CodeGraph::scan(&ui_ts, &tmp, &engine, &[]).unwrap();
        assert!(g_ui.tsx, "importing @origingame/engine/ui must mark tsx");

        let game_tsx = tmp.join("hud.tsx");
        std::fs::write(
            &game_tsx,
            "import { og } from '@origingame/engine';\nexport default og;\n",
        )
        .unwrap();
        let g_tsx = CodeGraph::scan(&game_tsx, &tmp, &engine, &[]).unwrap();
        assert!(g_tsx.tsx, "a game .tsx file must mark tsx");

        let ui = tmp.join("engine/src/ui");
        std::fs::create_dir_all(&ui).unwrap();
        for name in [
            "menu.en",
            "menu.zh-CN",
            "menu.ar",
            "other.zh-CN",
            "other.fr",
        ] {
            std::fs::write(ui.join(format!("{name}.strings.ts")), "").unwrap();
        }
        std::fs::write(&game_tsx, "import './engine/src/ui/menu.en.strings.ts'; import './engine/src/ui/other.fr.strings.ts';").unwrap();
        let graph =
            CodeGraph::scan(&game_tsx, &tmp, &tmp.join("engine"), &["zh-Hans".into()]).unwrap();
        assert_eq!(
            graph.tables.keys().map(String::as_str).collect::<Vec<_>>(),
            [
                "@ui/menu.en.strings.ts",
                "@ui/menu.zh-CN.strings.ts",
                "@ui/other.fr.strings.ts"
            ]
        );

        let _ = std::fs::remove_dir_all(&tmp);
    }

    /// An id a helper writes (`art("order")`) reaches no loader the cook can
    /// see: a skin hands it to the UI.
    #[test]
    fn a_path_written_by_a_template_reaches_its_content() {
        let tmp = std::env::temp_dir().join(format!("og-cook-graph-path-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&tmp);
        std::fs::create_dir_all(tmp.join("content/ui")).unwrap();
        std::fs::write(tmp.join("og-project.json"), "{\"engine\":\"0.9.0\"}\n").unwrap();
        std::fs::write(
            tmp.join("project.ts"),
            "import {defineProject} from '@origingame/engine/author'; export default defineProject({name:'t',id:'t',entry:'main.ts'});\n",
        )
        .unwrap();
        std::fs::write(
            tmp.join("content/ui/order.ts"),
            "import { file } from '@origingame/engine/author'; export default file.import({ kind: 'texture', source: 'a.png', usage: 'color' });\n",
        )
        .unwrap();
        let main = tmp.join("main.ts");
        std::fs::write(
            &main,
            "const art = (n: string) => `base/ui/${n}`;\nexport default [art('order'), `w-1/2 ${art('x')}`, `other/${art('y')}`];\n",
        )
        .unwrap();
        let graph = CodeGraph::scan(&main, &tmp, &engine_dir(), &[]).unwrap();
        assert_eq!(graph.prefixes.iter().collect::<Vec<_>>(), ["base/ui/"]);
        let _ = std::fs::remove_dir_all(&tmp);
    }
}

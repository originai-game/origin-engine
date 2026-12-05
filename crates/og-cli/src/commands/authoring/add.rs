use super::{
    Options, input, paths, set,
    transaction::{self, Plan},
};
use og_cook::cook::{
    generator::source::Source, source_index, source_project, source_schemas, ts_refs,
};
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

struct Staging(PathBuf);
impl Staging {
    fn new(root: &Path, sources: bool) -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let stage = loop {
            let path = std::env::temp_dir().join(format!(
                "og-authoring-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => break Self(path),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        };
        fs::copy(
            root.join("og-project.json"),
            stage.0.join("og-project.json"),
        )
        .map_err(|e| e.to_string())?;
        if sources {
            for file in paths::typescript(root)? {
                let source = transaction::checked(root, &file)?;
                let target = stage.0.join(&file);
                fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
                fs::copy(source, target).map_err(|e| e.to_string())?;
            }
        }
        Ok(stage)
    }

    fn merge(&self, root: &Path, plan: &mut Plan, force: bool) -> Result<(), String> {
        for path in source_project::files(&self.0).map_err(|e| e.to_string())? {
            let file = path
                .strip_prefix(&self.0)
                .map_err(|e| e.to_string())?
                .to_string_lossy()
                .replace('\\', "/");
            if file == "og-project.json" {
                continue;
            }
            let bytes = fs::read(&path).map_err(|e| e.to_string())?;
            if transaction::read(root, &file)?.as_ref() != Some(&bytes) {
                transaction::put(plan, root, &file, Some(bytes), force)?;
            }
        }
        Ok(())
    }
}
impl Drop for Staging {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Built-ins depend on their runtime implementation; project-owned copies
/// depend only on the public API. Resolve bindings so comments, strings and
/// shadowed identifiers are never rewritten as engine calls.
fn public_system(source: &Path, text: &str) -> Result<(String, bool), String> {
    use oxc_ast::{
        AstKind,
        ast::{Expression, ImportDeclarationSpecifier, Statement},
    };
    use oxc_span::{GetSpan, SourceType};

    let allocator = oxc_allocator::Allocator::default();
    let parsed = oxc_parser::Parser::new(&allocator, text, SourceType::ts()).parse();
    if parsed.diagnostics.has_errors() {
        return Err(format!("{}: invalid system TypeScript", source.display()));
    }
    let semantic = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program)
        .semantic;
    let scopes = semantic.scoping();
    let mut edits = Vec::new();
    let mut calls = None;
    let mut ui = None;
    let mut math = false;
    for statement in &parsed.program.body {
        let Statement::ImportDeclaration(import) = statement else {
            continue;
        };
        if import.source.value == "../math.ts" {
            math = true;
            let span = import.source.span;
            edits.push((
                span.start as usize..span.end as usize,
                "\"./math.ts\"".into(),
            ));
        }
        if import.source.value != "../runtime.ts" {
            continue;
        }
        let mut specifiers = Vec::new();
        for specifier in import.specifiers.iter().flatten() {
            let ImportDeclarationSpecifier::ImportSpecifier(specifier) = specifier else {
                return Err("system runtime imports must use named public exports".into());
            };
            let local = specifier.local.name.to_string();
            let public = match specifier.imported.name().as_str() {
                "calls" => {
                    calls = Some((specifier.local.symbol_id.get(), local.clone()));
                    format!("og as {local}")
                }
                "BUILTINS" => format!("og as {local}"),
                "defineSystem" => format!("defineSystem as {local}"),
                "SystemToken" => format!("type System as {local}"),
                "Token" => format!("type AnyReflected as {local}"),
                "ui" => {
                    ui = specifier.local.symbol_id.get();
                    continue;
                }
                name => {
                    return Err(format!(
                        "system runtime export {name} has no public mapping"
                    ));
                }
            };
            specifiers.push(public);
        }
        let span = import.span;
        edits.push((
            span.start as usize..span.end as usize,
            format!(
                "import {{ {} }} from '@origingame/engine';",
                specifiers.join(", ")
            ),
        ));
    }
    let (calls_symbol, calls_name) = calls.ok_or("system has no engine calls import")?;
    let symbol = |id: &oxc_ast::ast::IdentifierReference<'_>| {
        id.reference_id
            .get()
            .and_then(|r| scopes.get_reference(r).symbol_id())
    };
    for node in semantic.nodes().iter() {
        if let AstKind::IdentifierReference(id) = node.kind()
            && ui.is_some()
            && symbol(id) == ui
        {
            let span = id.span;
            edits.push((
                span.start as usize..span.end as usize,
                format!("{calls_name}.ui"),
            ));
        }
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        let Expression::StaticMemberExpression(method) = call.callee.get_inner_expression() else {
            continue;
        };
        let Expression::StaticMemberExpression(namespace) = method.object.get_inner_expression()
        else {
            continue;
        };
        let Expression::Identifier(id) = namespace.object.get_inner_expression() else {
            continue;
        };
        if calls_symbol.is_none() || symbol(id) != calls_symbol {
            continue;
        }
        // Internal calls accept an id-only World. The public API takes the
        // actual World already in scope, not that deliberately erased type.
        if let Some(arg) = call.arguments.first().and_then(|a| a.as_expression())
            && matches!(arg, Expression::TSAsExpression(_))
        {
            let span = arg.span();
            edits.push((
                span.start as usize..span.end as usize,
                arg.get_inner_expression().span().source_text(text).into(),
            ));
        }
        // Reflection-backed records in these white-box implementations store
        // numeric handles. Restore their public brands at the call boundary;
        // table.get's name-only token keeps the original runtime semantics.
        let casts: &[(usize, &str)] = match (
            namespace.property.name.as_str(),
            method.property.name.as_str(),
        ) {
            ("table", "name") => &[(1, "TableRow")],
            ("table", "get") => &[(1, "TableRow"), (2, "AnyComponent")],
            ("nav", "setLinkOpen") => &[(1, "Navigation")],
            _ => &[],
        };
        for &(index, ty) in casts {
            if let Some(arg) = call.arguments.get(index).and_then(|a| a.as_expression()) {
                let span = arg.span();
                edits.push((
                    span.start as usize..span.end as usize,
                    format!(
                        "({} as import('@origingame/engine').{ty})",
                        span.source_text(text)
                    ),
                ));
            }
        }
    }
    edits.sort_by_key(|(range, _)| range.start);
    let mut result = text.to_owned();
    for (range, replacement) in edits.into_iter().rev() {
        result.replace_range(range, &replacement);
    }
    Ok((result, math))
}

fn declaration(kind: &str, value: &Value) -> String {
    format!(
        "import {{ file, ref }} from '@origingame/engine/author';\nexport default file[{}]({});\n",
        json!(kind),
        og_cook::cook::generator::source::author_literal(value, "ref")
    )
}

fn canonical(kind: &str, name: &str) -> String {
    if name.starts_with("base/") {
        return name.into();
    }
    // An explicitly named source module is handled by the caller.
    let family = match kind {
        "scene" => "scenes",
        "prefab" => "prefabs",
        "look" => "looks",
        "style" => "styles",
        "strings" => "strings",
        "sfx" => "sounds",
        "asset" => "imports",
        other => other,
    };
    format!("base/{family}/{name}")
}

fn wire(plan: &mut Plan, root: &Path, path: &str, value: Value, force: bool) -> Result<(), String> {
    // Insert any absent literal parents, leaving unrelated fields/comments alone.
    let tokens: Vec<_> = path
        .strip_prefix('/')
        .ok_or("--wire needs a JSON Pointer")?
        .split('/')
        .collect();
    let mut pointer = String::new();
    for (i, token) in tokens.iter().enumerate() {
        pointer.push('/');
        pointer.push_str(token);
        let text = transaction::text(plan, root, "project.ts")?;
        let source = Source::new("project.ts", &text);
        let old = source.field(&pointer).map_err(|e| e.to_string())?.value;
        if i + 1 != tokens.len() {
            if old.is_none() || old == Some(Value::Null) {
                set::patch(plan, root, "project.ts", &pointer, Some(json!({})))?;
            }
        } else {
            if old.as_ref().is_some_and(|v| !v.is_null() && *v != value) && !force {
                return Err(format!(
                    "project.ts {path} is already wired; use --force to replace"
                ));
            }
            set::patch(plan, root, "project.ts", &pointer, Some(value.clone()))?;
        }
    }
    Ok(())
}

fn extension(options: &Options, plan: &mut Plan, kind: &str, name: &str) -> Result<bool, String> {
    let accepts =
        |candidate: &str| candidate == kind || (kind == "style" && candidate == "materials");
    let mut extension = if Path::new(name).join("extension.json").is_file()
        || (kind == "style" && crate::ui::extensions::style_pack(Path::new(name)))
    {
        Some(crate::ui::extensions::read(Path::new(name), false)?)
    } else {
        crate::ui::extensions::discover(&options.root)?
            .into_iter()
            .filter(|e| accepts(&e.manifest.kind) && e.manifest.name == name)
            .min_by_key(|e| e.manifest.kind != kind)
    };
    // Reuse the signed release downloader, not an old command dispatcher.
    // Keep its temporary tree alive until the staged install has copied it.
    let _download = if extension.is_none() && kind == "vfx" && !Path::new(name).exists() {
        if name.is_empty()
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return Err("a remote vfx pack name uses letters, digits, - and _".into());
        }
        let download = Staging(crate::ui::extensions::fetch_vfx(name, &options.root)?);
        // The signed downloader owns a temporary parent, with the unpacked
        // pack beneath its validated catalogue name. Keep the parent guard so
        // every success/refusal cleans up the whole download, not just the pack.
        extension = Some(crate::ui::extensions::read(&download.0.join(name), false)?);
        Some(download)
    } else {
        None
    };
    let Some(extension) = extension else {
        return Ok(false);
    };
    if !accepts(&extension.manifest.kind) {
        return Err(format!("{name} is not a {kind} extension"));
    }
    if let Some(minimum) = extension.manifest.min_engine.as_deref()
        && options.flag("--any-engine").is_none()
        && crate::project::semver(minimum) > crate::project::semver(crate::project::own_version())
    {
        return Err(format!(
            "{name} requires engine {minimum}; --any-engine explicitly overrides this requirement"
        ));
    }
    let stage = Staging::new(&options.root, false)?;
    let installed = crate::ui::extensions::install(&extension, &stage.0)?;
    let assets = stage.0.join("assets");
    let pack = installed.strip_prefix(&assets).map_err(|e| e.to_string())?;
    // Preserve the installer's directory-ownership contract when transferring
    // its staged result. A pack root conflicts even if no filenames overlap;
    // derive the roots from what the installer actually created.
    for parent in ["assets", "content", "sources"] {
        let relative = Path::new(parent).join(pack);
        if stage.0.join(&relative).is_dir() {
            let file = relative.to_string_lossy().replace('\\', "/");
            let target = transaction::checked(&options.root, &file)?;
            if target.try_exists().map_err(|e| e.to_string())? && !options.force {
                return Err(format!("{file} already exists; use --force to replace"));
            }
            if options.force {
                // A replacement owns the validated install roots as a set,
                // not just the names present in the incoming version. Stage
                // removals first; merge replaces the surviving names below.
                for old in transaction::remove_tree(plan, &options.root, &file)? {
                    if stage.0.join(&old).is_file() {
                        // merge deliberately skips byte-identical files. Keep
                        // them in its read set without scheduling a deletion.
                        let change = plan.get_mut(&old).expect("planned owned file");
                        change.after = change.before.clone();
                    }
                }
            }
        }
    }
    stage.merge(&options.root, plan, options.force)?;
    Ok(true)
}

/// Copies the built-ins `names` into the game in one staging tree, so two
/// copies the same game file imports are both rewired in it.
fn eject(
    options: &Options,
    plan: &mut Plan,
    kind: &str,
    names: &[&str],
) -> Result<Vec<String>, String> {
    let package =
        crate::project::engine_package(Some(&options.root)).ok_or(crate::project::NO_ENGINE)?;
    let stage = Staging::new(&options.root, true)?;
    let (name, more) = names.split_first().expect("a built-in name");
    let mut rewired = std::collections::BTreeSet::new();
    for other in more {
        let done =
            crate::ui::eject::eject_from(&package.join("src/ui"), other, &stage.0, options.force)?;
        rewired.extend(done.rewired);
    }
    let builtin = options.flag("--builtin").unwrap_or(name);
    let source_name = match kind {
        "screen" if !builtin.starts_with("screens/") => format!("screens/{builtin}"),
        "hud" if !builtin.starts_with("hud/") => format!("hud/{builtin}"),
        _ => builtin.into(),
    };
    let done = crate::ui::eject::eject_from(
        &package.join("src/ui"),
        &source_name,
        &stage.0,
        options.force,
    )?;
    if options.flag("--builtin").is_some() {
        if name.is_empty()
            || !name
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return Err("screen/HUD names use letters, digits, - and _".into());
        }
        let family = if kind == "screen" { "screens" } else { "hud" };
        let target = stage.0.join(format!("src/ui/{family}/{name}.tsx"));
        if done.copy != target {
            if target.exists() && !options.force {
                return Err(format!("{}: exists", target.display()));
            }
            for file in paths::typescript(&stage.0)? {
                let path = stage.0.join(file);
                let text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                let old = paths::relative(path.parent().unwrap(), &done.copy);
                let new = paths::relative(path.parent().unwrap(), &target);
                let mut edits = ts_refs::parse(&path, &text)?
                    .literals
                    .into_iter()
                    .filter_map(|l| {
                        let value = if l.value == old {
                            Some(new.clone())
                        } else if l.value == old.trim_end_matches(".tsx") {
                            Some(new.trim_end_matches(".tsx").to_owned())
                        } else {
                            None
                        };
                        value.map(|v| (l.range, json!(v).to_string()))
                    })
                    .collect::<Vec<_>>();
                edits.sort_by_key(|(r, _)| r.start);
                edits.dedup_by(|a, b| a.0 == b.0);
                let mut changed = text;
                for (range, value) in edits.into_iter().rev() {
                    changed.replace_range(range, &value);
                }
                fs::write(path, changed).map_err(|e| e.to_string())?;
            }
            fs::create_dir_all(target.parent().unwrap()).map_err(|e| e.to_string())?;
            fs::rename(&done.copy, target).map_err(|e| e.to_string())?;
        }
    }
    rewired.extend(done.rewired);
    let rewired = rewired
        .iter()
        .map(|p| {
            p.strip_prefix(&stage.0)
                .map(|p| p.to_string_lossy().replace('\\', "/"))
                .map_err(|e| e.to_string())
        })
        .collect::<Result<_, _>>()?;
    // Existing game imports are deliberate rewrites, not --force replacements.
    // The ejector itself checked every copy/table collision in the staging tree.
    stage.merge(&options.root, plan, true)?;
    Ok(rewired)
}

pub(super) fn execute(mut options: Options) -> Result<Value, String> {
    if options.words.as_slice() == ["strings"] {
        options.words.push("game".into());
    }
    if options.words.as_slice() == ["server"] {
        options.words.push(String::new());
    }
    let allowed: &[&str] = match options.words.first().map(String::as_str) {
        Some("look") => &[
            "--value",
            "--from",
            "--wire",
            "--extends",
            "--mood",
            "--activate",
        ],
        Some("style") => &["--value", "--from", "--wire", "--activate"],
        Some("scene") => &["--value", "--from", "--wire", "--activate"],
        Some("screen" | "hud") => &["--builtin"],
        Some("layout") => &["--into"],
        Some("asset") => &["--to", "--role"],
        Some("vfx") => &["--any-engine", "--value", "--from"],
        Some("sfx") => &["--id", "--seed", "--pitch", "--length", "--volume"],
        Some("strings") => &["--locale", "--sync"],
        Some("server") => &["--db"],
        _ => &["--from", "--value"],
    };
    options.allow(allowed)?;
    if options.unset {
        return Err("add does not take --unset".into());
    }
    let project = source_project::Project::open(&options.root).map_err(|e| e.to_string())?;
    let [kind, name, rest @ ..] = options.words.as_slice() else {
        return Err("use og add <kind> <name> [--from SOURCE|--value JSON] [--project DIR] [--force] [--json]".into());
    };
    if options.flag("--from").is_some() && options.flag("--value").is_some() {
        return Err("give only one of --from and --value".into());
    }
    let kind = kind.as_str();
    let mut plan = Plan::new();
    let mut ids = Vec::new();
    let mut wired = Vec::new();
    let mut asset_inputs = Vec::new();
    let mut config = None;
    match kind {
        "server" => {
            if !name.is_empty() || !rest.is_empty() {
                return Err("use og add server [--db]".into());
            }
            let database = options.flag("--db").is_some();
            let contract = "import { defineContract, query, s } from '@origingame/engine/schema';\n\nexport default defineContract({\n  queries: {\n    'player.get': query({ input: {}, output: { id: s.str() } }),\n  },\n});\n";
            let mut main = "import { defineServer } from '@origingame/engine/server';\nimport contract from './contract.ts';\n".to_owned();
            if database {
                main.push_str("import db from './db.ts';\n");
            }
            main.push_str("\nexport default defineServer({\n  contract,\n");
            if database {
                main.push_str("  db,\n");
            }
            main.push_str("  queries: {\n    'player.get'(ctx) {\n      return { id: ctx.player.id };\n    },\n  },\n});\n");
            for (file, text) in [("server/contract.ts", contract), ("server/main.ts", &main)] {
                transaction::put(
                    &mut plan,
                    &options.root,
                    file,
                    Some(text.as_bytes().to_vec()),
                    options.force,
                )?;
            }
            let mut server = json!({"entry":"server/main.ts","contract":"server/contract.ts"});
            if database {
                transaction::put(
                    &mut plan,
                    &options.root,
                    "server/db.ts",
                    Some(b"import { defineDatabase } from '@origingame/engine/schema';\n\nexport default defineDatabase({});\n".to_vec()),
                    options.force,
                )?;
                server["db"] = json!("server/db.ts");
            }
            config = Some(("/server".into(), server));
        }
        "source" | "test" => {
            if !rest.is_empty() || options.flag("--value").is_some() {
                return Err("source/test take one destination and optional --from file|-".into());
            }
            if !(if kind == "source" {
                (name.starts_with("src/") || name.starts_with("server/"))
                    && (name.ends_with(".ts") || name.ends_with(".tsx"))
            } else {
                name.starts_with("tests/") && name.ends_with(".og.ts")
            }) {
                return Err(
                    "source paths are src/*.ts(x) or server/*.ts(x); test paths are tests/*.og.ts"
                        .into(),
                );
            }
            let text = match options.flag("--from") {
                Some(from) => input(from)?,
                None if kind == "test" => "import { expect, test } from 'bun:test';\nimport { runPlaytest } from '@origingame/engine/playtest';\n\ntest('the game starts', async () => {\n  const run = await runPlaytest({ commands: '0.1:quit' });\n  expect(run.quit).toBe(true);\n});\n".into(),
                None => return Err("source requires --from file|-".into()),
            };
            ts_refs::parse(Path::new(name), &text)?;
            transaction::put(
                &mut plan,
                &options.root,
                name,
                Some(text.into_bytes()),
                options.force,
            )?;
        }
        "system" => {
            if rest.len() > 1
                || options.flag("--from").is_some()
                || options.flag("--value").is_some()
            {
                return Err("use og add system <public-name> [src/destination.ts]".into());
            }
            // Resolve names within the public source catalogue, never a path supplied by the caller.
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
                || name == "index"
            {
                return Err("expected a public system source name".into());
            }
            let package = crate::project::engine_package(Some(&options.root))
                .ok_or(crate::project::NO_ENGINE)?;
            let source = package.join(format!("src/systems/{name}.ts"));
            let text = fs::read_to_string(&source)
                .map_err(|e| format!("unknown public system {name}: {e}"))?;
            let file = rest
                .first()
                .cloned()
                .unwrap_or_else(|| format!("src/systems/{name}.ts"));
            if !file.starts_with("src/") || !file.ends_with(".ts") {
                return Err("system destination must be src/*.ts".into());
            }
            let (text, math) = public_system(&source, &text)?;
            if math {
                let helper = Path::new(&file)
                    .with_file_name("math.ts")
                    .to_string_lossy()
                    .replace('\\', "/");
                transaction::put(
                    &mut plan,
                    &options.root,
                    &helper,
                    Some(fs::read(package.join("src/math.ts")).map_err(|e| e.to_string())?),
                    options.force,
                )?;
            }
            transaction::put(
                &mut plan,
                &options.root,
                &file,
                Some(text.into_bytes()),
                options.force,
            )?;
        }
        "ui" | "screen" | "hud" => {
            if options.flag("--from").is_some() || options.flag("--value").is_some() {
                return Err("UI copies take built-in names, not --from or --value".into());
            }
            if kind != "ui" && !rest.is_empty() {
                return Err(format!(
                    "og add {kind} takes one name; og add ui copies several built-ins at once"
                ));
            }
            let package = crate::project::engine_package(Some(&options.root))
                .ok_or(crate::project::NO_ENGINE)?;
            let builtin = match kind {
                "screen" => package.join(format!("src/ui/screens/{name}.tsx")),
                "hud" => package.join(format!("src/ui/components/hud/{name}.tsx")),
                _ => PathBuf::new(),
            };
            if kind != "ui" && options.flag("--builtin").is_none() && !builtin.is_file() {
                if name.is_empty()
                    || !name
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
                {
                    return Err("screen/HUD names use letters, digits, - and _".into());
                }
                let family = if kind == "screen" { "screens" } else { "hud" };
                let export = if kind == "screen" { "Screen" } else { "Hud" };
                let file = format!("src/ui/{family}/{name}.tsx");
                let text = if kind == "hud" {
                    "import type { World } from '@origingame/engine';\nimport { mount } from '@origingame/engine/ui';\nimport { HudStage } from '@origingame/engine/ui/components';\n\nexport function Hud() {\n  return <HudStage />;\n}\n\nexport function mountHud(world: World) {\n  return mount(world, Hud, {}, { layer: 'hud' });\n}\n".into()
                } else {
                    format!(
                        "import {{ ScreenStage }} from '@origingame/engine/ui/components';\n\nexport function {export}() {{\n  return <ScreenStage screen={name:?} />;\n}}\n"
                    )
                };
                transaction::put(
                    &mut plan,
                    &options.root,
                    &file,
                    Some(text.into_bytes()),
                    options.force,
                )?;
                // Stages read the active project layout; neither accepts a
                // layout prop. Supply a default only when none is configured.
                if project
                    .input
                    .ui
                    .as_ref()
                    .and_then(|ui| ui.layout.as_ref())
                    .is_none()
                {
                    wire(
                        &mut plan,
                        &options.root,
                        "/ui/layout",
                        json!(if kind == "screen" {
                            "@layouts/standard"
                        } else {
                            "@layouts/corners"
                        }),
                        false,
                    )?;
                    wired.push("project.ts/ui/layout".into());
                }
            } else if kind == "ui"
                && rest.is_empty()
                && extension(&options, &mut plan, "materials", name)?
            {
            } else {
                let names: Vec<&str> = std::iter::once(name.as_str())
                    .chain(rest.iter().map(String::as_str))
                    .collect();
                wired.extend(eject(&options, &mut plan, kind, &names)?);
            }
            if kind == "screen" {
                wired.push(super::screen::install(&options, &mut plan, name)?);
                config = Some((
                    format!("/screens/{}", name.replace('~', "~0").replace('/', "~1")),
                    json!(format!("0:shell_show:{name}")),
                ));
            }
        }
        "layout" => {
            if !rest.is_empty() {
                return Err("layout takes one @layouts/preset".into());
            }
            wired.extend(super::layout::install(&options, &mut plan, name)?);
        }
        "asset" => {
            for from in std::iter::once(name).chain(rest.iter()) {
                let extension = Path::new(from)
                    .extension()
                    .and_then(|e| e.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                if matches!(extension.as_str(), "efkproj" | "efkefc") {
                    if options.flag("--role").is_some() {
                        return Err("--role is a texture usage, not an Effekseer option".into());
                    }
                    let stage = Staging::new(&options.root, false)?;
                    let target = options.flag("--to").unwrap_or("base/vfx");
                    let (module, directory) = target
                        .split_once('/')
                        .filter(|(m, _)| project.modules.contains_key(*m))
                        .unwrap_or(("base", target.strip_prefix("assets/").unwrap_or(target)));
                    let module_root = &project.modules[module].root;
                    let import_root = if module_root.is_empty() {
                        stage.0.clone()
                    } else {
                        transaction::checked(&stage.0, module_root)?
                    };
                    fs::create_dir_all(&import_root).map_err(|e| e.to_string())?;
                    let out = transaction::checked(
                        &import_root,
                        &format!("content/{}", directory.trim_end_matches('/')),
                    )?;
                    let imported = og_cook::cook::efk::import(
                        Path::new(from),
                        &out,
                        Some(&import_root),
                        false,
                    )?;
                    // The importer emits a module-local graph rooted at base.
                    // Rebind its generated static IDs when that root is a
                    // named game module; raw source paths stay module-local.
                    if module != "base" {
                        for file in paths::typescript(&import_root)? {
                            let path = import_root.join(&file);
                            let mut text = fs::read_to_string(&path).map_err(|e| e.to_string())?;
                            let mut edits = ts_refs::parse(&path, &text)?
                                .literals
                                .into_iter()
                                .filter_map(|l| {
                                    l.value.strip_prefix("base/").map(|stem| {
                                        (
                                            l.range.clone(),
                                            json!(format!("{module}/{stem}")).to_string(),
                                        )
                                    })
                                })
                                .collect::<Vec<_>>();
                            edits.sort_by_key(|(range, _)| range.start);
                            edits.dedup_by(|a, b| a.0 == b.0);
                            for (range, replacement) in edits.into_iter().rev() {
                                text.replace_range(range, &replacement);
                            }
                            fs::write(path, text).map_err(|e| e.to_string())?;
                        }
                    }
                    stage.merge(&options.root, &mut plan, options.force)?;
                    let id = format!("{module}/{}", imported.id.trim_start_matches("base/"));
                    asset_inputs.push((id.clone(), "vfx"));
                    ids.push(id);
                } else {
                    let import_kind = match extension.as_str() {
                        "png" | "jpg" | "jpeg" | "webp" | "avif" | "svg" | "ktx2" | "hdr"
                        | "exr" | "psd" | "tga" | "dds" => "texture",
                        "gif" => "flipbook",
                        "glb" | "gltf" | "obj" | "fbx" | "vox" => "model",
                        "wav" | "ogg" | "mp3" | "flac" | "opus" => "sound",
                        "mp4" | "webm" | "mov" => "video",
                        _ => {
                            return Err(format!(
                                "unsupported raw asset extension .{extension}; expected image, mesh, audio, video or Effekseer"
                            ));
                        }
                    };
                    let stem = Path::new(from)
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .ok_or("asset name must be UTF-8")?;
                    let target = options.flag("--to").unwrap_or("base/imports");
                    let id = if target
                        .split_once('/')
                        .is_some_and(|(m, _)| project.modules.contains_key(m))
                    {
                        format!("{}/{stem}", target.trim_end_matches('/'))
                    } else {
                        let target = target.trim_start_matches("assets/").trim_end_matches('/');
                        format!("base/{target}/{stem}")
                    };
                    let file = paths::content_file(&project, &id)?;
                    let (module, stem) = id.split_once('/').unwrap();
                    let module_root = &project.modules[module].root;
                    let raw = format!("assets/{stem}.{extension}");
                    let raw_file = if module_root.is_empty() {
                        raw.clone()
                    } else {
                        format!("{module_root}/{raw}")
                    };
                    if plan.contains_key(&file) || plan.contains_key(&raw_file) {
                        return Err(format!(
                            "multiple assets map to {file}; use distinct names or separate --to directories"
                        ));
                    }
                    transaction::put(
                        &mut plan,
                        &options.root,
                        &raw_file,
                        Some(fs::read(from).map_err(|e| e.to_string())?),
                        options.force,
                    )?;
                    if matches!(extension.as_str(), "gltf" | "glb") {
                        // Preserve the glTF's relative buffer/image graph. The
                        // same public loader parses it; cooking still imports
                        // and validates it once after all files are in place.
                        let document =
                            gltf::Gltf::open(from).map_err(|e| format!("{from}: {e}"))?;
                        let mut dependencies = std::collections::BTreeSet::new();
                        for buffer in document.buffers() {
                            if let gltf::buffer::Source::Uri(uri) = buffer.source() {
                                dependencies.insert(uri.to_owned());
                            }
                        }
                        for image in document.images() {
                            if let gltf::image::Source::Uri { uri, .. } = image.source() {
                                dependencies.insert(uri.to_owned());
                            }
                        }
                        for uri in dependencies {
                            if uri.starts_with("data:") {
                                continue;
                            }
                            let local = uri.strip_prefix("./").unwrap_or(&uri);
                            let destination = Path::new(&raw_file)
                                .parent()
                                .unwrap()
                                .join(local)
                                .to_string_lossy()
                                .replace('\\', "/");
                            // Validate before opening the external dependency:
                            // a model may not read parent paths or URLs.
                            transaction::checked(&options.root, &destination)?;
                            if Path::new(local).is_absolute()
                                || local.split('/').any(|p| p == "." || p == "..")
                            {
                                return Err(format!(
                                    "{from}: dependency {uri:?} must stay under the model directory; use a self-contained GLB for external paths"
                                ));
                            }
                            let parent = Path::new(from)
                                .parent()
                                .filter(|p| !p.as_os_str().is_empty())
                                .unwrap_or(Path::new("."))
                                .canonicalize()
                                .map_err(|e| e.to_string())?;
                            let dependency = parent
                                .join(local)
                                .canonicalize()
                                .map_err(|e| format!("{from}: dependency {uri}: {e}"))?;
                            if !dependency.starts_with(&parent) {
                                return Err(format!(
                                    "{from}: dependency {uri:?} escapes the model directory through a symlink"
                                ));
                            }
                            let bytes = fs::read(dependency)
                                .map_err(|e| format!("{from}: dependency {uri}: {e}"))?;
                            if let Some(change) = plan.get(&destination) {
                                if change.after.as_ref() != Some(&bytes) {
                                    return Err(format!(
                                        "models disagree on shared dependency {destination}"
                                    ));
                                }
                            } else if transaction::read(&options.root, &destination)?.as_ref()
                                != Some(&bytes)
                            {
                                transaction::put(
                                    &mut plan,
                                    &options.root,
                                    &destination,
                                    Some(bytes),
                                    options.force,
                                )?;
                            }
                        }
                    }
                    let mut data = match import_kind {
                        "video" => json!({"source":raw}),
                        "flipbook" => json!({"sources":[{"source":raw}]}),
                        _ => json!({"kind":import_kind,"source":raw}),
                    };
                    if let Some(role) = options.flag("--role") {
                        if import_kind == "texture"
                            && ["color", "normal", "linear", "single", "pixel"].contains(&role)
                        {
                            data["usage"] = json!(role);
                        } else if import_kind == "flipbook"
                            && ["color", "linear", "pixel"].contains(&role)
                        {
                            data["filter"] =
                                json!(if role == "pixel" { "nearest" } else { "linear" });
                        } else {
                            return Err("--role accepts texture usage: color/normal/linear/single/pixel; GIF accepts color/linear/pixel".into());
                        }
                    }
                    transaction::put(
                        &mut plan,
                        &options.root,
                        &file,
                        Some(
                            declaration(
                                match import_kind {
                                    "video" | "flipbook" => import_kind,
                                    _ => "import",
                                },
                                &data,
                            )
                            .into_bytes(),
                        ),
                        options.force,
                    )?;
                    asset_inputs.push((id.clone(), import_kind));
                    ids.push(id);
                }
            }
        }
        "vfx" | "font" if options.flag("--value").is_none() && options.flag("--from").is_none() => {
            if !rest.is_empty() || !extension(&options, &mut plan, kind, name)? {
                return Err(format!(
                    "unknown {kind} extension {name}; supply its directory or bundled name"
                ));
            }
        }
        "prefab" if options.flag("--from").is_some() && !rest.is_empty() => {
            let [entity] = rest else {
                return Err("use og add prefab <id> --from <scene-id> <entity>".into());
            };
            let scene = options.flag("--from").unwrap();
            let id = if name
                .split_once('/')
                .is_some_and(|(m, _)| project.modules.contains_key(m))
            {
                name.clone()
            } else {
                canonical("prefab", name)
            };
            let target = paths::content_file(&project, &id)?;
            let stage = Staging::new(&options.root, true)?;
            if stage.0.join(&target).exists() {
                if !options.force {
                    return Err(format!("{target}: exists; use --force to replace"));
                }
                fs::remove_file(stage.0.join(&target)).map_err(|e| e.to_string())?;
            }
            let root = stage.0.to_string_lossy();
            let code = crate::prefab::extract(&[scene, entity, &id, "--project", &root])?;
            if code != std::process::ExitCode::SUCCESS {
                return Err("prefab extraction failed".into());
            }
            stage.merge(&options.root, &mut plan, true)?;
            wired.extend(plan.keys().filter(|file| **file != target).cloned());
            ids.push(id);
        }
        "style" if options.flag("--value").is_none() => {
            if !rest.is_empty() {
                return Err("style takes one name".into());
            }
            if let Some(from) = options.flag("--from") {
                let stage = Staging::new(&options.root, false)?;
                crate::style::init(name, &stage.0, from)?;
                stage.merge(&options.root, &mut plan, options.force)?;
            } else if !extension(&options, &mut plan, "style", name)? {
                return Err(format!(
                    "og add style {name}: give --from <recipe> to copy an example recipe ({}; `og api list --kind theme`) or --value <json> to write one (`og api show file:theme`, `og api list --kind dimension`)",
                    og_cook::cook::ui_themes::builtin_slugs().join(", ")
                ));
            }
            // A material-only extension installs shaders/material declarations,
            // not a UI pack. Only an actual theme declaration may activate one,
            // including a theme shipped alongside a materials extension.
            for change in plan.values().filter(|change| {
                change.file.starts_with("content/") && change.file.ends_with(".ts")
            }) {
                let Some(bytes) = &change.after else {
                    continue;
                };
                let text =
                    std::str::from_utf8(bytes).map_err(|e| format!("{}: {e}", change.file))?;
                if Source::new(&change.file, text)
                    .content_kind()
                    .map_err(|e| e.to_string())?
                    != "theme"
                {
                    continue;
                }
                let id = format!(
                    "base/{}",
                    change
                        .file
                        .trim_start_matches("content/")
                        .trim_end_matches(".ts")
                );
                config = Some(("/ui/pack".into(), json!({"$ogRef":id})));
                ids.push(id);
                break;
            }
        }
        "sfx" => {
            if !rest.is_empty()
                || (name != "library"
                    && !og_cook::cook::sfx::PRESETS
                        .iter()
                        .any(|p| p.0 == name.as_str()))
            {
                return Err(format!(
                    "unknown sound preset {name}; use a preset name or library"
                ));
            }
            let mut variation = og_cook::cook::sfx::Variation::default();
            if let Some(seed) = options.flag("--seed") {
                variation.seed = seed.parse().map_err(|_| "--seed needs a u32")?;
            }
            for (key, field) in [
                ("--pitch", &mut variation.pitch),
                ("--length", &mut variation.length),
                ("--volume", &mut variation.volume),
            ] {
                if let Some(value) = options.flag(key) {
                    *field = value
                        .parse::<f64>()
                        .ok()
                        .filter(|v| v.is_finite())
                        .ok_or_else(|| format!("{key} needs a finite number"))?;
                }
            }
            for &(preset, _) in og_cook::cook::sfx::PRESETS
                .iter()
                .filter(|(preset, _)| name == "library" || *preset == name.as_str())
            {
                let id = match options.flag("--id") {
                    Some(prefix) if name == "library" => {
                        format!("{}/{preset}", prefix.trim_end_matches('/'))
                    }
                    Some(id) => id.to_owned(),
                    None => canonical("sfx", preset),
                };
                let file = paths::content_file(&project, &id)?;
                transaction::put(
                    &mut plan,
                    &options.root,
                    &file,
                    Some(og_cook::cook::sfx::preset_ts(preset, variation).into_bytes()),
                    options.force,
                )?;
                ids.push(id);
            }
        }
        "strings" => {
            if !rest.is_empty() {
                return Err("strings takes --locale and optional --sync".into());
            }
            let locale = options.flag("--locale").unwrap_or("en");
            if locale.is_empty()
                || !locale
                    .bytes()
                    .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
            {
                return Err("invalid locale tag".into());
            }
            let mut extracted = crate::i18n::extract(&options.root)?;
            let index =
                source_index::Index::open(&options.root, &project).map_err(|e| e.to_string())?;
            let tables =
                og_cook::cook::strings_extract::read_tables(&options.root, &project, &index)?;
            let existing = tables
                .iter()
                .find(|(_, table)| table.locale == locale)
                .map(|(path, _)| path.clone());
            if existing.is_some() && options.flag("--sync").is_none() && !options.force {
                return Err(format!(
                    "locale {locale} exists; use --sync to add missing keys"
                ));
            }
            let file = existing.unwrap_or_else(|| format!("content/strings/{locale}.ts"));
            let stage = Staging::new(&options.root, true)?;
            if !stage.0.join(&file).exists() {
                let path = stage.0.join(&file);
                fs::create_dir_all(path.parent().unwrap()).map_err(|e| e.to_string())?;
                fs::write(path, declaration("strings", &json!({"locale":locale,"base":!tables.iter().any(|(_, t)| t.base),"entries":{}}))).map_err(|e| e.to_string())?;
                extracted
                    .tables
                    .push(og_cook::cook::strings_extract::Table {
                        locale: locale.into(),
                        base: true,
                        path: file.clone(),
                        missing: extracted.keys.keys().cloned().collect(),
                        unpassed: Vec::new(),
                    });
            }
            for table in &mut extracted.tables {
                table.base = table.path == file;
            }
            og_cook::cook::strings_extract::write_base(&stage.0, &extracted)?;
            stage.merge(&options.root, &mut plan, true)?;
        }
        "content" | "scene" | "prefab" | "look" | "style" | "vfx" | "font" => {
            if kind == "style"
                && options.flag("--from").is_none()
                && options.flag("--value").is_none()
                && extension(&options, &mut plan, "style", name)?
            {
                let entry = plan
                    .keys()
                    .find(|p| p.starts_with("content/styles/") && p.ends_with(".ts"))
                    .ok_or("style extension has no declaration")?;
                let id = format!(
                    "base/{}",
                    entry.trim_start_matches("content/").trim_end_matches(".ts")
                );
                config = Some(("/ui/pack".into(), json!({"$ogRef":id})));
                ids.push(id);
            } else {
                let factory = if kind == "content" {
                    let [factory] = rest else {
                        return Err("use og add content <module/id> <factory> --value JSON".into());
                    };
                    factory.as_str()
                } else {
                    if !rest.is_empty() {
                        return Err("unexpected positional arguments".into());
                    }
                    match kind {
                        "style" => "theme",
                        other => other,
                    }
                };
                if source_schemas::get(factory).is_none()
                    && !matches!(factory, "scene" | "prefab" | "table")
                {
                    return Err(format!("unknown file factory {factory}"));
                }
                let id = if kind == "content"
                    || name
                        .split_once('/')
                        .is_some_and(|(m, _)| project.modules.contains_key(m))
                {
                    name.clone()
                } else {
                    canonical(kind, name)
                };
                let file = paths::content_file(&project, &id)?;
                let text = if let Some(value) = options.flag("--value") {
                    declaration(
                        factory,
                        &serde_json::from_str(value)
                            .map_err(|e| format!("--value must be JSON: {e}"))?,
                    )
                } else if let Some(from) = options.flag("--from") {
                    if kind == "look" && from.starts_with('@') {
                        declaration(factory, &json!({"extends":[from]}))
                    } else if kind == "sfx"
                        && og_cook::cook::sfx::PRESETS.iter().any(|p| p.0 == from)
                    {
                        og_cook::cook::sfx::preset_ts(from, Default::default())
                    } else {
                        input(from)?
                    }
                } else if kind == "look" {
                    let mut data = json!({});
                    if let Some(base) = options.flag("--extends") {
                        data["extends"] = json!([
                            if base
                                .split_once('/')
                                .is_some_and(|(module, _)| project.modules.contains_key(module))
                            {
                                json!({"$ogRef":base})
                            } else {
                                json!(base)
                            }
                        ]);
                    }
                    if let Some(mood) = options.flag("--mood") {
                        data["mood"] = json!(mood);
                    }
                    declaration(factory, &data)
                } else {
                    declaration(
                        factory,
                        &match kind {
                            "scene" => json!({"name":name,"entities":[]}),
                            "prefab" => json!({"entity":{"name":name}}),
                            "look" => json!({}),
                            "strings" => json!({"locale":"en","entries":{}}),
                            _ => return Err(format!("{kind} needs --from or --value")),
                        },
                    )
                };
                Source::new(&file, &text)
                    .content_kind()
                    .map_err(|e| e.to_string())?;
                transaction::put(
                    &mut plan,
                    &options.root,
                    &file,
                    Some(text.into_bytes()),
                    options.force,
                )?;
                config = match kind {
                    "look" => Some(("/look".into(), json!({"$ogRef":id}))),
                    "style" => Some(("/ui/pack".into(), json!({"$ogRef":id}))),
                    "scene" => Some((
                        format!(
                            "/scenes/{}",
                            name.rsplit('/')
                                .next()
                                .unwrap()
                                .replace('~', "~0")
                                .replace('/', "~1")
                        ),
                        json!({"$ogRef":id}),
                    )),
                    _ => None,
                };
                ids.push(id);
            }
        }
        _ => {
            return Err(format!(
                "unknown add kind {kind}; expected server/system/ui/screen/hud/layout/look/style/scene/prefab/asset/vfx/font/sfx/strings/content/source/test"
            ));
        }
    }
    // Declarations are registered by the source index regardless of whether
    // they become the startup look or UI pack. --force only replaces files.
    if matches!(kind, "look" | "style") && options.flag("--activate").is_none() {
        if options.flag("--wire").is_some() {
            return Err("look/style --wire requires --activate".into());
        }
        config = None;
    }
    if let Some((path, value)) = config {
        let path = options.flag("--wire").unwrap_or(&path);
        wire(
            &mut plan,
            &options.root,
            path,
            value,
            options.force || options.flag("--activate").is_some(),
        )?;
        wired.push(format!("project.ts{path}"));
    } else if options.flag("--wire").is_some() {
        return Err("--wire is only valid for kinds with project configuration".into());
    }
    if kind == "scene" && options.flag("--activate").is_some() {
        wire(
            &mut plan,
            &options.root,
            "/scene",
            json!(name.rsplit('/').next().unwrap()),
            true,
        )?;
        wired.push("project.ts/scene".into());
    }
    let files = transaction::commit(&options.root, &plan)?;
    let candidate = source_project::Project::open(&options.root).map_err(|e| e.to_string())?;
    let index = source_index::Index::open(&options.root, &candidate).map_err(|e| e.to_string())?;
    ids.extend(
        index
            .entries
            .values()
            .filter(|e| files.contains(&e.file))
            .map(|e| e.id.clone()),
    );
    ids.sort();
    ids.dedup();
    wired.sort();
    wired.dedup();
    let mut result =
        json!({"ok":true,"kind":kind,"ids":ids,"files":files,"wired":wired,"cooked":true});
    if kind == "asset" {
        use og_anim::cooked::BundleAnim;
        // Read the single cook's real outputs rather than importing media a
        // second time or guessing geometry/length from filenames and headers.
        let bundle = og_cook::runtime::Bundle::open(&options.root.join("cooked"))
            .map_err(|e| e.to_string())?;
        let mut facts = Vec::new();
        for (id, import_kind) in asset_inputs {
            let mut fact = json!({"id":id,"kind":import_kind});
            match import_kind {
                "texture" => {
                    let texture = bundle.load_texture(&id).map_err(|e| e.to_string())?;
                    fact["dimensions"] = json!([texture.meta.width, texture.meta.height]);
                }
                "model" => {
                    let model = bundle.load_model(&id).map_err(|e| e.to_string())?;
                    fact["dimensions"] = json!((model.max - model.min).to_array());
                    fact["faces"] = json!(
                        model
                            .primitives
                            .iter()
                            .map(|p| p.triangle_count(0) as u64)
                            .sum::<u64>()
                    );
                }
                "sound" => {
                    let sound = bundle.load_sound(&id).map_err(|e| e.to_string())?;
                    fact["duration"] =
                        json!(sound.meta.frames as f64 / f64::from(sound.meta.sample_rate));
                }
                "video" => {
                    let bytes = bundle.read(&id).map_err(|e| e.to_string())?;
                    let video = bundle.video(&id, &bytes).map_err(|e| e.to_string())?;
                    fact["dimensions"] = json!([video.width, video.height]);
                    fact["duration"] = json!(video.seconds);
                }
                "flipbook" => {
                    let sheet = bundle.load_flipbook(&id).map_err(|e| e.to_string())?;
                    fact["dimensions"] =
                        json!(sheet.frames.first().map(|f| [f.rect[2], f.rect[3]]));
                    fact["duration"] = json!(sheet.clips.first().map(|c| c.duration()));
                    fact["frames"] = json!(sheet.clips.first().map(|c| c.frames.len()));
                }
                _ => {}
            }
            facts.push(fact);
        }
        result["assets"] = json!(facts);
    }
    Ok(result)
}

//! Deterministic TS source generators. This realm has no host I/O bindings;
//! modules and explicit inputs are read and hashed before it is entered.

use super::cache;
use oxc_allocator::Allocator;
use oxc_ast::ast::{AwaitExpression, ForOfStatement, ImportExpression, Statement};
use oxc_ast_visit::{Visit, walk};
use oxc_codegen::Codegen;
use oxc_parser::Parser;
use oxc_semantic::SemanticBuilder;
use oxc_span::SourceType;
use oxc_transformer::{TransformOptions, Transformer};
use rquickjs::{CatchResultExt, Context, Function, Module, Runtime, context::intrinsic};
use serde::{Deserialize, Serialize};
use serde_json::{Value as Json, json};
use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

pub(super) mod author;
mod content;
mod records;
pub mod source;
mod static_eval;
pub mod value;

const BUILTIN: &str = "@origingame/engine/generate";
pub(super) const SOURCE_LIMIT: usize = 1024 * 1024;

/// A module's default export receives `{params, seed, inputs}`. Inputs are
/// explicitly named byte arrays; paths are relative to the asset's directory.
#[derive(Clone, Debug)]
pub struct Spec {
    pub script: String,
    pub params: Json,
    pub seed: u32,
    pub inputs: BTreeMap<String, String>,
}

fn relative(base: &str, name: &str) -> Result<String, String> {
    let path = Path::new(base).parent().unwrap_or(Path::new("")).join(name);
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::Normal(c) => out.push(c),
            Component::CurDir => {}
            Component::ParentDir if out.pop() => {}
            _ => return Err(format!("generator path leaves its input root: {name}")),
        }
    }
    Ok(out.to_string_lossy().replace('\\', "/"))
}

#[derive(Clone, Copy)]
enum Inputs<'a> {
    Files(&'a Path),
    Embedded(&'a BTreeMap<String, String>),
}

fn read(
    root: Inputs<'_>,
    path: &str,
    overlay: &BTreeMap<String, String>,
) -> Result<Vec<u8>, String> {
    let path = relative("", path)?;
    let root = match root {
        Inputs::Embedded(files) => {
            return files
                .get(&path)
                .map(|text| text.as_bytes().to_vec())
                .ok_or_else(|| format!("{path}: not an embedded source"));
        }
        Inputs::Files(root) => root,
    };
    let mut at = root.to_path_buf();
    for part in Path::new(&path).components() {
        at.push(part);
        if std::fs::symlink_metadata(&at)
            .map_err(|e| format!("{path}: {e}"))?
            .file_type()
            .is_symlink()
        {
            return Err(format!("{path}: generator inputs cannot follow symlinks"));
        }
    }
    let meta = std::fs::metadata(&at).map_err(|e| format!("{path}: {e}"))?;
    if !meta.is_file() || meta.len() > 64 * 1024 * 1024 {
        return Err(format!(
            "{path}: generator input must be a file of at most 64 MiB"
        ));
    }
    let bytes = match overlay.get(&path) {
        Some(text) => text.as_bytes().to_vec(),
        None => std::fs::read(at).map_err(|e| format!("{path}: {e}"))?,
    };
    if bytes.len() > 64 * 1024 * 1024 {
        return Err(format!(
            "{path}: generator input must be a file of at most 64 MiB"
        ));
    }
    Ok(bytes)
}

/// The complete, closed module graph. No loader reaches the filesystem.
pub struct Program {
    entry: String,
    modules: BTreeMap<String, String>,
    pub key: String,
    /// Sorted, root-relative source and input paths, excluding built-in modules.
    pub dependencies: Vec<String>,
    /// Integrity of the exact bytes captured before evaluation, for readers
    /// of derived author reports that must refuse stale source snapshots.
    pub fingerprints: BTreeMap<String, String>,
    /// Source path → sorted executable relative imports. Includes leaf sources,
    /// excludes built-ins and erased type imports. Raw inputs are never code.
    pub imports: BTreeMap<String, Vec<String>>,
    /// Sorted, root-relative captured raw inputs, separate from source edges.
    pub input_dependencies: Vec<String>,
    /// Original entry bytes from the same read used to prepare this program.
    /// Literal edits never follow imported/shared definitions.
    pub source: source::Source,
    /// Pre-evaluated declarative value from the initial OXC parse (skips
    /// `SemanticBuilder`/`Transformer`/`Codegen` and QuickJS when present).
    static_value: Option<Json>,
    context: String,
    author_inputs: Arc<BTreeMap<String, Vec<u8>>>,
    export: Export,
}

#[derive(Clone, Copy)]
enum Export {
    Call,
    Value,
    Records,
}

/// The start of an action key, the same for every program of one export: the
/// evaluator's own sources, the engine's schema modules, the generated wire
/// and the lockfile. Megabytes of constants, hashed once a process; a
/// program's key continues from a copy of that state with its own modules,
/// inputs and parameters.
fn engine_hash(export: Export) -> Result<blake3::Hasher, String> {
    static ENGINE: std::sync::OnceLock<Result<[blake3::Hasher; 3], String>> =
        std::sync::OnceLock::new();
    let hashers = ENGINE
        .get_or_init(|| {
            let start = |tag: &[u8]| -> Result<blake3::Hasher, String> {
                let mut hash = blake3::Hasher::new();
                hash.update(tag);
                hash.update(include_bytes!("generator.rs"));
                hash.update(include_bytes!("generator_value.js"));
                hash.update(include_bytes!("generator/value.rs"));
                hash.update(include_bytes!("generator/author.rs"));
                hash.update(include_bytes!("generator/content.rs"));
                hash.update(include_bytes!("generator/records.rs"));
                hash.update(include_bytes!("generator/static_eval.rs"));
                for (path, code) in records::modules()? {
                    hash.update(&(path.len() as u64).to_le_bytes());
                    hash.update(path.as_bytes());
                    hash.update(blake3::hash(code.as_bytes()).as_bytes());
                }
                hash.update(author::SOURCE.as_bytes());
                hash.update(&serde_json::to_vec(&author::kinds()).expect("kind names serialize"));
                hash.update(include_bytes!("../../og-core/src/rng.rs"));
                hash.update(include_bytes!("../../../crates/og-generation/src/lib.rs"));
                hash.update(include_bytes!(
                    "../../../crates/og-api/src/generated/wire.rs"
                ));
                hash.update(og_generation::MODULE_SOURCE.as_bytes());
                hash.update(include_bytes!("../../../Cargo.lock"));
                hash.update(
                    &og_bundle::format::identities(&og_bundle::format::Area::ALL).to_le_bytes(),
                );
                Ok(hash)
            };
            Ok([start(b"call")?, start(b"data")?, start(b"records")?])
        })
        .as_ref()
        .map_err(Clone::clone)?;
    Ok(hashers[export as usize].clone())
}

#[derive(Default)]
struct Synchronous {
    forbidden: Option<(u32, &'static str)>,
}

impl<'a> Visit<'a> for Synchronous {
    fn visit_import_expression(&mut self, expr: &ImportExpression<'a>) {
        self.forbidden
            .get_or_insert((expr.span.start, "dynamic import"));
    }

    fn visit_await_expression(&mut self, expr: &AwaitExpression<'a>) {
        self.forbidden.get_or_insert((expr.span.start, "await"));
    }

    fn visit_for_of_statement(&mut self, stmt: &ForOfStatement<'a>) {
        if stmt.r#await {
            self.forbidden.get_or_insert((stmt.span.start, "for await"));
        }
        walk::walk_for_of_statement(self, stmt);
    }
}

struct ModuleGraph<'a> {
    modules: BTreeMap<String, String>,
    fingerprints: BTreeMap<String, String>,
    inputs: BTreeMap<String, bool>,
    imports: BTreeMap<String, Vec<String>>,
    hash: blake3::Hasher,
    entry_source: Option<source::Source>,
    allow_static_eval: bool,
    static_value: Option<Json>,
    scope: Option<content::Scope<'a>>,
}

impl ModuleGraph<'_> {
    fn read(
        &mut self,
        root: Inputs<'_>,
        path: &str,
        from: Option<&str>,
        overlay: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        if let Some(scope) = &self.scope {
            scope.source(from, path)?;
        }
        if self.modules.contains_key(path) {
            return Ok(());
        }
        if self.modules.len() >= 128 {
            return Err("a generator imports at most 128 modules".into());
        }
        let bytes = read(root, path, overlay)?;
        self.fingerprints
            .insert(path.into(), super::integrity(&bytes));
        if bytes.len() > SOURCE_LIMIT
            || self.modules.values().map(String::len).sum::<usize>() + bytes.len() > 8 * 1024 * 1024
        {
            return Err("generator source budget is 1 MiB per module and 8 MiB in total".into());
        }
        let text = std::str::from_utf8(&bytes).map_err(|e| format!("{path}: {e}"))?;
        if from.is_none() && self.scope.as_ref().is_some_and(|scope| scope.stale(&bytes)) {
            return Err(format!(
                "{path}: content index is stale; rediscover source before evaluation"
            ));
        }
        self.entry_source
            .get_or_insert_with(|| source::Source::new(path, text));
        self.hash.update(&(path.len() as u64).to_le_bytes());
        self.hash.update(path.as_bytes());
        self.hash.update(blake3::hash(&bytes).as_bytes());
        let allocator = Allocator::default();
        let source_type = SourceType::from_path(path).map_err(|e| format!("{path}: {e}"))?;
        let parsed = Parser::new(&allocator, text, source_type).parse();
        if !parsed.diagnostics.is_empty() {
            return Err(format!("{path}: {:?}", parsed.diagnostics));
        }
        let mut program = parsed.program;
        let mut synchronous = Synchronous::default();
        synchronous.visit_program(&program);
        if let Some((offset, feature)) = synchronous.forbidden {
            let before = &text[..offset as usize];
            let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
            let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
            return Err(format!(
                "{path}:{line}:{column}: {feature} is not allowed in synchronous cook modules"
            ));
        }
        // Single-parse static AST fast-path: evaluate declarative entry files
        // directly from the freshly parsed AST, skipping SemanticBuilder,
        // Transformer, and Codegen completely.
        if self.allow_static_eval
            && from.is_none()
            && let Some(json) = static_eval::try_eval_program(&program, &author::kinds())
        {
            self.static_value = Some(json);
            self.modules.insert(path.to_string(), String::new());
            self.imports.insert(path.into(), Vec::new());
            return Ok(());
        }
        let semantics = SemanticBuilder::new().build(&program);
        if !semantics.diagnostics.is_empty() {
            return Err(format!("{path}: {:?}", semantics.diagnostics));
        }
        let mut options = TransformOptions::default();
        options.env.es2016.exponentiation_operator = true;
        let transformed = Transformer::new(&allocator, Path::new(path), &options)
            .build_with_scoping(semantics.semantic.into_scoping(), &mut program);
        if !transformed.diagnostics.is_empty() {
            return Err(format!("{path}: {:?}", transformed.diagnostics));
        }
        for (input, text) in
            author::collect(&program, &transformed.scoping).map_err(|(offset, message)| {
                let before = &text[..offset as usize];
                let line = before.bytes().filter(|&b| b == b'\n').count() + 1;
                let column = before.rsplit('\n').next().unwrap_or("").chars().count() + 1;
                format!("{path}:{line}:{column}: {message}")
            })?
        {
            if let Some(scope) = &self.scope {
                // Check the literal before normalization could hide ../ aliases.
                scope.input(&input)?;
            }
            let input = relative("", &input).map_err(|e| format!("{path}: {e}"))?;
            *self.inputs.entry(input).or_default() |= text;
        }
        // Only executable imports enter the realm. Type-only imports are erased
        // by OXC; their resolution belongs to the project's type checker.
        let mut imports = Vec::new();
        for s in &program.body {
            let source = match s {
                Statement::ImportDeclaration(d) => d.source.value.as_str(),
                Statement::ExportAllDeclaration(d) => d.source.value.as_str(),
                Statement::ExportFromDeclaration(d) => d.source.value.as_str(),
                _ => None,
            };
            if let Some(name) = source {
                if name == BUILTIN || name == author::MODULE || name == records::MODULE {
                    continue;
                }
                if !name.starts_with("./") && !name.starts_with("../") {
                    return Err(format!(
                        "{path}: imports must be relative with an explicit suffix, {BUILTIN} or {}: {name}",
                        author::MODULE
                    ));
                }
                imports.push(relative(path, name)?);
            }
        }
        self.modules
            .insert(path.to_string(), Codegen::new().build(&program).code);
        for name in &imports {
            self.read(root, name, Some(path), overlay)?;
        }
        imports.sort();
        imports.dedup();
        self.imports.insert(path.into(), imports);
        Ok(())
    }
}

impl Program {
    pub fn prepare(root: &Path, source: &str, spec: &Spec) -> Result<Self, String> {
        Self::prepare_export(
            Inputs::Files(root),
            source,
            spec,
            Export::Call,
            &BTreeMap::new(),
            None,
        )
    }

    /// Engine-owned TS presets use the same transform, realm and cache as
    /// project data. Missing embedded imports never fall back to disk.
    pub fn prepare_embedded(
        files: &BTreeMap<String, String>,
        script: &str,
    ) -> Result<Self, String> {
        Self::prepare_export(
            Inputs::Embedded(files),
            "",
            &Spec {
                script: script.into(),
                params: json!({}),
                seed: 0,
                inputs: BTreeMap::new(),
            },
            Export::Value,
            &BTreeMap::new(),
            None,
        )
    }

    /// Evaluate an authored module's default data export, without calling it.
    /// Uses the same closed imports, isolated realm, budgets and action cache
    /// as generators. Domain schema validation belongs to the consuming cook.
    pub fn prepare_value(root: &Path, script: &str) -> Result<Self, String> {
        Self::prepare_value_with_overlay(root, script, &BTreeMap::new())
    }

    /// Validate a candidate save without writing it first. Overlay keys are
    /// normalized root-relative TS paths to existing regular source files.
    /// Imports, explicit inputs, source snapshots and action keys all observe
    /// the same candidate bytes. Unused candidates do not enter this action.
    pub fn prepare_value_with_overlay(
        root: &Path,
        script: &str,
        overlay: &BTreeMap<String, String>,
    ) -> Result<Self, String> {
        Self::prepare_export(
            Inputs::Files(root),
            "",
            &Spec {
                script: script.into(),
                params: json!({}),
                seed: 0,
                inputs: BTreeMap::new(),
            },
            Export::Value,
            overlay,
            None,
        )
    }

    /// Prepare one indexed content entry without evaluating it. Every executable
    /// source edge must stay in declared pure roots and direct module access;
    /// literal raw inputs are captured from the entry module's assets/sources.
    /// Rejects a stale entry snapshot. Domain/ref validation remains the cook's
    /// responsibility; this is not a complete validated content graph.
    pub fn prepare_content(
        root: &Path,
        project: &super::source_project::Project,
        entry: &super::source_index::Entry,
        overlay: &BTreeMap<String, String>,
    ) -> Result<Self, String> {
        Self::prepare_export(
            Inputs::Files(root),
            "",
            &Spec {
                script: entry.file.clone(),
                params: json!({}),
                seed: 0,
                inputs: BTreeMap::new(),
            },
            Export::Value,
            overlay,
            Some(content::Scope {
                project,
                root: content::Root::Content(entry),
            }),
        )
    }

    /// Named pure record exports, with the same module boundaries as content.
    /// Every exported runtime value must be a record; put other helpers in lib/.
    pub fn prepare_records(
        root: &Path,
        project: &super::source_project::Project,
        file: &str,
        overlay: &BTreeMap<String, String>,
    ) -> Result<Self, String> {
        Self::prepare_export(
            Inputs::Files(root),
            "",
            &Spec {
                script: file.into(),
                params: json!({}),
                seed: 0,
                inputs: BTreeMap::new(),
            },
            Export::Records,
            overlay,
            Some(content::Scope {
                project,
                root: content::Root::Records(file),
            }),
        )
    }

    fn prepare_export(
        root: Inputs<'_>,
        source: &str,
        spec: &Spec,
        export: Export,
        overlay: &BTreeMap<String, String>,
        scope: Option<content::Scope<'_>>,
    ) -> Result<Self, String> {
        for path in overlay.keys() {
            if relative("", path)? != *path || !path.ends_with(".ts") {
                return Err(format!(
                    "{path}: candidate source must be a normalized root-relative .ts path"
                ));
            }
            if read(root, path, overlay)?.len() > SOURCE_LIMIT {
                return Err(format!(
                    "{path}: candidate source budget is 1 MiB per module"
                ));
            }
        }
        let entry = relative(source, &spec.script)?;
        let hash = engine_hash(export)?;
        let mut modules = BTreeMap::from([
            (
                BUILTIN.to_string(),
                og_generation::MODULE_SOURCE.to_string(),
            ),
            (author::MODULE.to_string(), author::SOURCE.to_string()),
        ]);
        modules.extend(records::modules()?.clone());
        let mut graph = ModuleGraph {
            modules,
            fingerprints: BTreeMap::new(),
            inputs: BTreeMap::new(),
            imports: BTreeMap::new(),
            hash,
            entry_source: None,
            allow_static_eval: matches!(export, Export::Value) && spec.inputs.is_empty(),
            static_value: None,
            scope,
        };
        graph.read(root, &entry, None, overlay)?;
        let ModuleGraph {
            modules,
            mut fingerprints,
            inputs: declared,
            imports,
            mut hash,
            entry_source,
            static_value,
            scope,
            ..
        } = graph;
        let mut dependencies: std::collections::BTreeSet<String> = modules
            .keys()
            .filter(|p| !records::builtin(p))
            .cloned()
            .collect();
        let mut inputs = BTreeMap::new();
        let mut input_dependencies = std::collections::BTreeSet::new();
        let mut total = 0;
        for (name, path) in &spec.inputs {
            let path = relative(source, path)?;
            let bytes = read(root, &path, overlay)?;
            fingerprints.insert(path.clone(), super::integrity(&bytes));
            input_dependencies.insert(path.clone());
            dependencies.insert(path);
            total += bytes.len();
            if total > 64 * 1024 * 1024 {
                return Err("generator inputs exceed 64 MiB in total".into());
            }
            inputs.insert(name, bytes);
        }
        let mut author_inputs = BTreeMap::new();
        for (name, text) in declared {
            let path = match &scope {
                Some(scope) => scope.input(&name)?,
                None => name.clone(),
            };
            let bytes = read(root, &path, overlay)?;
            fingerprints.insert(path.clone(), super::integrity(&bytes));
            total += bytes.len();
            if total > 64 * 1024 * 1024 {
                return Err("generator inputs exceed 64 MiB in total".into());
            }
            if text {
                std::str::from_utf8(&bytes)
                    .map_err(|e| format!("{path}: input.text requires UTF-8: {e}"))?;
            }
            hash.update(&(path.len() as u64).to_le_bytes());
            hash.update(path.as_bytes());
            hash.update(blake3::hash(&bytes).as_bytes());
            input_dependencies.insert(path.clone());
            dependencies.insert(path.clone());
            author_inputs.insert(name, bytes);
        }
        // JS has one numeric parameter type: 17.0 and 17
        // must identify the same action, not two spelling-dependent caches.
        fn numbers(value: &mut Json) {
            match value {
                Json::Number(n) => *value = json!(n.as_f64()),
                Json::Array(v) => v.iter_mut().for_each(numbers),
                Json::Object(v) => v.values_mut().for_each(numbers),
                _ => {}
            }
        }
        let mut params = spec.params.clone();
        numbers(&mut params);
        let context = json!({"params": params, "seed": spec.seed, "inputs": inputs}).to_string();
        hash.update(context.as_bytes());
        Ok(Self {
            entry,
            modules,
            key: hash.finalize().to_hex().to_string(),
            dependencies: dependencies.into_iter().collect(),
            fingerprints,
            imports,
            input_dependencies: input_dependencies.into_iter().collect(),
            source: entry_source
                .ok_or("generator entry must be a source file, not a built-in module")?,
            static_value,
            context,
            author_inputs: Arc::new(author_inputs),
            export,
        })
    }

    /// JSON is an explicit projection for existing consumers, not the
    /// evaluator's transfer or cache format. There is only one evaluator.
    pub fn run(&self) -> Result<Json, String> {
        self.run_ir().map(|data| data.root().into_json())
    }

    /// Evaluate into owned canonical author data. Numeric buffers retain their
    /// element type and little-endian bytes across the VM and action cache.
    pub fn run_ir(&self) -> Result<value::Data, String> {
        let store = cache::default_path().map(cache::Store::new);
        if let Some((bytes, _)) = store.as_ref().and_then(|s| s.action(&self.key)) {
            return value::Data::from_bytes(bytes).map_err(|e| format!("{}: {e}", self.entry));
        }
        if let Some(json) = &self.static_value {
            let data = value::Data::from_json(json).map_err(|e| format!("{}: {e}", self.entry))?;
            if let Some(store) = &store {
                let _ = store.put_action(&self.key, data.as_bytes(), &[]);
            }
            return Ok(data);
        }
        let data = self.run_ir_quickjs()?;
        if let Some(store) = &store {
            let _ = store.put_action(&self.key, data.as_bytes(), &[]);
        }
        Ok(data)
    }

    fn transpile_entry_for_quickjs(&self) -> Result<String, String> {
        let allocator = Allocator::default();
        let source_type =
            SourceType::from_path(&self.entry).map_err(|e| format!("{}: {e}", self.entry))?;
        let parsed = Parser::new(&allocator, self.source.text(), source_type).parse();
        if !parsed.diagnostics.is_empty() {
            return Err(format!("{}: {:?}", self.entry, parsed.diagnostics));
        }
        let mut program = parsed.program;
        let semantics = SemanticBuilder::new().build(&program);
        if !semantics.diagnostics.is_empty() {
            return Err(format!("{}: {:?}", self.entry, semantics.diagnostics));
        }
        let mut options = TransformOptions::default();
        options.env.es2016.exponentiation_operator = true;
        let transformed = Transformer::new(&allocator, Path::new(&self.entry), &options)
            .build_with_scoping(semantics.semantic.into_scoping(), &mut program);
        if !transformed.diagnostics.is_empty() {
            return Err(format!("{}: {:?}", self.entry, transformed.diagnostics));
        }
        Ok(Codegen::new().build(&program).code)
    }

    pub fn run_ir_quickjs(&self) -> Result<value::Data, String> {
        let lazy_entry = if self.modules.get(&self.entry).is_some_and(String::is_empty) {
            Some(self.transpile_entry_for_quickjs()?)
        } else {
            None
        };
        thread_local! {
            static QUICKJS_RT: std::cell::RefCell<Option<(Runtime, Arc<AtomicUsize>)>> =
                const { std::cell::RefCell::new(None) };
        }
        QUICKJS_RT.with(|slot| {
            let mut guard = slot.borrow_mut();
            let (rt, fuel) = match guard.as_mut() {
                Some(pair) => pair,
                None => {
                    let rt = Runtime::new().map_err(|e| e.to_string())?;
                    // generator/value.rs: four of its largest outputs.
                    rt.set_memory_limit(512 * 1024 * 1024);
                    rt.set_max_stack_size(1024 * 1024);
                    let fuel = Arc::new(AtomicUsize::new(0));
                    let fuel_cb = Arc::clone(&fuel);
                    rt.set_interrupt_handler(Some(Box::new(move || {
                        fuel_cb.fetch_add(1, Ordering::Relaxed) >= 100_000
                    })));
                    guard.insert((rt, fuel))
                }
            };
            fuel.store(0, Ordering::Relaxed);
            let mut resolver = rquickjs::loader::BuiltinResolver::default();
            let mut loader = rquickjs::loader::BuiltinLoader::default();
            for (name, code) in &self.modules {
                resolver.add_module(name);
                let src = if name == &self.entry
                    && let Some(ref generated) = lazy_entry
                {
                    generated.as_bytes()
                } else {
                    code.as_bytes()
                };
                loader.add_module(name, src.to_vec());
            }
            rt.set_loader(resolver, loader);
            // Fresh isolated Context per evaluation: no Date, Performance, OS, filesystem,
            // network, timers, process, or cross-file global state leakage.
            let ctx = Context::custom::<(
                intrinsic::Eval,
                intrinsic::Json,
                intrinsic::TypedArrays,
                intrinsic::MapSet,
                intrinsic::Promise,
            )>(rt)
            .map_err(|e| e.to_string())?;
            let out = self.run_ir_in_context(&ctx, lazy_entry.as_deref());
            rt.run_gc();
            out
        })
    }

    fn run_ir_in_context(
        &self,
        ctx: &Context,
        lazy_entry: Option<&str>,
    ) -> Result<value::Data, String> {
        let output = ctx.with(|ctx| -> Result<Vec<u8>, String> {
            let run = || -> rquickjs::Result<Vec<u8>> {
                ctx.eval::<(), _>(r#"
                    Math.random = () => { throw new Error('use rng(seed) from @origingame/engine/author'); };
                    delete globalThis.SharedArrayBuffer;
                    delete globalThis.Atomics;
                    // All executable source must pass the tracked TS transform,
                    // including exponentiation's software Math.pow lowering.
                    for (const f of [function(){}, async function(){}, function*(){}, async function*(){}]) {
                        Object.defineProperty(Object.getPrototypeOf(f), 'constructor', {value: undefined});
                    }
                    delete globalThis.eval;
                    delete globalThis.Function;
                "#)?;
                // QuickJS's default transcendental functions use the host C
                // library. Use the same software libm on every cook host.
                let math: rquickjs::Object = ctx.globals().get("Math")?;
                for (name, f) in [
                    ("sin", libm::sin as fn(f64) -> f64), ("cos", libm::cos),
                    ("tan", libm::tan), ("asin", libm::asin), ("acos", libm::acos),
                    ("atan", libm::atan), ("sinh", libm::sinh), ("cosh", libm::cosh),
                    ("tanh", libm::tanh), ("asinh", libm::asinh), ("acosh", libm::acosh),
                    ("atanh", libm::atanh), ("exp", libm::exp), ("expm1", libm::expm1),
                    ("log", libm::log), ("log1p", libm::log1p), ("log2", libm::log2),
                    ("log10", libm::log10), ("sqrt", libm::sqrt), ("cbrt", libm::cbrt),
                ] { math.set(name, rquickjs::function::Func::from(f))?; }
                math.set("pow", rquickjs::function::Func::from(libm::pow as fn(f64, f64) -> f64))?;
                math.set("atan2", rquickjs::function::Func::from(libm::atan2 as fn(f64, f64) -> f64))?;
                math.set("hypot", rquickjs::function::Func::from(|v: rquickjs::function::Rest<f64>| {
                    v.0.into_iter().fold(0.0, libm::hypot)
                }))?;
                fn procgen_invoke<'js>(
                    ctx: rquickjs::Ctx<'js>,
                    name: String,
                    args: rquickjs::TypedArray<'js, u8>,
                ) -> rquickjs::Result<rquickjs::TypedArray<'js, u8>> {
                    // SAFETY: copy/read synchronously while no JS runs.
                    let bytes = match unsafe { args.as_bytes() } {
                        Some(b) => b,
                        None => return Err(rquickjs::Exception::throw_message(&ctx, "detached __procgen buffer")),
                    };
                    match og_generation::invoke(&name, bytes) {
                        Ok(out) => rquickjs::TypedArray::new(ctx.clone(), out),
                        Err(e) => Err(rquickjs::Exception::throw_message(&ctx, &e)),
                    }
                }
                ctx.globals().set("__procgen", Function::new(ctx.clone(), procgen_invoke)?)?;
                // generator_value.js: an object's own string and symbol keys,
                // counted without making a string per typed-array element.
                ctx.globals().set(
                    "__ownKeyCount",
                    Function::new(ctx.clone(), |o: rquickjs::Object| {
                        o.own_keys::<rquickjs::Atom>(rquickjs::Filter::new().string().symbol())
                            .len()
                    })?,
                )?;
                author::install(&ctx, Arc::clone(&self.author_inputs))?;
                ctx.globals().set("__context", ctx.json_parse(self.context.as_bytes())?)?;
                let encode: Function = ctx.eval(include_str!("generator_value.js"))?;
                let source = lazy_entry.unwrap_or_else(|| {
                    self.modules
                        .get(&self.entry)
                        .expect("prepared entry")
                        .as_str()
                });
                let (m, p) = Module::declare(ctx.clone(), self.entry.as_str(), source.as_bytes())?.eval()?;
                p.finish::<()>()?;
                let value: rquickjs::Value = match self.export {
                    Export::Value => m.get("default")?,
                    Export::Records => {
                        // Canonical IR sorts object keys. Preserve declaration
                        // order explicitly, as the runtime's wire layout does.
                        let registry: rquickjs::Object = Module::import(&ctx, "@origingame/engine/records.ts")?.finish()?;
                        let consume: Function = registry.get("consumeRecords")?;
                        let snapshot: Function = ctx.eval(r#"(exports, consume) => {
                            const declared = [];
                            consume(token => declared.push(token));
                            const entries = Object.entries(exports);
                            return Object.fromEntries(entries.map(([name, token]) => {
                                if (name === 'default' || !declared.includes(token))
                                    throw new Error('schema entries export only named record tokens; put helpers in lib/');
                                return [name, {...token, fields: Object.entries(token.fields).map(([name, spec]) => ({name, ...spec}))}];
                            }));
                        }"#)?;
                        snapshot.call((m.namespace()?, consume))?
                    }
                    Export::Call => {
                        let f: Function = m.get("default")?;
                        let context: rquickjs::Value = ctx.eval("Object.freeze(__context)")?;
                        f.call((context,))?
                    }
                };
                let bytes: rquickjs::TypedArray<u8> = encode.call((value,))?;
                // SAFETY: copy immediately; no JS runs while this slice exists.
                Ok(unsafe { bytes.as_bytes() }.ok_or(rquickjs::Error::Unknown)?.to_vec())
            };
            run().catch(&ctx).map_err(|e| format!("{}: {e}", self.entry))
        })?;
        value::Data::from_bytes(output).map_err(|e| format!("{}: {e}", self.entry))
    }
}

/// A heightfield uses metres, not a normalised 0..1 image. Range mapping is
/// exclusively the terrain file's explicit `height` setting.
#[derive(Serialize, Deserialize, og_core::reflect::source::schemars::JsonSchema)]
#[schemars(crate = "og_core::reflect::source::schemars")]
#[serde(deny_unknown_fields)]
pub struct Heightfield {
    /// Sample columns; 2..4097. Together with rows, fixes the height count.
    pub columns: u32,
    /// Sample rows; 2..4097, ordered from -z to +z.
    pub rows: u32,
    /// Finite row-major heights in metres; never normalised or clipped.
    #[schemars(extend("x-og-unit" = "m"))]
    pub heights: Vec<f32>,
}

impl Heightfield {
    pub fn schema() -> &'static og_core::reflect::source::InputSchema<Self> {
        static SCHEMA: std::sync::OnceLock<og_core::reflect::source::InputSchema<Heightfield>> =
            std::sync::OnceLock::new();
        SCHEMA.get_or_init(|| {
            og_core::reflect::source::InputSchema::new().expect("heightfield input schema")
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        if !(2..=4097).contains(&self.columns)
            || !(2..=4097).contains(&self.rows)
            || self.heights.len() as u64 != u64::from(self.columns) * u64::from(self.rows)
            || self.heights.iter().any(|v| !v.is_finite())
        {
            return Err("a heightfield needs columns/rows in 2..4097 and columns × rows finite heights in metres".into());
        }
        Ok(())
    }
}

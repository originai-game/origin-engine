//! Unified transactional authoring (`og apply` + CLI shortcuts `og set`, `og mv`, `og rm`).
//!
//! Supports direct TypeScript authoring (`write`), semantic AST literal/table/scene
//! patching (`patchTable`, `patchScene`, `patchLiteral`), binary media import
//! (`importAsset`), extension pack install (`installPack`), localization sync
//! (`syncStrings`), reference-rewriting `move`, and reference-checked `remove` —
//! all sharing one atomic rollback transaction with optional `dryRun` and `cook`.

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::commands::authoring::{commit as authoring_commit, paths};
use crate::output_error::OgCliError;
use og_author::generator::source::{Edit, Source};
use og_author::source_transaction::{self as transaction, Plan};
use og_cook::cook::{
    prefab::{self, Flattener},
    source_index, source_project,
};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    io::Read,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

fn default_true() -> bool {
    true
}

/// Request payload for `og apply` and the MCP `apply` tool.
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ApplyReq {
    /// Ordered operations in one atomic transaction. For a runnable UI/HUD write example see `og api show apply-ui`.
    pub ops: Vec<ApplyOp>,
    /// Validate and return the planned file changes without mutating disk.
    #[serde(default)]
    pub dry_run: bool,
    /// Run incremental cook after validation (default true).
    #[serde(default = "default_true")]
    pub cook: bool,
}

/// Binary extension pack families installable via [`ApplyOp::InstallPack`].
#[derive(Clone, Copy, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub enum PackKind {
    Vfx,
    Anim,
    Font,
    Materials,
}

impl PackKind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Vfx => "vfx",
            Self::Anim => "anim",
            Self::Font => "font",
            Self::Materials => "materials",
        }
    }
}

/// One typed authoring operation inside [`ApplyReq`].
#[derive(Clone, Debug, Deserialize, Serialize, JsonSchema)]
#[serde(tag = "op", rename_all = "camelCase", deny_unknown_fields)]
pub enum ApplyOp {
    /// Write or replace a project-relative file (TypeScript, scene, table, shader, etc.).
    Write {
        path: String,
        content: String,
        #[serde(default)]
        force: bool,
    },
    /// Patch or unset one field of a `file.table` row addressed by literal `id`.
    PatchTable {
        table: String,
        row: String,
        field: String,
        #[serde(default)]
        value: Option<Value>,
        #[serde(default)]
        unset: bool,
    },
    /// Patch or unset one source-bound component field on a scene or prefab entity.
    PatchScene {
        scene: String,
        entity: String,
        component: String,
        field: String,
        #[serde(default)]
        value: Option<Value>,
        #[serde(default)]
        unset: bool,
    },
    /// Patch or unset one literal JSON Pointer on `project` or any content ID.
    PatchLiteral {
        id: String,
        pointer: String,
        #[serde(default)]
        value: Option<Value>,
        #[serde(default)]
        unset: bool,
    },
    /// Append a scatter pin edit (`pinAt` or `pinArea`) to a scatter content declaration.
    PinScatter {
        id: String,
        #[serde(default)]
        pin_at: Option<String>,
        #[serde(default)]
        pin_area: Option<String>,
        #[serde(default)]
        within: Option<f64>,
        #[serde(default)]
        clear: Option<f64>,
    },
    /// Import raw binary media (PNG/GLB/WAV/MP4/GIF...) into assets/ + checked content declarations.
    ImportAsset {
        paths: Vec<String>,
        #[serde(default)]
        to: Option<String>,
        #[serde(default)]
        role: Option<String>,
        #[serde(default)]
        force: bool,
    },
    /// Install a VFX, animation, font, or materials extension pack atomically.
    InstallPack {
        kind: PackKind,
        /// A pack's name (bundled, in this checkout, or of this engine's release) or its directory.
        pack: String,
        /// Kind `vfx`: install only these effects (`muzzle`, as `og api list --kind vfx` names them
        /// after the pack) with the emitters, textures and sounds they reference, instead of the
        /// whole pack. A later install with other effects adds them to the ones installed.
        #[serde(default)]
        effects: Vec<String>,
        #[serde(default)]
        force: bool,
        #[serde(default, rename = "anyEngine")]
        any_engine: bool,
    },
    /// Create or synchronize a localization string table from extracted usages.
    SyncStrings {
        #[serde(default)]
        locale: Option<String>,
        #[serde(default)]
        sync: bool,
        #[serde(default)]
        force: bool,
    },
    /// Move a content ID or raw `assets/...` path and rewrite static TS references.
    Move { from: String, to: String },
    /// Remove content IDs, project-owned paths, or installed extensions.
    Remove {
        targets: Vec<String>,
        #[serde(default)]
        force: bool,
    },
}

/// Structured outcome returned by `og apply` (and `set`/`mv`/`rm`).
#[derive(Clone, Debug, Serialize, JsonSchema)]
#[serde(rename_all = "camelCase")]
pub struct ApplyResp {
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub kind: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub dry_run: Option<bool>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub ids: Vec<String>,
    pub files: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wired: Vec<String>,
    pub cooked: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub validated: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub assets: Option<Vec<Value>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub code: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub file: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub column: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referenced_by: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub diagnostics: Option<Vec<Value>>,
}

impl ApplyResp {
    fn success(
        kind: Option<&str>,
        ids: Vec<String>,
        files: Vec<String>,
        wired: Vec<String>,
        cooked: bool,
    ) -> Self {
        Self {
            ok: true,
            kind: kind.map(str::to_owned),
            dry_run: None,
            ids,
            files,
            wired,
            cooked,
            validated: None,
            assets: None,
            code: None,
            error: None,
            file: None,
            line: None,
            column: None,
            path: None,
            referenced_by: None,
            diagnostics: None,
        }
    }

    fn source_diagnostic(diag: og_author::generator::source::Diagnostic) -> Self {
        Self {
            ok: false,
            kind: None,
            dry_run: None,
            ids: Vec::new(),
            files: Vec::new(),
            wired: Vec::new(),
            cooked: false,
            validated: None,
            assets: None,
            code: Some(diag.code.into()),
            error: Some(diag.to_string()),
            file: Some(diag.file),
            line: Some(diag.location.line as u32),
            column: Some(diag.location.column as u32),
            path: Some(diag.path),
            referenced_by: None,
            diagnostics: None,
        }
    }
}

enum PatchOutcome {
    Applied,
    Diagnostic(og_author::generator::source::Diagnostic),
}

fn target_file(
    root: &Path,
    project: &source_project::Project,
    plan: &Plan,
    id: &str,
) -> Result<String, String> {
    if id == "project" {
        return Ok("project.ts".into());
    }
    if let Ok(candidate) = paths::content_file(project, id)
        && let Some(change) = plan.get(&candidate)
    {
        return if change.after.is_some() {
            Ok(candidate)
        } else {
            Err(format!("content ID {id} was removed earlier in this batch"))
        };
    }
    let index = source_index::Index::open(root, project).map_err(|e| e.to_string())?;
    index
        .entries
        .get(id)
        .map(|e| e.file.clone())
        .ok_or_else(|| format!("unknown content ID {id}"))
}

fn plan_text_overrides(plan: &Plan) -> BTreeMap<String, String> {
    let mut overrides = BTreeMap::new();
    for (file, change) in plan.iter() {
        if let Some(bytes) = &change.after
            && let Ok(text) = std::str::from_utf8(bytes)
        {
            overrides.insert(file.clone(), text.to_owned());
        }
    }
    overrides
}

fn apply_source_patch(
    plan: &mut Plan,
    root: &Path,
    file: &str,
    pointer: &str,
    value: Option<Value>,
) -> Result<PatchOutcome, String> {
    let text = transaction::text(plan, root, file)?;
    let source = Source::new(file, &text);
    let old = match source.field(pointer) {
        Ok(f) => f,
        Err(diag) => return Ok(PatchOutcome::Diagnostic(diag)),
    };
    let candidate = match value {
        Some(value) => match source.patch(
            &text,
            &[Edit {
                path: pointer.into(),
                expected: old.value,
                value,
            }],
        ) {
            Ok(c) => c,
            Err(diag) => return Ok(PatchOutcome::Diagnostic(diag)),
        },
        None => match source.unset(&text, pointer) {
            Ok(c) => c,
            Err(diag) => return Ok(PatchOutcome::Diagnostic(diag)),
        },
    };
    transaction::put(plan, root, file, Some(candidate.into_bytes()), true)?;
    Ok(PatchOutcome::Applied)
}

fn validate_ts_syntax(path: &str, content: &str) -> Result<(), String> {
    if !path.ends_with(".ts") && !path.ends_with(".tsx") {
        return Ok(());
    }
    let allocator = oxc_allocator::Allocator::default();
    let source_type = oxc_span::SourceType::from_path(path).unwrap_or_else(|_| {
        if path.ends_with(".tsx") {
            oxc_span::SourceType::tsx()
        } else {
            oxc_span::SourceType::ts()
        }
    });
    let parsed = oxc_parser::Parser::new(&allocator, content, source_type).parse();
    if let Some(err) = parsed.diagnostics.first() {
        return Err(format!("{path}: TypeScript syntax error: {err}"));
    }
    Ok(())
}

fn declaration(kind: &str, value: &Value) -> String {
    format!(
        "import {{ file, ref }} from '@origingame/engine/author';\nexport default file[{}]({});\n",
        json!(kind),
        og_author::generator::source::author_literal(value, "ref")
    )
}

struct Staging(PathBuf);

impl Staging {
    fn new(root: &Path, copy_project: bool) -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let dir = loop {
            let candidate = root.join(format!(
                ".og/apply-stage-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir_all(root.join(".og")).map_err(|e| e.to_string())?;
            match fs::create_dir(&candidate) {
                Ok(()) => break candidate,
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        };
        let stage = Self(dir);
        if copy_project {
            copy_project_tree(root, &stage.0)?;
        } else if root.join("og-project.json").is_file() {
            fs::copy(
                root.join("og-project.json"),
                stage.0.join("og-project.json"),
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(stage)
    }

    fn merge(&self, root: &Path, plan: &mut Plan, force: bool) -> Result<(), String> {
        let mut stack = vec![self.0.clone()];
        while let Some(dir) = stack.pop() {
            for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
                let entry = entry.map_err(|e| e.to_string())?;
                if entry.file_name().to_string_lossy().starts_with('.') {
                    continue;
                }
                let path = entry.path();
                if path.is_dir() {
                    stack.push(path);
                } else if path.is_file() {
                    let rel = path
                        .strip_prefix(&self.0)
                        .map_err(|e| e.to_string())?
                        .to_string_lossy()
                        .replace('\\', "/");
                    let bytes = fs::read(&path).map_err(|e| e.to_string())?;
                    if transaction::read(root, &rel)?.as_deref() != Some(bytes.as_slice()) {
                        transaction::put(plan, root, &rel, Some(bytes), force)?;
                    }
                }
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

fn copy_project_tree(from: &Path, to: &Path) -> Result<(), String> {
    for entry in fs::read_dir(from).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name();
        let name_str = name.to_string_lossy();
        if matches!(
            name_str.as_ref(),
            ".og" | "node_modules" | "cooked" | "og-out" | "dist" | "target" | ".git"
        ) {
            continue;
        }
        let src = entry.path();
        let dst = to.join(&name);
        let meta = fs::symlink_metadata(&src).map_err(|e| e.to_string())?;
        if meta.file_type().is_symlink() {
            continue;
        }
        if meta.is_dir() {
            fs::create_dir_all(&dst).map_err(|e| e.to_string())?;
            copy_project_tree(&src, &dst)?;
        } else if meta.is_file() {
            fs::copy(&src, &dst).map_err(|e| e.to_string())?;
        }
    }
    Ok(())
}

/// Core transactional executor shared by `og apply`, `og set`, `og mv`, `og rm`, and MCP `apply`.
pub fn execute_apply(
    ctx: &ProjectCtx,
    req: ApplyReq,
    kind_label: Option<&str>,
) -> Result<ActionOutput<ApplyResp>, OgCliError> {
    if req.ops.is_empty() {
        return Err(OgCliError::new(
            "CLI_INVALID_ARGS",
            "apply requires at least one operation in `ops`",
        ));
    }
    let root = ctx.require_root()?;
    let dry_run = req.dry_run || ctx.dry_run;
    let project = source_project::Project::open(root)
        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e.to_string()))?;

    let mut plan = Plan::new();
    let mut ids: Vec<String> = Vec::new();
    let mut wired: Vec<String> = Vec::new();
    let mut asset_inputs: Vec<(String, &'static str)> = Vec::new();
    let mut forced_remove = false;
    let mut remove_refs: Option<Vec<String>> = None;

    for op in req.ops {
        match op {
            ApplyOp::Write {
                path,
                content,
                force,
            } => {
                validate_ts_syntax(&path, &content)
                    .map_err(|e| OgCliError::new("CLI_SYNTAX_ERROR", e))?;
                transaction::put(&mut plan, root, &path, Some(content.into_bytes()), force)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
            }
            ApplyOp::PatchTable {
                table,
                row,
                field,
                value,
                unset,
            } => {
                let effective = match (unset, value) {
                    (true, None) => None,
                    (false, Some(v)) => Some(v),
                    _ => {
                        return Err(OgCliError::new(
                            "CLI_INVALID_ARGS",
                            "patchTable needs either `value` or `unset: true`",
                        ));
                    }
                };
                let file = target_file(root, &project, &plan, &table)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                let text = transaction::text(&plan, root, &file)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                let source = Source::new(&file, &text);
                let pointer = match source.table_row_field_pointer(&row, &field) {
                    Ok(p) => p,
                    Err(diag) => {
                        return Ok(
                            ActionOutput::new(ApplyResp::source_diagnostic(diag)).with_exit_code(1)
                        );
                    }
                };
                if let PatchOutcome::Diagnostic(diag) =
                    apply_source_patch(&mut plan, root, &file, &pointer, effective)
                        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?
                {
                    return Ok(
                        ActionOutput::new(ApplyResp::source_diagnostic(diag)).with_exit_code(1)
                    );
                }
                ids.push(table);
            }
            ApplyOp::PatchScene {
                scene,
                entity,
                component,
                field,
                value,
                unset,
            } => {
                let effective = match (unset, value) {
                    (true, None) => None,
                    (false, Some(v)) => Some(v),
                    _ => {
                        return Err(OgCliError::new(
                            "CLI_INVALID_ARGS",
                            "patchScene needs either `value` or `unset: true`",
                        ));
                    }
                };
                let overrides = plan_text_overrides(&plan);
                let documents = prefab::documents(root, &overrides)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                let doc = documents.get(&scene).ok_or_else(|| {
                    OgCliError::new(
                        "CLI_SOURCE_ERROR",
                        "expected a scene or prefab ID; generated entities must be edited at their generator",
                    )
                })?;
                let schemas = doc
                    .records
                    .iter()
                    .map(|(n, r)| (n.clone(), r.schema.clone()))
                    .collect();
                let mut flat = Flattener::new(&documents, &schemas);
                let nodes = if doc.prefab {
                    vec![
                        flat.prefab(&scene)
                            .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e.0))?,
                    ]
                } else {
                    flat.scene(&scene, doc)
                        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e.0))?
                };
                let matches: Vec<_> = nodes
                    .iter()
                    .flat_map(|n| {
                        n.walk().into_iter().map(move |(p, child)| {
                            (
                                if p.is_empty() {
                                    n.name.clone()
                                } else {
                                    format!("{}/{p}", n.name)
                                },
                                child,
                            )
                        })
                    })
                    .filter(|(path, n)| n.name == entity || *path == entity)
                    .collect();
                let [(_, node)] = matches.as_slice() else {
                    return Err(OgCliError::new(
                        "CLI_SOURCE_ERROR",
                        format!(
                            "entity {entity:?} is missing or ambiguous; give its root/child path"
                        ),
                    ));
                };
                let site = node
                    .sites
                    .get(&format!("{component}.{field}"))
                    .ok_or_else(|| {
                        OgCliError::new(
                            "CLI_SOURCE_ERROR",
                            "field is generated, not source-bound; edit its generator",
                        )
                    })?;
                if let PatchOutcome::Diagnostic(diag) =
                    apply_source_patch(&mut plan, root, &site.file, &site.path, effective)
                        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?
                {
                    return Ok(
                        ActionOutput::new(ApplyResp::source_diagnostic(diag)).with_exit_code(1)
                    );
                }
                ids.push(scene);
            }
            ApplyOp::PatchLiteral {
                id,
                pointer,
                value,
                unset,
            } => {
                let effective = match (unset, value) {
                    (true, None) => None,
                    (false, Some(v)) => Some(v),
                    _ => {
                        return Err(OgCliError::new(
                            "CLI_INVALID_ARGS",
                            "patchLiteral needs either `value` or `unset: true`",
                        ));
                    }
                };
                let file = target_file(root, &project, &plan, &id)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                if let PatchOutcome::Diagnostic(diag) =
                    apply_source_patch(&mut plan, root, &file, &pointer, effective)
                        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?
                {
                    return Ok(
                        ActionOutput::new(ApplyResp::source_diagnostic(diag)).with_exit_code(1)
                    );
                }
                ids.push(id);
            }
            ApplyOp::PinScatter {
                id,
                pin_at,
                pin_area,
                within,
                clear,
            } => {
                if pin_at.is_some() == pin_area.is_some() {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        "pinScatter requires exactly one of `pinAt` or `pinArea`",
                    ));
                }
                if pin_area.is_some() && within.is_some() {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        "`within` only applies to `pinAt`",
                    ));
                }
                let file = target_file(root, &project, &plan, &id)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                let text = transaction::text(&plan, root, &file)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                transaction::put(&mut plan, root, &file, Some(text.as_bytes().to_vec()), true)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                let within_str = within.map(|v| v.to_string());
                let clear_str = clear.map(|v| v.to_string());
                let edit = crate::gen_preview::pin_edit(
                    root,
                    &id,
                    pin_at.as_deref(),
                    pin_area.as_deref(),
                    within_str.as_deref(),
                    clear_str.as_deref(),
                )
                .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                let source = Source::new(&file, &text);
                let (pointer, value) = match source
                    .field("/edits")
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e.to_string()))?
                    .value
                {
                    Some(Value::Array(edits)) => (format!("/edits/{}", edits.len()), edit),
                    Some(_) => {
                        return Err(OgCliError::new(
                            "CLI_SOURCE_ERROR",
                            format!("{file}: edits is not a literal list"),
                        ));
                    }
                    None => ("/edits".into(), json!([edit])),
                };
                if let PatchOutcome::Diagnostic(diag) =
                    apply_source_patch(&mut plan, root, &file, &pointer, Some(value))
                        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?
                {
                    return Ok(
                        ActionOutput::new(ApplyResp::source_diagnostic(diag)).with_exit_code(1)
                    );
                }
                ids.push(id);
            }
            ApplyOp::ImportAsset {
                paths: raw_paths,
                to,
                role,
                force,
            } => {
                if raw_paths.is_empty() {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        "importAsset requires at least one source path",
                    ));
                }
                for raw_src in raw_paths {
                    let from_path = ctx.resolve_caller_path(&raw_src);
                    let extension = from_path
                        .extension()
                        .and_then(|e| e.to_str())
                        .unwrap_or("")
                        .to_ascii_lowercase();
                    let import_kind = match extension.as_str() {
                        "png" | "jpg" | "jpeg" | "webp" | "avif" | "svg" | "ktx2" | "hdr"
                        | "exr" => "texture",
                        "gif" => "flipbook",
                        "glb" | "gltf" | "vox" => "model",
                        "wav" | "ogg" | "mp3" | "flac" | "opus" => "sound",
                        "mp4" | "webm" | "mov" => "video",
                        _ => {
                            return Err(OgCliError::new(
                                "CLI_SOURCE_ERROR",
                                format!(
                                    "unsupported raw asset extension .{extension}; expected image, mesh, audio or video"
                                ),
                            ));
                        }
                    };
                    let stem = from_path
                        .file_stem()
                        .and_then(|s| s.to_str())
                        .ok_or_else(|| {
                            OgCliError::new("CLI_SOURCE_ERROR", "asset name must be UTF-8")
                        })?;
                    let target = to.as_deref().unwrap_or("base/imports");
                    let id = if target
                        .split_once('/')
                        .is_some_and(|(m, _)| project.modules.contains_key(m))
                    {
                        format!("{}/{stem}", target.trim_end_matches('/'))
                    } else {
                        let target = target.trim_start_matches("assets/").trim_end_matches('/');
                        format!("base/{target}/{stem}")
                    };
                    let file = paths::content_file(&project, &id)
                        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                    let (module, stem_rel) = id.split_once('/').unwrap();
                    let module_root = &project.modules[module].root;
                    let raw = format!("assets/{stem_rel}.{extension}");
                    let raw_file = if module_root.is_empty() {
                        raw.clone()
                    } else {
                        format!("{module_root}/{raw}")
                    };
                    if plan.contains_key(&file) || plan.contains_key(&raw_file) {
                        return Err(OgCliError::new(
                            "CLI_SOURCE_ERROR",
                            format!(
                                "multiple assets map to {file}; use distinct names or separate `to` directories"
                            ),
                        ));
                    }
                    let bytes = fs::read(&from_path).map_err(|e| {
                        OgCliError::new("CLI_SOURCE_ERROR", format!("{}: {e}", from_path.display()))
                    })?;
                    transaction::put(&mut plan, root, &raw_file, Some(bytes), force)
                        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                    if matches!(extension.as_str(), "gltf" | "glb") {
                        stage_gltf_deps(root, &from_path, &raw_file, force, &mut plan)
                            .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                    }
                    let mut data = match import_kind {
                        "video" => json!({"source": raw}),
                        "flipbook" => json!({"sources": [{"source": raw}]}),
                        _ => json!({"kind": import_kind, "source": raw}),
                    };
                    if let Some(role_val) = role.as_deref() {
                        if import_kind == "texture"
                            && ["color", "cutout", "normal", "linear", "single", "pixel"]
                                .contains(&role_val)
                        {
                            data["usage"] = json!(role_val);
                        } else if import_kind == "flipbook"
                            && ["color", "linear", "pixel"].contains(&role_val)
                        {
                            data["filter"] = json!(if role_val == "pixel" {
                                "nearest"
                            } else {
                                "linear"
                            });
                        } else {
                            return Err(OgCliError::new(
                                "CLI_INVALID_ARGS",
                                "role accepts texture usage: color/cutout/normal/linear/single/pixel; GIF accepts color/linear/pixel",
                            ));
                        }
                    }
                    let factory = match import_kind {
                        "video" | "flipbook" => import_kind,
                        _ => "import",
                    };
                    transaction::put(
                        &mut plan,
                        root,
                        &file,
                        Some(declaration(factory, &data).into_bytes()),
                        force,
                    )
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                    asset_inputs.push((id.clone(), import_kind));
                    ids.push(id);
                }
            }
            ApplyOp::InstallPack {
                kind,
                pack,
                effects,
                force,
                any_engine,
            } => {
                let install = PackInstall {
                    kind,
                    pack: &pack,
                    effects: &effects,
                    force,
                    any_engine,
                };
                install_pack(ctx, root, &mut plan, install)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
            }
            ApplyOp::SyncStrings {
                locale,
                sync,
                force,
            } => {
                let locale = locale.as_deref().unwrap_or("en");
                if locale.is_empty()
                    || !locale
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
                {
                    return Err(OgCliError::new("CLI_INVALID_ARGS", "invalid locale tag"));
                }
                let mut extracted = crate::i18n::extract(root)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                let index = source_index::Index::open(root, &project)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e.to_string()))?;
                let tables = og_cook::cook::strings_extract::read_tables(root, &project, &index)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                let existing = tables
                    .iter()
                    .find(|(_, table)| table.locale == locale)
                    .map(|(path, _)| path.clone());
                if existing.is_some() && !sync && !force {
                    return Err(OgCliError::new(
                        "CLI_SOURCE_ERROR",
                        format!("locale {locale} exists; set sync=true to add missing keys"),
                    ));
                }
                let file = existing.unwrap_or_else(|| format!("content/strings/{locale}.ts"));
                let stage =
                    Staging::new(root, true).map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                if !stage.0.join(&file).exists() {
                    let path = stage.0.join(&file);
                    fs::create_dir_all(path.parent().unwrap())
                        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e.to_string()))?;
                    fs::write(
                        path,
                        declaration(
                            "strings",
                            &json!({
                                "locale": locale,
                                "base": !tables.iter().any(|(_, t)| t.base),
                                "entries": {}
                            }),
                        ),
                    )
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e.to_string()))?;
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
                og_cook::cook::strings_extract::write_base(&stage.0, &extracted)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                stage
                    .merge(root, &mut plan, true)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
            }
            ApplyOp::Move { from, to } => {
                let (moved_ids, moved_wired) =
                    paths::stage_move(root, &project, &mut plan, &from, &to)
                        .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                ids.extend(moved_ids);
                wired.extend(moved_wired);
            }
            ApplyOp::Remove { targets, force } => {
                let staged = paths::stage_remove(root, &project, &mut plan, &targets, force)
                    .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
                if staged.blocked_in_use {
                    let mut resp =
                        ApplyResp::success(None, Vec::new(), Vec::new(), Vec::new(), false);
                    resp.ok = false;
                    resp.code = Some("in_use".into());
                    resp.referenced_by = Some(staged.referenced_by.into_iter().collect());
                    return Ok(ActionOutput::new(resp).with_exit_code(1));
                }
                ids.extend(staged.ids);
                if force {
                    forced_remove = true;
                    remove_refs = Some(staged.referenced_by.into_iter().collect());
                }
            }
        }
    }

    if dry_run {
        let planned = plan.planned_files();
        ids.sort();
        ids.dedup();
        wired.sort();
        wired.dedup();
        let mut resp = ApplyResp::success(kind_label, ids, planned, wired, false);
        resp.dry_run = Some(true);
        return Ok(ActionOutput::new(resp));
    }

    if forced_remove {
        let result = authoring_commit::remove(root, &plan, req.cook)
            .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
        ids.sort();
        ids.dedup();
        wired.sort();
        wired.dedup();
        let mut resp = ApplyResp::success(kind_label, ids, result.files, wired, result.cooked);
        resp.validated = Some(result.validated);
        resp.diagnostics = Some(result.diagnostics);
        resp.referenced_by = remove_refs;
        return Ok(ActionOutput::new(resp));
    }

    let files = match authoring_commit::commit(root, &plan, req.cook) {
        Ok(files) => files,
        Err(err) if !err.diagnostics.is_empty() => {
            let mut resp =
                ApplyResp::success(kind_label, Vec::new(), Vec::new(), Vec::new(), false);
            resp.ok = false;
            resp.code = Some("CLI_CHECK_FAILED".into());
            resp.error = Some(err.message);
            resp.validated = Some(false);
            resp.diagnostics = Some(err.diagnostics);
            return Ok(ActionOutput::new(resp).with_exit_code(1));
        }
        Err(err) => return Err(OgCliError::new("CLI_SOURCE_ERROR", err.message)),
    };
    if let Ok(candidate) = source_project::Project::open(root)
        && let Ok(index) = source_index::Index::open(root, &candidate)
    {
        ids.extend(
            index
                .entries
                .values()
                .filter(|e| files.contains(&e.file))
                .map(|e| e.id.clone()),
        );
    }
    ids.sort();
    ids.dedup();
    wired.sort();
    wired.dedup();

    let mut resp = ApplyResp::success(kind_label, ids, files, wired, req.cook);
    if !asset_inputs.is_empty() && req.cook {
        let facts = collect_asset_facts(root, &asset_inputs)
            .map_err(|e| OgCliError::new("CLI_SOURCE_ERROR", e))?;
        resp.assets = Some(facts);
    }
    Ok(ActionOutput::new(resp))
}

fn stage_gltf_deps(
    root: &Path,
    from: &Path,
    raw_file: &str,
    force: bool,
    plan: &mut Plan,
) -> Result<(), String> {
    let document = gltf::Gltf::open(from).map_err(|e| format!("{}: {e}", from.display()))?;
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
        let destination = Path::new(raw_file)
            .parent()
            .unwrap()
            .join(local)
            .to_string_lossy()
            .replace('\\', "/");
        transaction::editable_path(root, &destination)?;
        if Path::new(local).is_absolute() || local.split('/').any(|p| p == "." || p == "..") {
            return Err(format!(
                "{}: dependency {uri:?} must stay under the model directory; use a self-contained GLB for external paths",
                from.display()
            ));
        }
        let parent = from
            .parent()
            .filter(|p| !p.as_os_str().is_empty())
            .unwrap_or(Path::new("."))
            .canonicalize()
            .map_err(|e| e.to_string())?;
        let dependency = parent
            .join(local)
            .canonicalize()
            .map_err(|e| format!("{}: dependency {uri}: {e}", from.display()))?;
        if !dependency.starts_with(&parent) {
            return Err(format!(
                "{}: dependency {uri:?} escapes the model directory through a symlink",
                from.display()
            ));
        }
        let bytes = fs::read(dependency)
            .map_err(|e| format!("{}: dependency {uri}: {e}", from.display()))?;
        if let Some(change) = plan.get(&destination) {
            if change.after.as_ref() != Some(&bytes) {
                return Err(format!(
                    "models disagree on shared dependency {destination}"
                ));
            }
        } else if transaction::read(root, &destination)?.as_ref() != Some(&bytes) {
            transaction::put(plan, root, &destination, Some(bytes), force)?;
        }
    }
    Ok(())
}

/// An [`ApplyOp::InstallPack`]'s fields.
struct PackInstall<'a> {
    kind: PackKind,
    pack: &'a str,
    effects: &'a [String],
    force: bool,
    any_engine: bool,
}

fn install_pack(
    ctx: &ProjectCtx,
    root: &Path,
    plan: &mut Plan,
    PackInstall {
        kind,
        pack,
        effects,
        force,
        any_engine,
    }: PackInstall<'_>,
) -> Result<(), String> {
    let kind_str = kind.as_str();
    if !effects.is_empty() && !matches!(kind, PackKind::Vfx) {
        return Err(format!(
            "effects selects from a vfx pack, not a {kind_str} pack"
        ));
    }
    let local_path = ctx.resolve_caller_path(pack);
    let mut extension = if local_path.join("extension.json").is_file() {
        Some(crate::ui::extensions::read(&local_path, false)?)
    } else {
        crate::ui::extensions::discover(root)?
            .into_iter()
            // Installed metadata no longer contains content/. Replace or extend from the original pack.
            .filter(|e| !(force || !effects.is_empty()) || !e.installed)
            .find(|e| e.manifest.kind == kind_str && e.manifest.name == pack)
    };
    let _download = if extension.is_none()
        && matches!(kind, PackKind::Vfx | PackKind::Anim)
        && !local_path.exists()
    {
        if pack.is_empty()
            || !pack
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || c == b'-' || c == b'_')
        {
            return Err(format!(
                "a remote {kind_str} pack name uses letters, digits, - and _"
            ));
        }
        let download = Staging(crate::ui::extensions::fetch_pack(kind_str, pack, root)?);
        extension = Some(crate::ui::extensions::read(&download.0.join(pack), false)?);
        Some(download)
    } else {
        None
    };
    let extension = extension.ok_or_else(|| {
        format!("unknown {kind_str} extension {pack}; supply its directory or bundled name")
    })?;
    if extension.manifest.kind != kind_str {
        return Err(format!("{pack} is not a {kind_str} extension"));
    }
    if let Some(minimum) = extension.manifest.min_engine.as_deref()
        && !any_engine
        && crate::project::semver(minimum) > crate::project::semver(crate::project::own_version())
    {
        return Err(format!(
            "{pack} requires engine {minimum}; set anyEngine=true to override this requirement"
        ));
    }
    // A selection adds to the effects already installed: files the game has as the pack gives
    // them stay, new ones are written, and one the game changed is refused without force. An
    // effect the listing names whose file the game has since removed is not installed: it does
    // not come back with another's install.
    let installed_assets = format!("assets/vfx/{}/assets.json", extension.manifest.name);
    let extends = !effects.is_empty()
        && !force
        && transaction::editable_path(root, &installed_assets)?.is_file();
    let only = if effects.is_empty() {
        None
    } else {
        let mut wanted = effects.to_vec();
        if extends {
            let installed = root.join(&installed_assets);
            let installed = installed.parent().expect("a pack directory");
            wanted.extend(
                crate::ui::extensions::pack_assets(installed)?
                    .effects
                    .iter()
                    .filter_map(|e| e["path"].as_str())
                    .filter_map(|p| p.strip_prefix("content/")?.strip_suffix(".ts"))
                    .filter(|name| {
                        root.join("content/vfx")
                            .join(&extension.manifest.name)
                            .join(format!("{name}.ts"))
                            .is_file()
                    })
                    .map(str::to_owned),
            );
        }
        Some(crate::ui::extensions::vfx_selection(&extension, &wanted)?)
    };
    let stage = Staging::new(root, false)?;
    let installed = crate::ui::extensions::install(&extension, &stage.0, only.as_ref())?;
    let assets = stage.0.join("assets");
    let pack_rel = installed.strip_prefix(&assets).map_err(|e| e.to_string())?;
    if extends {
        let listing = fs::read(stage.0.join(&installed_assets)).map_err(|e| e.to_string())?;
        transaction::put(plan, root, &installed_assets, Some(listing), true)?;
    }
    for parent in ["assets", "content", "sources"] {
        let relative = Path::new(parent).join(pack_rel);
        if stage.0.join(&relative).is_dir() && !extends {
            let file = relative.to_string_lossy().replace('\\', "/");
            let target = transaction::editable_path(root, &file)?;
            if target.try_exists().map_err(|e| e.to_string())? && !force {
                return Err(format!("{file} already exists; set force=true to replace"));
            }
            if force {
                for old in transaction::remove_tree(plan, root, &file)? {
                    if stage.0.join(&old).is_file() {
                        let change = plan.get_mut(&old).expect("planned owned file");
                        change.after = change.before.clone();
                    }
                }
            }
        }
    }
    stage.merge(root, plan, force)?;
    Ok(())
}

fn collect_asset_facts(
    root: &Path,
    asset_inputs: &[(String, &'static str)],
) -> Result<Vec<Value>, String> {
    use og_anim::cooked::BundleAnim;
    let bundle = og_cook::runtime::Bundle::open(&root.join("cooked")).map_err(|e| e.to_string())?;
    let mut facts = Vec::new();
    for (id, import_kind) in asset_inputs {
        let mut fact = json!({"id": id, "kind": import_kind});
        match *import_kind {
            "texture" => {
                let texture = bundle.load_texture(id).map_err(|e| e.to_string())?;
                fact["dimensions"] = json!([texture.meta.width, texture.meta.height]);
            }
            "model" => {
                let model = bundle.load_model(id).map_err(|e| e.to_string())?;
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
                let sound = bundle.load_sound(id).map_err(|e| e.to_string())?;
                fact["duration"] =
                    json!(sound.meta.frames as f64 / f64::from(sound.meta.sample_rate));
            }
            "video" => {
                let bytes = bundle.read(id).map_err(|e| e.to_string())?;
                let video = bundle.video(id, &bytes).map_err(|e| e.to_string())?;
                fact["dimensions"] = json!([video.width, video.height]);
                fact["duration"] = json!(video.seconds);
            }
            "flipbook" => {
                let sheet = bundle.load_flipbook(id).map_err(|e| e.to_string())?;
                fact["dimensions"] = json!(sheet.frames.first().map(|f| [f.rect[2], f.rect[3]]));
                fact["duration"] = json!(sheet.clips.first().map(|c| c.duration()));
                fact["frames"] = json!(sheet.clips.first().map(|c| c.frames.len()));
            }
            _ => {}
        }
        facts.push(fact);
    }
    Ok(facts)
}

// ── Typed Actions: ApplyAction, SetAction, MvAction, RmAction ────────────────

pub struct ApplyAction;

impl Action for ApplyAction {
    type Req = ApplyReq;
    type Resp = ApplyResp;

    const NAME: &'static str = "apply";
    const CLI_PATH: &'static str = "apply";
    const SUMMARY: &'static str = "Execute one or more authoring mutations (write, patchTable, patchScene, patchLiteral, pinScatter, importAsset, installPack, syncStrings, move, remove) in one checked transaction";
    const SCOPE: Scope = Scope::Author;

    fn run(&self, ctx: &ProjectCtx, req: ApplyReq) -> Result<ActionOutput<ApplyResp>, OgCliError> {
        execute_apply(ctx, req, Some("apply"))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SetReq {
    #[serde(default)]
    pub values: Vec<String>,
    #[serde(default)]
    pub batch: Option<String>,
    #[serde(default)]
    pub unset: bool,
    #[serde(default)]
    pub pin_at: Option<String>,
    #[serde(default)]
    pub pin_area: Option<String>,
    #[serde(default)]
    pub within: Option<f64>,
    #[serde(default)]
    pub clear: Option<f64>,
    #[serde(default = "default_true")]
    pub cook: bool,
}

pub struct SetAction;

impl Action for SetAction {
    type Req = SetReq;
    type Resp = ApplyResp;

    const NAME: &'static str = "set";
    const CLI_PATH: &'static str = "set";
    const SUMMARY: &'static str =
        "Edit project, table row, scene entity, or content literals in one checked transaction";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "values",
        required: false,
        variadic: true,
    }];

    fn run(&self, ctx: &ProjectCtx, req: SetReq) -> Result<ActionOutput<ApplyResp>, OgCliError> {
        if req.pin_at.is_some() || req.pin_area.is_some() {
            if req.unset || req.values.len() != 1 {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "pin requires one scatter ID and no --unset",
                ));
            }
            return execute_apply(
                ctx,
                ApplyReq {
                    ops: vec![ApplyOp::PinScatter {
                        id: req.values[0].clone(),
                        pin_at: req.pin_at,
                        pin_area: req.pin_area,
                        within: req.within,
                        clear: req.clear,
                    }],
                    dry_run: ctx.dry_run,
                    cook: req.cook,
                },
                Some("set"),
            );
        }
        let mut ops = Vec::new();
        if let Some(batch) = req.batch {
            if !req.values.is_empty() || req.unset {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "--batch cannot be combined with positional edits or --unset",
                ));
            }
            let text = read_input_source(ctx, &batch)?;
            let raw_items: Vec<Value> = serde_json::from_str(&text).map_err(|e| {
                OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!(
                        "batch must be a JSON array of {{id,path,value}} or {{id,path,unset:true}}: {e}"
                    ),
                )
            })?;
            if raw_items.is_empty() {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "batch must contain at least one edit",
                ));
            }
            for item in raw_items {
                let obj = item.as_object().ok_or_else(|| {
                    OgCliError::new("CLI_INVALID_ARGS", "batch edits must be objects")
                })?;
                if obj
                    .keys()
                    .any(|k| !["id", "path", "value", "unset"].contains(&k.as_str()))
                {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        "unknown batch edit field; expected id/path/value/unset",
                    ));
                }
                let id = obj
                    .get("id")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        OgCliError::new("CLI_INVALID_ARGS", "batch edit needs a string id")
                    })?
                    .to_owned();
                let pointer = obj
                    .get("path")
                    .and_then(Value::as_str)
                    .ok_or_else(|| {
                        OgCliError::new("CLI_INVALID_ARGS", "batch edit needs a string path")
                    })?
                    .to_owned();
                let unset = match obj.get("unset") {
                    None => false,
                    Some(Value::Bool(v)) => *v,
                    _ => {
                        return Err(OgCliError::new(
                            "CLI_INVALID_ARGS",
                            "unset must be a boolean",
                        ));
                    }
                };
                let value = match (unset, obj.get("value")) {
                    (true, None) => None,
                    (false, Some(v)) => Some(v.clone()),
                    _ => {
                        return Err(OgCliError::new(
                            "CLI_INVALID_ARGS",
                            "each batch edit needs exactly one of value or unset:true",
                        ));
                    }
                };
                ops.push(ApplyOp::PatchLiteral {
                    id,
                    pointer,
                    value,
                    unset,
                });
            }
        } else {
            let args: Vec<&str> = req.values.iter().map(String::as_str).collect();
            match (req.unset, args.as_slice()) {
                (false, [id, pointer, value]) => {
                    let parsed = serde_json::from_str(value).map_err(|e| {
                        OgCliError::new("CLI_INVALID_ARGS", format!("new value must be JSON: {e}"))
                    })?;
                    ops.push(ApplyOp::PatchLiteral {
                        id: (*id).into(),
                        pointer: (*pointer).into(),
                        value: Some(parsed),
                        unset: false,
                    });
                }
                (true, [id, pointer]) => {
                    ops.push(ApplyOp::PatchLiteral {
                        id: (*id).into(),
                        pointer: (*pointer).into(),
                        value: None,
                        unset: true,
                    });
                }
                (false, [table, row, field, value]) => {
                    let parsed = serde_json::from_str(value).map_err(|e| {
                        OgCliError::new("CLI_INVALID_ARGS", format!("new value must be JSON: {e}"))
                    })?;
                    ops.push(ApplyOp::PatchTable {
                        table: (*table).into(),
                        row: (*row).into(),
                        field: (*field).into(),
                        value: Some(parsed),
                        unset: false,
                    });
                }
                (true, [table, row, field]) => {
                    ops.push(ApplyOp::PatchTable {
                        table: (*table).into(),
                        row: (*row).into(),
                        field: (*field).into(),
                        value: None,
                        unset: true,
                    });
                }
                (false, [scene, entity, component, field, value]) => {
                    let parsed = serde_json::from_str(value).map_err(|e| {
                        OgCliError::new("CLI_INVALID_ARGS", format!("new value must be JSON: {e}"))
                    })?;
                    ops.push(ApplyOp::PatchScene {
                        scene: (*scene).into(),
                        entity: (*entity).into(),
                        component: (*component).into(),
                        field: (*field).into(),
                        value: Some(parsed),
                        unset: false,
                    });
                }
                (true, [scene, entity, component, field]) => {
                    ops.push(ApplyOp::PatchScene {
                        scene: (*scene).into(),
                        entity: (*entity).into(),
                        component: (*component).into(),
                        field: (*field).into(),
                        value: None,
                        unset: true,
                    });
                }
                _ => {
                    return Err(OgCliError::new(
                        "CLI_INVALID_ARGS",
                        "use og set <id|project> <pointer> <json>, <table> <row> <field> <json>, <scene> <entity> <component> <field> <json>, --unset without a value, or --batch file|-",
                    ));
                }
            }
        }
        execute_apply(
            ctx,
            ApplyReq {
                ops,
                dry_run: ctx.dry_run,
                cook: req.cook,
            },
            Some("set"),
        )
    }
}

fn read_input_source(ctx: &ProjectCtx, file: &str) -> Result<String, OgCliError> {
    if file == "-" {
        let mut text = String::new();
        std::io::stdin()
            .read_to_string(&mut text)
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", e.to_string()))?;
        return Ok(text);
    }
    let path = ctx.resolve_caller_path(file);
    fs::read_to_string(&path).map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{file}: {e}")))
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct MvReq {
    pub from: String,
    pub to: String,
    #[serde(default = "default_true")]
    pub cook: bool,
}

pub struct MvAction;

impl Action for MvAction {
    type Req = MvReq;
    type Resp = ApplyResp;

    const NAME: &'static str = "mv";
    const CLI_PATH: &'static str = "mv";
    const SUMMARY: &'static str = "Move assets or content and rewrite static references";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[
        PositionalArg {
            field: "from",
            required: true,
            variadic: false,
        },
        PositionalArg {
            field: "to",
            required: true,
            variadic: false,
        },
    ];

    fn run(&self, ctx: &ProjectCtx, req: MvReq) -> Result<ActionOutput<ApplyResp>, OgCliError> {
        execute_apply(
            ctx,
            ApplyReq {
                ops: vec![ApplyOp::Move {
                    from: req.from,
                    to: req.to,
                }],
                dry_run: ctx.dry_run,
                cook: req.cook,
            },
            Some("mv"),
        )
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RmReq {
    pub targets: Vec<String>,
    #[serde(default)]
    pub force: bool,
    #[serde(default = "default_true")]
    pub cook: bool,
}

pub struct RmAction;

impl Action for RmAction {
    type Req = RmReq;
    type Resp = ApplyResp;

    const NAME: &'static str = "rm";
    const CLI_PATH: &'static str = "rm";
    const SUMMARY: &'static str = "Remove project files, refusing referenced content unless forced";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "targets",
        required: true,
        variadic: true,
    }];

    fn run(&self, ctx: &ProjectCtx, req: RmReq) -> Result<ActionOutput<ApplyResp>, OgCliError> {
        execute_apply(
            ctx,
            ApplyReq {
                ops: vec![ApplyOp::Remove {
                    targets: req.targets,
                    force: req.force,
                }],
                dry_run: ctx.dry_run,
                cook: req.cook,
            },
            Some("rm"),
        )
    }
}

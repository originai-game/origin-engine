//! Project content enters the same source, plan, execute and output stages as
//! file importers, consuming canonical `OGAV\x01` author IR directly
//! generated from TS. The scaffold catalogue is removed in P1/P2/P3.
use super::*;
use crate::cook::{source_content, source_index, source_project, source_records, source_schemas};

/// Domains whose sole author entry is now a checked TS declaration. Keep this
/// separate from legacy type claims; the scanner must not accept their OGT.
pub(crate) const KINDS: &[(&str, Kind)] = &[
    ("effect-texture", &effect_texture::TEXTURE),
    ("surface", &surface::SURFACE),
    ("ui-part", &ui_part::UI_PART),
    ("particles", &effect::EMITTER),
    ("effect", &effect::EFFECT),
    ("vfx", &vfx::VFX),
    ("sound", &audio::SOUND),
    ("texture-array", &texture_array::TEXTURE_ARRAY),
    ("sfx", &sfx::SFX),
    ("environment", &environment::ENVIRONMENT),
    ("icons", &icons::ICONS),
    ("video", &video::VIDEO),
    ("timeline", &timeline::TIMELINE),
    ("field", &field::FIELD),
    ("terrain", &terrain::TERRAIN),
    ("navmesh", &navmesh::NAVMESH),
    ("shader", &shader_check::SHADER),
    ("post", &shader_check::POST),
    ("ui-material", &shader_check::UI_MATERIAL),
    ("strings", &strings::STRINGS),
    ("font-extension", &font_pack::FONT_PACK),
    ("rig", &anim::RIG),
    ("move", &anim::MOVE),
    ("lightmap", &lightmap::LIGHTMAP),
    ("tileset", &tilemap::TILESET),
    ("tilemap", &tilemap::TILEMAP),
    ("animgraph", &animgraph::GRAPH),
    ("vfx2d", &flipbook::FLIPBOOK),
    ("rig2d", &rig2d::RIG2D),
    ("flipbook", &flipbook::FLIPBOOK),
    ("scene", &scene::SCENE),
    ("prefab", &scene::PREFAB),
    ("scatter", &scene::SCENE),
    ("buildings", &scene::SCENE),
    ("model", &model::MODEL),
    ("table", &table::TABLE),
    ("district", &district::DISTRICT),
    ("place", &district::PLACE),
    ("behaviour", &behaviour::BEHAVIOUR),
    ("dialogue", &story::DIALOGUE),
    ("quest", &story::QUEST),
    ("materials", &district::MATERIALS),
    ("look", &look::LOOK),
];

/// Bind project-only canonical refs through actual scanned domain entries.
/// Does not evaluate content or manufacture a second cooked output.
pub fn project_assets(
    root: &Path,
    project: &source_project::Project,
) -> Result<BTreeMap<String, source_content::Output>, CookError> {
    let index = source_index::Index::open(root, project).map_err(|e| CookError(e.to_string()))?;
    bindings(
        root,
        project,
        &index,
        &scan::scan(&root.join("assets"))?.sources,
    )
}

pub(crate) fn bindings(
    root: &Path,
    project: &source_project::Project,
    index: &source_index::Index,
    sources: &[Source],
) -> Result<BTreeMap<String, source_content::Output>, CookError> {
    let mut graph = source_content::GraphBuilder::new(project, index);
    let mut outputs = catalogue(root, sources, &mut graph)?;
    // The static content index owns primary TS output identities. Bootstrap
    // resolves these without running content; cooking later checks their data.
    for entry in index.entries.values() {
        outputs.insert(
            entry.id.clone(),
            source_content::Output {
                entry: entry.id.clone(),
                kind: entry.kind.clone(),
                asset: entry.id.clone(),
            },
        );
    }
    Ok(outputs)
}

fn catalogue(
    root: &Path,
    sources: &[Source],
    graph: &mut source_content::GraphBuilder<'_>,
) -> Result<BTreeMap<String, source_content::Output>, CookError> {
    let mut bindings = BTreeMap::new();
    for source in sources {
        if source.rel.starts_with('@') {
            // A reference names its target by the kind content declares it
            // as (`particles`), which the domain may call otherwise (`emitter`).
            let declared = |name: &str| {
                KINDS
                    .iter()
                    .any(|(n, k)| *n == name && std::ptr::eq(*k, source.kind))
            };
            let kind = if declared(source.kind.name) {
                source.kind.name
            } else {
                KINDS
                    .iter()
                    .find(|(_, k)| std::ptr::eq(*k, source.kind))
                    .map_or(source.kind.name, |(name, _)| name)
            };
            graph.insert_engine_asset(&source.rel, kind);
        }
    }
    for source in sources.iter().filter(|s| {
        [&look::PALETTE, &look::LUT].contains(&s.kind)
            && !s.rel.starts_with('@')
            && s.path.starts_with(root.join("assets"))
    }) {
        let file = source
            .path
            .strip_prefix(root.join("assets"))
            .map_err(|e| CookError(e.to_string()))?
            .to_string_lossy()
            .replace('\\', "/");
        // Derived outputs can retain their producer's path or a synthetic
        // sibling path. Only real original scan entries define this catalogue.
        if source.rel != file || !source.path.is_file() {
            continue;
        }
        let stem = file
            .rsplit_once('.')
            .map_or(file.as_str(), |(stem, _)| stem);
        let id = format!("base/{stem}");
        let output = graph
            .insert_scanned(
                source_index::Entry {
                    id: id.clone(),
                    module: "base".into(),
                    file: format!("assets/{file}"),
                    factory: source.kind.name.into(),
                    kind: source.kind.name.into(),
                    digest: blake3::hash(&source.bytes).to_hex().to_string(),
                },
                source.rel.clone(),
            )
            .map_err(CookError)?;
        bindings.insert(id, output);
    }
    Ok(bindings)
}

/// What every cook of a project's content prepares before importing its
/// scanned `sources`: the rigs, the material libraries, the imports and the
/// models, then the bindings they make. The full cook and the partial ones
/// (`og check`'s timelines) share it, so district expansion finds the same
/// libraries in both. Answers the prepared content, the rigs and the
/// bindings.
#[allow(clippy::type_complexity)]
pub(crate) fn prepare(
    root: &Path,
    project: &source_project::Project,
    index: &source_index::Index,
    sources: &mut Vec<Source>,
    mut prepared: BTreeMap<String, source_content::Content>,
    form: &og_core::form::Form,
) -> Result<
    (
        BTreeMap<String, source_content::Content>,
        anim::Rigs,
        BTreeMap<String, source_content::Output>,
    ),
    CookError,
> {
    let (rig_content, rigs) = rigs(root, project, index)?;
    prepared.extend(rig_content);
    crate::cook::materials::prepare(root, project, index, sources, &mut prepared)?;
    imports::prepare(root, project, index, sources, &mut prepared)?;
    models(root, project, index, sources, &mut prepared, form)?;
    let bindings = bindings(root, project, index, sources)?;
    Ok((prepared, rigs, bindings))
}

/// Rig maps and moves are inputs of model preparation, which runs before terrain and
/// navigation can consume imported meshes. Retain their checked content for
/// the graph so the author entry is never evaluated again during this cook.
pub(crate) fn rigs(
    root: &Path,
    project: &source_project::Project,
    index: &source_index::Index,
) -> Result<(BTreeMap<String, source_content::Content>, anim::Rigs), CookError> {
    let mut evaluator = source_content::Evaluator::default();
    let mut content = BTreeMap::new();
    let mut rigs = anim::Rigs::default();
    for entry in index.entries.values().filter(|e| e.factory == "rig") {
        let checked = evaluator
            .evaluate(root, project, entry, &BTreeMap::new(), None)
            .map_err(|e| CookError(e.to_string()))?;
        let input: crate::cook::source_schemas::media::clips::Rig =
            checked.data().decode_file_value().map_err(CookError)?;
        let asset = og_anim::RigAsset {
            scheme: input.scheme.filter(|s| s != "auto"),
            bones: input
                .bones
                .into_iter()
                .map(|(bone, node)| {
                    let at = source_content::diagnostic(
                        checked.source(),
                        &entry.file,
                        &format!("/bones/{bone}"),
                        "",
                    );
                    (
                        og_anim::human_bone(&bone).expect("schema checked bone name"),
                        node,
                        at.location.line,
                    )
                })
                .collect(),
        };
        let at = source_content::diagnostic(checked.source(), &entry.file, "", "");
        asset
            .validate()
            .map_err(|e| CookError(format!("{at}{}", e.reason())))?;
        rigs.maps.insert(
            entry.id.clone(),
            anim::PreparedRig {
                asset,
                hash: hash_bytes(checked.data().as_bytes()),
                diagnostic: at.to_string(),
            },
        );
        content.insert(entry.id.clone(), checked);
    }
    for entry in index.entries.values().filter(|e| e.factory == "move") {
        let checked = evaluator
            .evaluate(root, project, entry, &BTreeMap::new(), None)
            .map_err(|e| CookError(e.to_string()))?;
        let at = source_content::diagnostic(checked.source(), &entry.file, "", "");
        let input: crate::cook::source_schemas::media::clips::Move =
            checked.data().decode_file_value().map_err(CookError)?;
        let decl = anim::Move::from_input(&input).map_err(|e| CookError(format!("{at}{e}")))?;
        rigs.moves.insert(
            entry.id.clone(),
            anim::PreparedMove {
                decl,
                hash: hash_bytes(checked.data().as_bytes()),
                diagnostic: at.to_string(),
            },
        );
        content.insert(entry.id.clone(), checked);
    }
    Ok((content, rigs))
}

pub(crate) fn declaration(
    root: &Path,
    entry: &source_index::Entry,
    kind: Kind,
    bytes: Vec<u8>,
) -> Source {
    Source {
        rel: entry.id.clone(),
        path: root.join(&entry.file),
        kind,
        hash: hash_bytes(&bytes),
        bytes,
        settings: Default::default(),
        gltf: None,
        error: None,
        encoded: Default::default(),
        whole: Default::default(),
        model: Default::default(),
        video: None,
        timeline: None,
        strings: None,
        table: None,
        story: None,
        font_pack: None,
        fields: Default::default(),
        fx: None,
        terrains: Default::default(),
        navmesh: None,
        lightmap: None,
        tileset: None,
        tilemap: None,
        animgraph: None,
        flipbook: None,
        rig2d: None,
        scene: None,
        authored_model: None,
        conformed: None,
        fracture: None,
    }
}

pub(crate) fn looks(
    root: &Path,
    project: &source_project::Project,
    index: &source_index::Index,
) -> Result<(look::Prepared, Vec<Source>), CookError> {
    let prepared = look::prepare(root, project, index)?;
    let mut sources = Vec::new();
    for (id, look) in &prepared.looks {
        let builtin;
        let entry = match prepared.content.get(id) {
            Some(content) => content.entry(),
            None => {
                builtin = source_index::Entry {
                    id: id.clone(),
                    module: "base".into(),
                    file: format!("{id}.ts"),
                    factory: "look".into(),
                    kind: "look".into(),
                    digest: String::new(),
                };
                &builtin
            }
        };
        sources.push(declaration(
            root,
            entry,
            &look::LOOK,
            look.to_bytes().map_err(CookError)?,
        ));
    }
    Ok((prepared, sources))
}

/// Mesh operands must be imported before terrain/navigation. Evaluate each
/// declaration once and retain its checked content for the complete graph.
pub(crate) fn models(
    root: &Path,
    project: &source_project::Project,
    index: &source_index::Index,
    sources: &mut Vec<Source>,
    prepared: &mut BTreeMap<String, source_content::Content>,
    form: &og_core::form::Form,
) -> Result<(), CookError> {
    use source_schemas::{procedural::SurfaceInput, world::model::ModelInput};
    let mut evaluator = source_content::Evaluator::default();
    for entry in index.entries.values().filter(|e| e.factory == "model") {
        let content = evaluator
            .evaluate(root, project, entry, &BTreeMap::new(), None)
            .map_err(|e| CookError(e.to_string()))?;
        let mut source = declaration(
            root,
            entry,
            &model::MODEL,
            content.data().as_bytes().to_vec(),
        );
        let ModelInput::Geometry(input) = content
            .data()
            .decode_file_value::<ModelInput>()
            .map_err(CookError)?;
        let module_root = root.join(&project.modules[&entry.module].root);
        let read = |path: &str| {
            let at = module_root.join(path);
            if let Some(source) = sources.iter().find(|s| s.path == at && !s.path.exists()) {
                return Ok(source.bytes.clone());
            }
            let checked =
                crate::cook::source_path::checked(&module_root, path).map_err(|e| e.to_string())?;
            std::fs::read(checked).map_err(|e| format!("{path}: {e}"))
        };
        let wrong = |e| {
            CookError(source_content::diagnostic(content.source(), &entry.file, "", e).to_string())
        };
        let mut surfaces = model_text::Surfaces::default();
        for id in model_text::Surfaces::named(&input) {
            let of = (index.entries.get(id))
                .filter(|e| e.factory == "surface")
                .ok_or_else(|| wrong(format!("material surface '{id}' is not a file.surface")))?;
            if !prepared.contains_key(id) {
                let made = evaluator
                    .evaluate(root, project, of, &BTreeMap::new(), None)
                    .map_err(|e| CookError(e.to_string()))?;
                prepared.insert(id.into(), made);
            }
            let desc: SurfaceInput = prepared[id].data().decode_file_value().map_err(CookError)?;
            let of_root = root.join(&project.modules[&of.module].root);
            let recipe = surface::Recipe::read(desc, &of_root)
                .map_err(|e| wrong(format!("material surface '{id}': {e}")))?;
            surfaces.insert(id, recipe);
        }
        let model = model_text::Prepared::new(input, source.bytes.clone(), surfaces, *form, &read)
            .map_err(wrong)?;
        // A plant's other individuals: models beside its own.
        let others: Vec<Source> = (model.others().into_iter().enumerate())
            .map(|(i, other)| {
                let mut s = declaration(root, entry, &model::MODEL, source.bytes.clone());
                s.rel = og_bundle::runtime::individual_id(&entry.id, i + 1);
                s.authored_model = Some(std::sync::Arc::new(other));
                s
            })
            .collect();
        source.authored_model = Some(std::sync::Arc::new(model));
        prepared.insert(entry.id.clone(), content);
        sources.push(source);
        sources.extend(others);
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn sources(
    root: &Path,
    project: &source_project::Project,
    index: &source_index::Index,
    story_functions: &BTreeMap<String, og_story::yarn::types::Function>,
    sources: &mut Vec<Source>,
    consumed: &mut BTreeSet<String>,
    provided: &provided::Provided,
    mut prepared: BTreeMap<String, source_content::Content>,
    form: &og_core::form::Form,
) -> Result<source_content::Graph, CookError> {
    let records = source_records::Records::open(root, project).map_err(CookError)?;
    let packed = std::sync::Arc::new(records.packed().map_err(CookError)?);
    let mut graph = source_content::GraphBuilder::new(project, index);
    // Only actual scan results, not guessed paths or a second project reader.
    let scanned = catalogue(root, sources, &mut graph)?;
    graph.insert_provided(provided);
    let mut evaluator = source_content::Evaluator::default();
    let mut fields = field::Fields::new();
    let mut terrains = BTreeMap::new();
    let mut flipbooks = BTreeMap::new();
    let mut deferred_flipbooks = BTreeMap::new();
    let mut table_sources = BTreeMap::new();
    let mut districts = BTreeMap::new();
    for entry in index.entries.values() {
        let mut content = if let Some(content) = prepared.remove(&entry.id) {
            if content.entry() != entry {
                return Err(CookError(format!(
                    "{}: source changed during cook",
                    entry.file
                )));
            }
            content
        } else {
            evaluator
                .evaluate(
                    root,
                    project,
                    entry,
                    &BTreeMap::new(),
                    records.contexts[&entry.module].schema(&entry.factory),
                )
                .map_err(|e| CookError(e.to_string()))?
        };
        // Each domain consumes the canonical IR directly. A cutover removes
        // its legacy type claim instead of serializing data back into OGT.
        if entry.factory == "import" {
            let source = sources
                .iter()
                .find(|s| s.rel == entry.id)
                .ok_or_else(|| CookError(format!("{}: import was not prepared", entry.file)))?;
            let module = &project.modules[&entry.module].root;
            content.inputs(
                source
                    .settings
                    .files
                    .keys()
                    .map(|path| normalise_rel(&format!("{module}/{path}"))),
            );
            graph
                .insert(&content, &imports::outputs(source).map_err(CookError)?)
                .map_err(|e| CookError(e.to_string()))?;
            continue;
        }
        let kind = match entry.factory.as_str() {
            name if let Some((_, kind)) = KINDS.iter().find(|(n, _)| *n == name) => kind,
            _ => {
                return Err(CookError(format!(
                    "{}: {} has not completed its TS domain cutover",
                    entry.file, entry.factory
                )));
            }
        };
        let bytes = content.data().as_bytes().to_vec();
        if matches!(
            entry.factory.as_str(),
            "model" | "materials" | "look" | "pack" | "theme" | "layout"
        ) {
            let prefix = format!("{}#", entry.id);
            let outputs = if matches!(entry.factory.as_str(), "materials" | "theme" | "model") {
                sources
                    .iter()
                    .filter_map(|s| {
                        s.rel
                            .strip_prefix(&prefix)
                            .map(|name| (name.to_string(), s.kind.name.to_string()))
                    })
                    .collect()
            } else {
                BTreeMap::new()
            };
            graph
                .insert(&content, &outputs)
                .map_err(|e| CookError(e.to_string()))?;
            continue;
        }
        let mut source = declaration(root, entry, kind, bytes);
        let derived = (|| match entry.factory.as_str() {
            "dialogue" => {
                let input: source_schemas::media::story::Dialogue = source.input()?;
                source.story = Some(input.build(story_functions.clone())?);
                Ok(BTreeMap::new())
            }
            "quest" => {
                let input: source_schemas::media::story::Quest = source.input()?;
                let asset = og_story::asset::Asset::Quest(input.into());
                asset.validate()?;
                source.story = Some(asset);
                Ok(BTreeMap::new())
            }
            "table" => {
                table_sources.insert(entry.id.clone(), content.source().clone());
                Ok(BTreeMap::new())
            }
            "rig2d" => {
                let prepared =
                    rig2d::Prepared::new(source.input()?, &assets_root(&source), &source.rel)?;
                let derived = if prepared.atlas.is_some() {
                    BTreeMap::from([("atlas".into(), "texture".into())])
                } else {
                    BTreeMap::new()
                };
                source.rig2d = Some(prepared);
                Ok(derived)
            }
            "scene" | "prefab" | "scatter" | "buildings" => {
                let mut doc = if entry.factory == "scene" {
                    scene::Document::scene(source.input()?)
                } else if entry.factory == "scatter" || entry.factory == "buildings" {
                    scene::Document::scene(Default::default())
                } else {
                    scene::Document::prefab(source.input()?)
                };
                doc.records = packed.clone();
                doc.locate(&content);
                source.scene = Some(std::sync::Arc::new(doc));
                Ok(if entry.factory == "scatter" {
                    let input: crate::cook::source_schemas::procedural::ScatterInput =
                        source.input()?;
                    let gpu = input.layers.iter().flatten().enumerate();
                    gpu.filter(|(_, l)| l.1.gpu == Some(true))
                        .map(|(n, _)| (scene::density_output(n), "texture".into()))
                        .chain([(scene::INSTANCES.into(), "instances".into())])
                        .chain(input.roads.iter().flat_map(|_| {
                            [
                                (scene::ROADS.into(), "model".into()),
                                (scene::ROADS_COLLISION.into(), "model".into()),
                            ]
                        }))
                        .collect()
                } else if entry.factory == "buildings" {
                    district::buildings::outputs()
                } else {
                    BTreeMap::new()
                })
            }
            "tilemap" => {
                source.tilemap = Some(tilemap::map_declaration(source.input()?)?);
                Ok(BTreeMap::new())
            }
            "animgraph" => {
                source.animgraph = Some(animgraph::declaration(source.input()?)?);
                Ok(BTreeMap::new())
            }
            "vfx2d" => {
                sources.push(vfx2d::prepare(&mut source)?);
                Ok(BTreeMap::from([("sheet".into(), "texture".into())]))
            }
            "flipbook" => {
                use source_schemas::media::clips::Flipbook;
                match source.input()? {
                    Flipbook::Texture(input) => {
                        flipbooks.insert(entry.id.clone(), input);
                        Ok(BTreeMap::new())
                    }
                    Flipbook::Animated(input) => {
                        let module = root.join(&project.modules[&entry.module].root);
                        let built = animated::build(&entry.id, &input, &|path| {
                            std::fs::read(module.join(path)).map_err(|e| format!("{path}: {e}"))
                        })?;
                        for path in &built.read {
                            if let Ok(path) = module.join(path).strip_prefix(root.join("assets")) {
                                consumed.insert(path.to_string_lossy().replace('\\', "/"));
                            }
                        }
                        let settings = imports::Settings {
                            pixel: built.sheet.filter == og_anim::SheetFilter::Nearest,
                            ..Default::default()
                        };
                        let mut outputs = flipbook::outputs(&built.sheet);
                        outputs.insert("sheet".into(), "texture".into());
                        source.flipbook = Some(built.sheet);
                        source.conformed = Some(std::sync::Arc::new(built.png.clone()));
                        sources.push(flipbook::texture(&source, built.png, settings));
                        Ok(outputs)
                    }
                }
            }
            "tileset" => {
                source.tileset = Some(tilemap::declaration(source.input()?)?);
                Ok(BTreeMap::new())
            }
            "lightmap" => {
                let prepared = lightmap::Prepared::new(
                    source.input()?,
                    &assets_root(&source),
                    source_content::diagnostic(content.source(), &entry.file, "/scene", "")
                        .to_string(),
                )?;
                if let Ok(path) = prepared.path.strip_prefix(root.join("assets")) {
                    consumed.insert(path.to_string_lossy().replace('\\', "/"));
                }
                source.lightmap = Some(prepared);
                Ok(BTreeMap::new())
            }
            "font-extension" => {
                source.font_pack = Some(font_pack::declaration(
                    source.input()?,
                    &assets_root(&source),
                )?);
                Ok(BTreeMap::new())
            }
            "strings" => {
                source.strings = Some(strings::declaration(source.input()?)?);
                Ok(BTreeMap::new())
            }
            "effect-texture" => effect_texture::derived(source.input()?),
            "surface" => Ok(surface::derived()),
            "sound" => audio::derived(content.data()),
            "texture-array" => texture_array::derived(content.data()),
            "field" => {
                fields.insert(entry.id.clone(), field::Prepared::new(source.input()?)?);
                Ok(BTreeMap::new())
            }
            "terrain" => {
                let input: source_schemas::procedural::terrain::TerrainInput = source.input()?;
                let derived = terrain::outputs(input.generate.as_ref().map(|d| &d.0));
                terrains.insert(
                    entry.id.clone(),
                    (input, content.source().clone(), entry.file.clone()),
                );
                Ok(derived)
            }
            "video" => {
                let decl = video::declaration(source.input()?)?;
                let prepared = video::Prepared::new(&assets_root(&source), decl)?;
                let outputs = prepared.outputs();
                source.video = Some(prepared);
                Ok(outputs)
            }
            "navmesh" => {
                source.navmesh = Some(navmesh::Prepared::new(
                    source.input()?,
                    source_content::diagnostic(content.source(), &entry.file, "", ""),
                ));
                Ok(BTreeMap::new())
            }
            "timeline" => {
                source.timeline = Some(timeline::Prepared::new(
                    &assets_root(&source),
                    source.input()?,
                )?);
                Ok(BTreeMap::new())
            }
            _ => Ok(BTreeMap::new()),
        })()
        .map_err(|e| {
            CookError(source_content::diagnostic(content.source(), &entry.file, "", e).to_string())
        })?;
        if flipbooks.contains_key(&entry.id) {
            deferred_flipbooks.insert(entry.id.clone(), content);
        } else if matches!(entry.factory.as_str(), "district" | "place") {
            districts.insert(entry.id.clone(), content);
        } else {
            graph
                .insert(&content, &derived)
                .map_err(|e| CookError(e.to_string()))?;
        }
        sources.push(source);
    }
    for (id, input) in flipbooks {
        let texture = scanned
            .get(&input.texture.id)
            .map_or(&input.texture.id, |output| &output.asset)
            .clone();
        let bytes = &sources
            .iter()
            .find(|s| s.rel == texture)
            .ok_or_else(|| CookError(format!("{id}: texture '{texture}' has no prepared image")))?
            .bytes;
        let sheet = flipbook::declaration(input, texture.clone(), bytes)
            .map_err(|e| CookError(format!("{id}: {e}")))?;
        graph
            .insert(&deferred_flipbooks[&id], &flipbook::outputs(&sheet))
            .map_err(|e| CookError(e.to_string()))?;
        let bytes = std::sync::Arc::new(bytes.clone());
        let source = sources
            .iter_mut()
            .find(|s| s.rel == id)
            .expect("checked flipbook");
        source.flipbook = Some(sheet);
        source.conformed = Some(bytes);
    }
    // The engine's own sheets (a built-in style's): the same declaration,
    // over the built-in texture it names.
    for at in 0..sources.len() {
        let source = &sources[at];
        if !source.rel.starts_with('@')
            || !std::ptr::eq(source.kind, &flipbook::FLIPBOOK)
            || source.flipbook.is_some()
        {
            continue;
        }
        let id = source.rel.clone();
        let source_schemas::media::clips::Flipbook::Texture(input) = source
            .input()
            .map_err(|e| CookError(format!("{id}: {e}")))?
        else {
            return Err(CookError(format!(
                "{id}: a built-in flipbook is a sheet over a texture"
            )));
        };
        let texture = input.texture.id.clone();
        let bytes = sources
            .iter()
            .find(|s| s.rel == texture)
            .ok_or_else(|| CookError(format!("{id}: texture '{texture}' has no prepared image")))?
            .bytes
            .clone();
        let sheet = flipbook::declaration(input, texture, &bytes)
            .map_err(|e| CookError(format!("{id}: {e}")))?;
        sources[at].flipbook = Some(sheet);
        sources[at].conformed = Some(std::sync::Arc::new(bytes));
    }
    // Terrains before districts: a district's streets join its terrain's
    // surface, and the district lies on the ground they leave.
    field::bind(sources, fields);
    let mut prepared = terrain::Terrains::new();
    for (id, (input, captured, file)) in terrains {
        if !terrain::outputs(input.generate.as_ref().map(|d| &d.0)).is_empty() {
            table_sources.insert(format!("{id}#spots"), captured.clone());
        }
        let source = sources
            .iter()
            .find(|s| s.rel == id)
            .expect("checked terrain source");
        let ground = |texture: &str| {
            let made = (sources.iter())
                .find(|s| s.rel == texture && std::ptr::eq(s.kind, &surface::SURFACE))?;
            match made.input().ok()? {
                source_schemas::procedural::SurfaceInput::Made(desc) => terrain::ground_of(&desc.0),
                source_schemas::procedural::SurfaceInput::Images(_) => None,
            }
        };
        let terrain = terrain::declaration(input, form, &ground).and_then(|doc| {
            terrain::prepare(
                root,
                source,
                doc,
                source_content::diagnostic(&captured, &file, "", ""),
            )
        });
        prepared.insert(
            id,
            terrain.map_err(|e| {
                CookError(source_content::diagnostic(&captured, &file, "", e).to_string())
            })?,
        );
    }
    district::expand(
        root,
        sources,
        consumed,
        &records,
        &districts,
        &mut prepared,
        *form,
    )
    .map_err(CookError)?;
    for (id, p) in prepared.iter_mut() {
        p.settle(
            sources
                .iter()
                .find(|s| &s.rel == id)
                .expect("checked terrain source"),
        );
        sources.extend(terrain::spots(root, id, p).map_err(CookError)?);
    }
    let mut district_outputs: BTreeMap<_, BTreeMap<_, _>> = BTreeMap::new();
    for source in sources.iter() {
        let (id, suffix) = source.rel.split_once('#').unwrap_or((&source.rel, ""));
        // The copies its scenes draw.
        if districts.contains_key(id)
            && source.scene.as_ref().is_some_and(|d| d.instances.is_some())
        {
            let own = if suffix.is_empty() { "" } else { "#" };
            (district_outputs.entry(id).or_default()).insert(
                format!("{suffix}{own}{}", scene::INSTANCES),
                "instances".into(),
            );
        }
        if !suffix.is_empty() && districts.contains_key(id) {
            district_outputs
                .entry(id)
                .or_default()
                .insert(suffix.to_owned(), source.kind.name.to_owned());
            // A texture of its land: with its other maps beside it.
            if std::ptr::eq(source.kind, &surface::SURFACE) {
                let maps = ["normal", "orm"].map(|m| (format!("{suffix}#{m}"), "texture".into()));
                let own = district_outputs.entry(id).or_default();
                own.extend(maps);
                own.insert(suffix.to_owned(), "texture".into());
            }
            if source.kind == &effect_texture::TEXTURE {
                let sheets = source.input().and_then(effect_texture::derived);
                let sheets = sheets.map_err(|e| CookError(format!("{}: {e}", source.rel)))?;
                (district_outputs.entry(id).or_default()).extend(
                    sheets
                        .into_iter()
                        .map(|(s, kind)| (format!("{suffix}#{s}"), kind)),
                );
            }
            // A place's spots: a mistake in them is its declaration's.
            if source.kind == &table::TABLE {
                table_sources.insert(source.rel.clone(), districts[id].source().clone());
            }
        }
    }
    for (id, content) in &districts {
        let mut derived = district_outputs.remove(id.as_str()).unwrap_or_default();
        let made = sources.iter().find(|s| &s.rel == id);
        if made.is_some_and(|s| s.scene.as_ref().is_some_and(|d| d.instances.is_some())) {
            derived.insert(scene::INSTANCES.into(), "instances".into());
        }
        graph
            .insert(content, &derived)
            .map_err(|e| CookError(e.to_string()))?;
    }
    let graph = graph.finish().map_err(|e| CookError(e.to_string()))?;
    look::bind(sources, &graph)?;
    table::prepare(sources, &graph, &packed, &table_sources)?;
    let table_rows: BTreeMap<String, BTreeSet<String>> = sources
        .iter()
        .filter_map(|s| {
            s.table.as_ref().map(|t| {
                (
                    graph.outputs[&s.rel].asset.clone(),
                    t.rows.iter().map(|r| r.id.clone()).collect(),
                )
            })
        })
        .collect();
    let mut lightmap_scenes = BTreeSet::new();
    for source in sources.iter_mut() {
        if let Some(asset) = &mut source.story {
            asset
                .map_resources(|kind, id| {
                    let output = graph
                        .outputs
                        .get(id)
                        .ok_or_else(|| format!("unknown story resource '{id}'"))?;
                    if output.kind != kind {
                        return Err(format!(
                            "story resource '{id}' has kind {}, expected {kind}",
                            output.kind
                        ));
                    }
                    *id = output.asset.clone();
                    Ok(())
                })
                .map_err(|e| CookError(format!("{}: {e}", source.rel)))?;
        }
        if let Some(doc) = &mut source.scene {
            let doc = std::sync::Arc::get_mut(doc).expect("unshared author scene");
            doc.bind(&graph);
            validate_scene_table_rows(doc, &table_rows)
                .map_err(|e| CookError(format!("{}: {e}", source.rel)))?;
        }
        if let Some(map) = &mut source.tilemap {
            for tileset in &mut map.tilesets {
                if let og_tilemap::TilesetRef::Asset(id) = tileset {
                    *id = graph.outputs[id.as_str()].asset.clone();
                }
            }
        }
        if let Some(graph_source) = &mut source.animgraph {
            for b in &mut graph_source.bindings {
                b.source = graph.outputs[&b.source].asset.clone();
            }
        }
        if let Some(t) = &mut source.tileset
            && !t.texture.is_empty()
        {
            t.texture = graph.outputs[&t.texture].asset.clone();
        }
        if let Some(lightmap) = &mut source.lightmap {
            lightmap.bind(&graph.outputs);
            if !lightmap_scenes.insert(lightmap.file.scene.clone()) {
                return Err(CookError(format!(
                    "{}scene '{}' has more than one lightmap",
                    lightmap.at, lightmap.file.scene
                )));
            }
        }
        if let Some(table) = &mut source.strings {
            for font in &mut table.fonts {
                *font = graph.outputs[font.as_str()].asset.clone();
            }
        }
    }
    rig2d::bind(sources, &graph)?;
    timeline::bind(sources, &graph)?;
    font_pack::bind(sources, &graph)?;
    effect::prepare(root, sources, &graph).map_err(CookError)?;
    // Layer textures name assets, known once the graph is finished.
    for p in prepared.values_mut() {
        let doc = &mut p.doc;
        for (a, n, _) in &mut doc.layers {
            for r in [a, n].into_iter().flatten() {
                *r = graph.outputs[r.as_str()].asset.clone();
            }
        }
    }
    let prepared = std::sync::Arc::new(prepared);
    for source in sources.iter_mut() {
        source.terrains = prepared.clone();
    }
    // Buildings read the terrains' cooked plots, so they expand last.
    district::buildings::expand(root, sources, &graph, consumed, *form).map_err(CookError)?;
    Ok(graph)
}

fn validate_scene_table_rows(
    doc: &scene::Document,
    table_rows: &BTreeMap<String, BTreeSet<String>>,
) -> Result<(), String> {
    fn check_value(
        value: &serde_json::Value,
        table_rows: &BTreeMap<String, BTreeSet<String>>,
        where_at: &str,
    ) -> Result<(), String> {
        if let Some(arr) = value.as_array() {
            for v in arr {
                check_value(v, table_rows, where_at)?;
            }
            return Ok(());
        }
        let Some(table) = value
            .get("table")
            .and_then(|t| t.get("$ogRef"))
            .and_then(serde_json::Value::as_str)
        else {
            return Ok(());
        };
        let Some(row) = value.get("row").and_then(serde_json::Value::as_str) else {
            return Ok(());
        };
        if !table_rows.get(table).is_some_and(|rows| rows.contains(row)) {
            return Err(format!("{where_at}: table '{table}' has no row '{row}'"));
        }
        Ok(())
    }
    fn check_components(
        records: &BTreeMap<String, crate::cook::source_records::PackedRecord>,
        components: &BTreeMap<String, serde_json::Map<String, serde_json::Value>>,
        table_rows: &BTreeMap<String, BTreeSet<String>>,
        scope: &str,
    ) -> Result<(), String> {
        for (comp, fields) in components {
            let Some(record) = records.get(comp) else {
                continue;
            };
            for (field, value) in fields {
                if record.column(field) == Some("TableRow") {
                    check_value(value, table_rows, &format!("{scope} {comp}.{field}"))?;
                }
            }
        }
        Ok(())
    }
    fn check_entity(
        records: &BTreeMap<String, crate::cook::source_records::PackedRecord>,
        e: &crate::cook::source_schemas::world::scene::EntityInput,
        table_rows: &BTreeMap<String, BTreeSet<String>>,
    ) -> Result<(), String> {
        let scope = if e.name.is_empty() {
            "entity".to_string()
        } else {
            format!("entity '{}'", e.name)
        };
        check_components(records, &e.components, table_rows, &scope)?;
        for edit in &e.edits {
            if let crate::cook::source_schemas::world::scene::PrefabEdit::Override {
                components,
                ..
            } = edit
            {
                check_components(records, components, table_rows, &scope)?;
            }
        }
        for child in &e.children {
            check_entity(records, child, table_rows)?;
        }
        Ok(())
    }
    for e in &doc.scene.entities {
        check_entity(&doc.records, e, table_rows)?;
    }
    check_components(&doc.records, &doc.scene.resources, table_rows, "resource")
}

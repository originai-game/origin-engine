use super::*;

/// The project's checked bootstrap and where its assets are:
/// read once, before the scan.
pub(crate) struct Project {
    pub(crate) assets_dir: PathBuf,
    pub(crate) cooked_dir: PathBuf,
    pub(crate) source: source_project::Project,
    pub(crate) budgets: stats::Budgets,
    pub(crate) budget_desc: String,
    pub(crate) story_functions: BTreeMap<String, og_story::yarn::types::Function>,
    pub(crate) story_functions_stamp: Vec<u8>,
    /// The creation form's profile (`look::project_profile`): the
    /// manifest's.
    pub(crate) profile: crate::look::Profile,
    /// The boot scene's project ref: project.ts's `scene` (else `main`)
    /// through its `scenes` block; `None` when the block does not name it
    /// (the game's GameDesc does, which the cook does not read).
    pub(crate) boot: Option<String>,
    /// project.ts's `flow`: its dialogue's project ref, which the engine runs
    /// from the first tick, so the bundle needs what it needs.
    pub(crate) flow: Option<String>,
    /// `cook { uses }`: the assets other cooked bundles provide.
    pub(crate) provided: provided::Provided,
}

impl Project {
    pub(crate) fn read(root: &Path) -> Result<Project, CookError> {
        let source = source_project::Project::open(root).map_err(|e| CookError(e.to_string()))?;
        let story_functions =
            story_functions::read(&source.input.story_functions).map_err(CookError)?;
        let story_functions_stamp =
            serde_json::to_vec(&story_functions).map_err(|e| CookError(e.to_string()))?;
        let mut budgets = stats::Budgets::default();
        if let Some(input) = &source.input.budgets {
            macro_rules! apply { ($($field:ident),* $(,)?) => { $(
                if let Some(value) = input.$field { budgets.$field = value; }
            )* }; }
            apply!(
                triangles,
                vertices,
                texture_size,
                bones,
                clips,
                asset_bytes,
                total_bytes,
                sound_seconds,
                video_seconds,
                nav_polygons,
                scene_entities,
                emitter_particles,
                bvh_share,
                gpu_bytes
            );
        }
        let profile = if matches!(
            source.input.create.as_ref().and_then(|c| c.form.as_ref()),
            Some(source_schemas::project::Form::TwoD)
        ) {
            crate::look::Profile::TwoD
        } else {
            crate::look::Profile::ThreeD
        };
        let provided = provided::Provided::read(
            root,
            source
                .input
                .cook
                .as_ref()
                .map_or(&[], |c| c.uses.as_slice()),
        )
        .map_err(CookError)?;
        let boot = source
            .input
            .scenes
            .get(source.input.scene.as_deref().unwrap_or("main"))
            .map(|r| r.id.clone());
        let flow = source.input.flow.as_ref().map(|f| f.source.id.clone());
        let budget_desc = format!(
            "budgets triangles {} vertices {}",
            budgets.triangles, budgets.vertices
        );
        Ok(Project {
            assets_dir: root.join("assets"),
            cooked_dir: root.join("cooked"),
            source,
            budgets,
            budget_desc,
            story_functions,
            story_functions_stamp,
            profile,
            boot,
            flow,
            provided,
        })
    }
}

/// A problem found before the cook ran: the asset, its kind and the error.
pub(crate) type EarlyError = (String, &'static str, String);

/// Restrict domain cooking to the entry's import/reference closure and the
/// project's explicit roots. A library cook without a code graph still
/// prepares the whole content catalogue for tooling.
pub(crate) fn reachable_sources(
    sources: &mut Vec<Source>,
    content: &source_content::Graph,
    project: &source_project::Project,
    code: &CodeGraph,
) -> Result<(), CookError> {
    if code.files.is_empty() {
        return Ok(());
    }
    let mut roots: BTreeSet<String> = content.roots.iter().map(|e| e.target.clone()).collect();
    let mut edges: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (id, node) in &content.nodes {
        edges
            .entry(id.clone())
            .or_default()
            .extend(node.references.iter().map(|r| r.target.clone()));
    }
    for (id, output) in &content.outputs {
        edges
            .entry(id.clone())
            .or_default()
            .insert(output.asset.clone());
        // Domain subresources are owned by their producer, not guessed
        // from file suffixes. Reaching one retains its producer's inputs,
        // and reaching the producer retains the subresources it declared
        // (a scatter's roads model is a source of its own).
        if id != &output.entry {
            edges
                .entry(id.clone())
                .or_default()
                .insert(output.entry.clone());
            edges
                .entry(output.entry.clone())
                .or_default()
                .insert(id.clone());
        }
    }
    let known: BTreeSet<_> = sources
        .iter()
        .map(|s| s.rel.clone())
        .chain(content.outputs.keys().cloned())
        .collect();
    let keep = project
        .input
        .publish
        .as_ref()
        .map_or(&[][..], |p| p.keep.as_slice());
    roots.extend(
        known
            .iter()
            .filter(|id| keep.iter().any(|p| conform::matches(p, id)))
            .cloned(),
    );
    for s in &code.text {
        let id = crate::runtime::asset_id(s);
        if known.contains(id) {
            roots.insert(id.to_owned());
        } else if let Some((model, _)) = id.split_once('#') {
            // A library clip (`<model>#<clip>`, og.anim.libraryClip) names a
            // clip inside its model's animation, as the asset index reads it.
            let animation = crate::runtime::anim_id(model);
            roots.extend(
                [model.to_owned(), animation]
                    .into_iter()
                    .filter(|id| known.contains(id)),
            );
        }
    }
    roots.extend(code.ids.iter().cloned());
    for prefix in &code.prefixes {
        roots.extend(
            known
                .iter()
                .filter(|id| id.starts_with(crate::runtime::asset_id(prefix)))
                .cloned(),
        );
    }
    for source in sources.iter() {
        // A scene reaches what its entities name, generated ones included
        // (a buildings scene's own models).
        if let Some(doc) = &source.scene {
            edges
                .entry(source.rel.clone())
                .or_default()
                .extend(doc.references());
        }
        if let Some(fx) = &source.fx {
            edges
                .entry(source.rel.clone())
                .or_default()
                .extend(fx.references());
        }
        if let Some(sheet) = &source.flipbook
            && !sheet.texture.is_empty()
        {
            edges
                .entry(source.rel.clone())
                .or_default()
                .insert(sheet.texture.clone());
        }
        // A font pack reaches its faces and a string table its fonts, as
        // bound to their assets: a shipped pack's face has no content node.
        if source.font_pack.is_some() {
            edges
                .entry(source.rel.clone())
                .or_default()
                .extend(font_pack::faces(source));
        }
        if let Some(table) = &source.strings {
            edges
                .entry(source.rel.clone())
                .or_default()
                .extend(table.fonts.iter().cloned());
        }
        if source.kind == &look::LOOK {
            let look = crate::look::LookFile::from_bytes(&source.bytes).map_err(CookError)?;
            let refs = edges.entry(source.rel.clone()).or_default();
            for block in look.blocks {
                for (_, values, _) in block.fields {
                    refs.extend(
                        values
                            .iter()
                            .filter_map(|v| v.as_str())
                            .filter(|id| known.contains(*id))
                            .map(str::to_owned),
                    );
                }
            }
        }
        // Every string table (og.i18n.load names one by a path the code may
        // compute) and every font pack (the host registers them by kind)
        // ships without an import.
        if code.tables.contains_key(&source.rel)
            || source.strings.is_some()
            || source.kind == &font_pack::FONT_PACK
        {
            roots.insert(source.rel.clone());
        }
    }
    if code.tsx {
        roots.extend(
            og_ui::pack::DEFAULT_FONT_ASSETS
                .iter()
                .map(|f| (*f).to_owned()),
        );
        roots.extend(
            og_ui::pack::Layer::default_pack()
                .assets()
                .into_iter()
                .filter(|id| known.contains(*id))
                .map(str::to_owned),
        );
    }
    let mut seen = BTreeSet::new();
    let mut todo: Vec<_> = roots.into_iter().collect();
    while let Some(id) = todo.pop() {
        if seen.insert(id.clone())
            && let Some(refs) = edges.get(&id)
        {
            todo.extend(refs.iter().cloned());
        }
    }
    sources.retain(|s| seen.contains(&s.rel));
    Ok(())
}

/// The scan stage's sources, with the sources expanded from others and
/// the files those consumed.
pub(crate) struct Scanned {
    pub(crate) sources: Vec<Source>,
    pub(crate) ignored: Vec<String>,
    pub(crate) early_errors: Vec<EarlyError>,
    pub(crate) consumed: BTreeSet<String>,
    /// The scan's warnings ([`scan::Scan::warnings`]).
    pub(crate) warnings: Vec<String>,
    pub(crate) prepared: BTreeMap<String, crate::cook::source_content::Content>,
    /// The shape language of the project's look ([`look::form`]).
    pub(crate) form: og_core::form::Form,
}

pub(crate) fn scan_sources(
    project: &Project,
    source_index: &crate::cook::source_index::Index,
    cook_index: &index::Index,
    code: &CodeGraph,
) -> Result<Scanned, CookError> {
    let (scanned, external) =
        scan_project(project, source_index, &|path| cook_index.read(path), code)?;
    cook_index.note_external(&external);
    Ok(scanned)
}

/// The project's sources as every cook of it scans them, the partial ones
/// too (`og check`'s timelines): its assets, and the looks, packs and layouts
/// its content declares with the engine assets they name, so a reference to
/// one resolves wherever content is bound. Answers them with the files
/// outside the project they were read from.
pub(crate) fn scan_project(
    project: &Project,
    source_index: &crate::cook::source_index::Index,
    read_file: &(impl Fn(&Path) -> std::io::Result<Vec<u8>> + Sync),
    code: &CodeGraph,
) -> Result<(Scanned, Vec<PathBuf>), CookError> {
    let assets_dir = &project.assets_dir;
    let (
        look::Prepared {
            content: prepared,
            looks,
        },
        look_sources,
    ) = author::looks(
        assets_dir.parent().expect("project assets directory"),
        &project.source,
        source_index,
    )?;
    let Scan {
        mut sources,
        ignored,
        early_errors,
        external,
        warnings,
    } = scan::scan_with(assets_dir, read_file, code, &looks)?;
    sources.extend(look_sources);
    let consumed: BTreeSet<String> = BTreeSet::new();
    Ok((
        Scanned {
            form: look::form(&project.source, &looks),
            sources,
            ignored,
            early_errors,
            consumed,
            warnings,
            prepared,
        },
        external,
    ))
}

/// What the model import stage keeps beside the sources it rewrote.
pub(crate) struct Imported {
    /// The fractured models whose prefracture came from the cache.
    pub(crate) reused_fractures: BTreeSet<String>,
    pub(crate) dependencies: Vec<PathBuf>,
}

/// What importing one source made beside the source itself.
#[derive(Default)]
struct Made {
    /// Its prefracture came from the cache.
    reused_fracture: bool,
    /// The files its glTF read, which are part of it.
    consumed: Vec<String>,
    dependencies: Vec<PathBuf>,
}

/// Every model is made a glb and loaded (vox, FBX, text models,
/// fracture), and every source hashed. Independent sources import in
/// parallel; modelGeometry consumers wait for their imported operands.
pub(crate) fn import(
    sources: &mut [Source],
    consumed: &mut BTreeSet<String>,
    texture_cache: Option<&Path>,
    threads: usize,
    progress: bool,
    rigs: &anim::Rigs,
    bindings: &BTreeMap<String, source_content::Output>,
) -> Imported {
    let files = model::ModelFiles::default();
    // Virtual map paths cannot collide with physical files (checked at expansion).
    let textures: BTreeMap<_, _> = sources
        .iter()
        .filter(|s| s.kind == &texture::TEXTURE && !s.path.exists())
        .map(|s| (s.rel.clone(), s.bytes.clone()))
        .collect();
    let mut ids: BTreeMap<_, _> = sources
        .iter()
        .enumerate()
        .map(|(i, s)| (s.rel.clone(), i))
        .collect();
    for (id, output) in bindings {
        if let Some(&i) = ids.get(&output.asset) {
            ids.insert(id.clone(), i);
        }
    }
    let operands: Vec<_> = sources
        .iter()
        .map(|s| {
            s.authored_model.as_ref().map_or_else(Vec::new, |m| {
                m.references().into_iter().map(|(id, _)| id).collect()
            })
        })
        .collect();
    let transfers: Vec<Vec<String>> = sources
        .iter()
        .map(|s| {
            if s.kind != &model::MODEL {
                return Vec::new();
            }
            let import = s.settings.model();
            let process = match &s.authored_model {
                Some(m) => m.process(),
                None => import.and_then(|d| d.process.as_ref()),
            };
            let worn = import.into_iter().flat_map(|d| &d.wear);
            (process
                .and_then(model::process::transfer::source)
                .into_iter())
            .chain(worn.map(|r| r.id.as_str()))
            .map(str::to_string)
            .collect()
        })
        .collect();
    let dependencies: Vec<_> = operands
        .iter()
        .zip(&transfers)
        .map(|(ops, transfer)| ops.iter().chain(transfer).cloned().collect::<Vec<_>>())
        .collect();
    let mut pending: BTreeSet<_> = (0..sources.len()).collect();
    let mut made: Vec<Option<Made>> = (0..sources.len()).map(|_| None).collect();
    // What is being imported, and since when, for the progress lines.
    let running = Mutex::new(BTreeMap::<usize, (String, Instant)>::new());
    let still = || {
        let running = running.lock().expect("no poisoning");
        let (name, since) = running.values().min_by_key(|(_, since)| *since)?;
        let took = since.elapsed().as_secs_f64();
        Some(format!("importing; longest running: {name} ({took:.0} s)"))
    };
    while !pending.is_empty() {
        let ready: BTreeSet<_> = pending
            .iter()
            .copied()
            .filter(|&i| {
                dependencies[i]
                    .iter()
                    .all(|id| ids.get(id).is_none_or(|j| !pending.contains(j)))
            })
            .collect();
        if ready.is_empty() {
            let mut chain = Vec::new();
            let mut i = *pending.first().unwrap();
            loop {
                chain.push(sources[i].rel.clone());
                i = dependencies[i]
                    .iter()
                    .filter_map(|id| ids.get(id))
                    .find(|j| pending.contains(j))
                    .copied()
                    .unwrap();
                if chain.contains(&sources[i].rel) {
                    chain.push(sources[i].rel.clone());
                    break;
                }
            }
            let reason = format!("model dependency cycle: {}", chain.join(" -> "));
            for i in pending {
                sources[i].error = Some(reason.clone());
            }
            break;
        }
        // Resolve from already imported sources, so every supported model
        // format, source settings and referenced generator has one path.
        let expanded: Vec<_> = ready
            .iter()
            .filter(|&&i| !operands[i].is_empty())
            .map(|&i| {
                let prepared = sources[i].authored_model.as_ref().expect("model operands");
                let meshes = prepared
                    .references()
                    .into_iter()
                    .map(|(id, node)| {
                        let s = ids.get(&id).map(|&i| &sources[i]).ok_or_else(|| {
                            format!("modelGeometry source '{id}' is not an asset")
                        })?;
                        let gltf = s.gltf.as_ref().ok_or_else(|| {
                            format!(
                                "modelGeometry source '{id}' did not import as a model: {}",
                                s.error.as_deref().unwrap_or("not a model")
                            )
                        })?;
                        Ok((
                            (id, node.clone()),
                            model::operand_geometry(gltf, node.as_deref())?,
                        ))
                    })
                    .collect::<Result<BTreeMap<_, _>, String>>();
                (i, meshes)
            })
            .collect();
        for (i, meshes) in expanded {
            match meshes {
                Ok(meshes) => {
                    sources[i]
                        .authored_model
                        .as_ref()
                        .unwrap()
                        .operands
                        .set(meshes)
                        .expect("operands captured once");
                }
                Err(e) => sources[i].error = Some(e),
            }
        }
        let bases: BTreeMap<_, _> = ready
            .iter()
            .flat_map(|&i| &transfers[i])
            .filter_map(|id| {
                let s = &sources[*ids.get(id)?];
                let mut files = s.gltf.as_ref()?.external_files();
                files.sort_by(|a, b| a.0.cmp(&b.0));
                Some((
                    id.clone(),
                    model::process::TransferInput {
                        bytes: s.bytes.clone(),
                        files,
                    },
                ))
            })
            .collect();
        let slots: Vec<_> = sources
            .iter_mut()
            .enumerate()
            .filter(|(i, _)| ready.contains(i))
            .map(|(i, s)| (i, Mutex::new(s)))
            .collect();
        let importing = |(i, slot): &(usize, Mutex<&mut Source>)| {
            let s: &mut Source = &mut slot.lock().expect("no poisoning");
            running
                .lock()
                .expect("no poisoning")
                .insert(*i, (s.rel.clone(), Instant::now()));
            let result = if s.error.is_some() {
                None
            } else {
                import_source(s, texture_cache, &textures, &bases, rigs, &files)
            };
            if let Some(model) = &mut s.gltf {
                files.collect(model);
            }
            s.hash = source_hash(s);
            running.lock().expect("no poisoning").remove(i);
            (*i, result)
        };
        let results = output::telling(progress, still, || each(&slots, threads, importing));
        for (i, result) in results {
            made[i] = result;
        }
        pending.retain(|i| !ready.contains(i));
    }
    let mut reused_fractures = BTreeSet::new();
    let mut dependencies = Vec::new();
    for (s, made) in sources.iter().zip(made) {
        let Some(made) = made else { continue };
        if made.reused_fracture {
            reused_fractures.insert(s.rel.clone());
        }
        consumed.extend(made.consumed);
        dependencies.extend(made.dependencies);
    }
    let libraries: Vec<_> = sources
        .iter()
        .enumerate()
        .filter(|(_, s)| s.kind == &model::MODEL)
        .map(|(i, source)| {
            let captured = (|| -> Result<_, String> {
                let settings = anim_settings(source)?;
                settings
                    .libraries
                    .iter()
                    .map(|id| {
                        let lib = ids
                            .get(id)
                            .map(|&i| &sources[i])
                            .ok_or_else(|| format!("{id}: not a model library"))?;
                        let gltf = lib
                            .gltf
                            .as_ref()
                            .ok_or_else(|| format!("{id}: library did not import"))?;
                        let settings = anim_settings(lib)?;
                        if !settings.libraries.is_empty() {
                            return Err(format!(
                                "{id}: an animation library cannot name libraries of its own"
                            ));
                        }
                        Ok((
                            id.clone(),
                            anim::Library {
                                bytes: lib.bytes.clone(),
                                files: gltf.external_files(),
                                settings,
                                hash: lib.hash,
                            },
                        ))
                    })
                    .collect::<Result<BTreeMap<_, _>, String>>()
            })();
            (i, captured)
        })
        .collect();
    let mut relaxing = BTreeSet::new();
    for (i, captured) in libraries {
        match captured {
            Ok(libraries) => {
                let source = &mut sources[i];
                let _ = source.settings.libraries.set(libraries);
                if source.gltf.is_some() && relax_enabled(source) {
                    relaxing.insert(i);
                }
            }
            Err(error) => sources[i].error = Some(error),
        }
    }
    let slots: Vec<_> = sources
        .iter_mut()
        .enumerate()
        .filter(|(i, _)| relaxing.contains(i))
        .map(|(_, s)| Mutex::new(s))
        .collect();
    each(&slots, threads, |slot| {
        let s: &mut Source = &mut slot.lock().expect("no poisoning");
        if let Err(error) = relax_motion(s, rigs, texture_cache) {
            s.error = Some(error);
        }
    });
    Imported {
        reused_fractures,
        dependencies,
    }
}

fn relax_enabled(source: &Source) -> bool {
    match &source.authored_model {
        Some(model) => model.options().and_then(|o| o.relax_skin),
        // Weights made here are finished here.
        None => source
            .settings
            .model()
            .and_then(|d| d.options.relax_skin.or(d.skeleton.as_ref().map(|_| true))),
    }
    .unwrap_or(false)
}

// The clips an import gives, a library's among them, become available only
// after all models have imported. Refine the probe solution before welding or
// computing LODs.
fn relax_motion(
    source: &mut Source,
    rigs: &anim::Rigs,
    texture_cache: Option<&Path>,
) -> Result<(), String> {
    let settings = anim_settings(source)?;
    if !settings.has_clips() {
        return Ok(());
    }
    let deps = anim::dependencies(&assets_root(source), &settings, rigs, source);
    let relaxed = model::skin_report::kept(
        texture_cache,
        "relax-motion",
        &[&source.hash.to_le_bytes(), deps.as_bytes()],
        || {
            let clips = anim::given_clips(source, &settings, rigs).map_err(|e| e.0)?;
            let g = source.gltf.as_ref().expect("imported model");
            model::skin_report::relax(g, rigs, settings.rig.as_deref(), &clips)
        },
    )?;
    let g = source.gltf.as_mut().expect("imported model");
    model::skin_report::apply(g, relaxed)?;
    let mut h = StableHasher::new();
    h.write_str(&deps);
    g.skin_rig_hash = Some(h.finish());
    source.hash = source_hash(source);
    Ok(())
}

/// A source's hash: its own bytes', a byte at a time, with its settings
/// and every file its glTF read.
pub(crate) fn source_hash(s: &Source) -> u64 {
    let mut h = StableHasher::new();
    h.write(&s.bytes);
    if let Some(model) = &s.authored_model {
        h.write(&model.hash);
    }
    h.write_u64(s.settings.hash());
    if let Some(g) = &s.gltf {
        if let Some(hash) = g.skin_rig_hash {
            h.write_u64(hash);
        }
        let mut ext: Vec<_> = g.external.iter().collect();
        ext.sort_by(|a, b| a.0.cmp(&b.0));
        for (p, b) in ext {
            h.write_str(p);
            h.write(b);
        }
    }
    h.finish()
}

/// One source's import; `None` when it failed, with its error on the
/// source (which then has no hash and plans nothing).
fn import_source(
    s: &mut Source,
    texture_cache: Option<&Path>,
    textures: &BTreeMap<String, Vec<u8>>,
    bases: &BTreeMap<String, model::process::TransferInput>,
    rigs: &anim::Rigs,
    files: &model::ModelFiles,
) -> Option<Made> {
    let mut made = Made::default();
    // Read here, beside the other sources, for the author and plan stages.
    if s.kind == &audio::SOUND && s.settings.input.is_some() {
        let _ = s.sound_shape();
    }
    let assets = assets_root(s);
    let base = s
        .rel
        .rsplit_once('/')
        .map_or(String::new(), |(p, _)| format!("{p}/"));
    let authored = s.authored_model.clone();
    let imported_input = s.settings.input.clone();
    let module_root = assets_root(s);
    let input_dir = s
        .settings
        .source()
        .and_then(|p| p.rsplit_once('/').map(|(dir, _)| dir))
        .unwrap_or("")
        .to_string();
    let captured = std::cell::RefCell::new(s.settings.files.clone());
    let settings_hash = s.settings.hash().to_le_bytes();
    // A glTF URI can name generated bytes (e.g. a district's maps). Only
    // actual reads add files beyond the already captured project inputs.
    let dependencies = std::cell::RefCell::new(Vec::new());
    let read_file = |path: PathBuf| {
        let bytes = std::fs::read(&path);
        dependencies.borrow_mut().push(path);
        bytes
    };
    let read = |file: &str| {
        if let Some(model) = &authored {
            return model.read(file);
        }
        if let Some(bytes) = captured.borrow().get(file) {
            return Ok(bytes.to_vec());
        }
        if imported_input.is_some() {
            if file.starts_with('/') || file.contains(['\\', ':']) {
                return Err(format!("{file}: expected a relative imported dependency"));
            }
            let path = normalise_rel(&format!("{input_dir}/{file}"));
            if !path.starts_with("assets/") && !path.starts_with("sources/") {
                return Err(format!(
                    "{file}: imported dependencies belong under the owning module's assets/ or sources/"
                ));
            }
            if let Some(bytes) = captured.borrow().get(&path) {
                return Ok(bytes.to_vec());
            }
            let checked =
                source_path::checked(&module_root, &path).map_err(|e| format!("{file}: {e}"))?;
            let bytes = files
                .capture(&checked)
                .map_err(|e| format!("{file}: {e}"))?;
            dependencies.borrow_mut().push(checked);
            let owned = bytes.to_vec();
            captured.borrow_mut().insert(path, bytes);
            return Ok(owned);
        }
        let id = normalise_rel(&format!("{base}{file}"));
        if let Some(bytes) = textures.get(&id) {
            return Ok(bytes.clone());
        }
        let checked = source_path::checked(&assets, &id).map_err(|e| format!("{file}: {e}"))?;
        read_file(checked).map_err(|e| format!("{file}: {e}"))
    };
    let imported_model = match imported_input.as_deref() {
        Some(source_schemas::world::import::ImportInput::Model(d)) => Some(&**d),
        _ => None,
    };
    let processing = authored
        .as_ref()
        .and_then(|m| m.process())
        .or(imported_model.and_then(|d| d.process.as_ref()));
    let parameters = processing.as_ref().map(|_| {
        let mut bytes = s.bytes.clone();
        bytes.extend_from_slice(&settings_hash);
        bytes
    });
    // What a model says it is (`conform character`, `conform effect`),
    // read from its text or import settings before a text becomes a glb.
    let role = if s.kind == &crate::cook::model::MODEL {
        match conform::model_role(s) {
            Ok(c) => c,
            Err(e) => {
                s.error = Some(e);
                return None;
            }
        }
    } else {
        conform::ModelRole::Prop
    };
    // A MagicaVoxel file is a model: meshed into a glTF binary here (its
    // import settings' `model { voxScale voxOrigin }` applied), so the
    // rest of the cook sees a .glb.
    let extension = s
        .path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if s.kind == &crate::cook::model::MODEL && extension == "vox" {
        match vox::VoxSettings::from_input(imported_model).and_then(|v| vox::to_glb(&s.bytes, &v)) {
            Ok(glb) => s.bytes = glb,
            Err(e) => {
                s.error = Some(e);
                return None;
            }
        }
    }
    type Imported = (Vec<(String, Vec<u8>)>, Vec<String>);
    let mut imported: Option<Imported> = None;
    if s.kind == &crate::cook::model::MODEL {
        match foreign::to_glb(
            &s.bytes,
            &s.path,
            imported_model.and_then(|d| d.unit),
            &read,
        ) {
            Ok(None) => {}
            Ok(Some(made)) => {
                s.bytes = made.glb;
                imported = Some((made.read, made.notes));
            }
            Err(e) => {
                s.error = Some(e);
                return None;
            }
        }
    }
    // Checked declarations write native geometry directly to glTF.
    if let Some(model) = &authored {
        match model.glb(0, og_shape::generators::Canopy::Leaves, texture_cache) {
            Ok((glb, _)) => s.bytes = glb,
            Err(e) => {
                s.error = Some(e);
                return None;
            }
        }
    }
    // Its stated front and up (`model { front "-x" up "+y" }`): turned
    // to +Z and +Y before pivot/height normalization, fracture cut, and load
    // (`model/orient.rs`).
    if s.kind == &crate::cook::model::MODEL {
        if let Some(name) = imported_model.and_then(|d| d.node.as_deref()) {
            match model::orient::pick(&s.bytes, name) {
                Ok(bytes) => s.bytes = bytes,
                Err(e) => {
                    s.error = Some(e);
                    return None;
                }
            }
        }
        if let Some(scale) = imported_model.and_then(|d| d.emissive_scale.as_ref()) {
            match model::orient::scale_emission(&s.bytes, scale) {
                Ok(bytes) => s.bytes = bytes,
                Err(e) => {
                    s.error = Some(e);
                    return None;
                }
            }
        }
        match model::orient::from_input(imported_model).and_then(|o| {
            o.map(|(front, up)| model::orient::apply(&s.bytes, front, up))
                .transpose()
        }) {
            Ok(Some(turned)) => s.bytes = turned,
            Ok(None) => {}
            Err(e) => {
                s.error = Some(e);
                return None;
            }
        }
        if let Some(d) = imported_model
            && (d.pivot.is_some() || d.height.is_some())
        {
            match model::orient::normalize(&s.bytes, d.pivot.as_ref(), d.height, &read) {
                Ok(normalized) => s.bytes = normalized,
                Err(e) => {
                    s.error = Some(e);
                    return None;
                }
            }
        }
    }
    if let Some(processing) = processing {
        let processed = (|| {
            let id = model::process::transfer::source(processing);
            let base = id
                .map(|id| {
                    bases
                        .get(id)
                        .ok_or_else(|| format!("transfer.source '{id}' did not import as a model"))
                })
                .transpose()?;
            model::process::apply(
                &s.bytes,
                &read,
                processing,
                parameters.as_deref().unwrap(),
                texture_cache,
                base,
            )
        })();
        match processed {
            Ok((bytes, read)) => {
                s.bytes = bytes;
                imported.get_or_insert_with(Default::default).0.extend(read);
            }
            Err(e) => {
                s.error = Some(format!("process: {e}"));
                return None;
            }
        }
    }
    // A `fracture` block: the glb cut into its chunks (`fracture.rs`).
    if s.kind == &crate::cook::model::MODEL {
        let parameters = authored
            .as_ref()
            .map_or(&[][..], |model| model.hash.as_slice());
        let input_stamp = stamp(&[Area::Fracture], &[&s.bytes, parameters, &settings_hash]);
        let fracture = match &authored {
            Some(model) => model.fracture(),
            None => imported_model
                .and_then(|d| d.fracture.as_ref())
                .map(fracture::Settings::from_input)
                .transpose(),
        };
        match fracture.and_then(|f| {
            f.map(|f| {
                let key = cache::key(
                    &[crate::format::Area::Fracture],
                    "fracture",
                    &[&s.bytes, parameters, &settings_hash],
                );
                fracture_cache::run(texture_cache, &key, input_stamp, &read, || {
                    fracture::fracture_glb(&s.bytes, &f, &read)
                })
            })
            .transpose()
        }) {
            Ok(Some((f, cached))) => {
                s.bytes = f.glb;
                s.fracture = Some(f.asset);
                // Its images now live in the binary; the files stay
                // part of the source (its hash, what it consumed).
                let (read, notes) = imported.take().unwrap_or_default();
                if cached {
                    made.reused_fracture = true;
                }
                let mut all = read;
                all.extend(f.read);
                imported = Some((all, notes));
            }
            Ok(None) => {}
            Err(e) => {
                s.error = Some(e);
                return None;
            }
        }
    }
    let mut bound = Vec::new();
    if let Some(d) = imported_model.and_then(|d| d.skeleton.as_ref()) {
        let made = if s.fracture.is_some() {
            Err("skeleton: a model that fractures into rigid chunks has no use for one; remove fracture or skeleton".into())
        } else {
            model::skeleton::bound(&s.bytes, &read, d, &settings_hash, texture_cache)
        };
        match made {
            Ok((bytes, notes)) => (s.bytes, bound) = (bytes, notes),
            Err(e) => {
                s.error = Some(e);
                return None;
            }
        }
    }
    if s.kind == &crate::cook::model::MODEL {
        let standard = |g: model::GltfSource| {
            if s.fracture.is_some() {
                return Ok((g, None));
            }
            let settings = anim_settings(s)?;
            let rewritten = |g: model::GltfSource, (bytes, notes): (Vec<u8>, Vec<String>)| {
                let mut made = model::load_with(&bytes, &read)?;
                made.external.extend(g.external);
                made.skin_notes.extend(g.skin_notes);
                made.skin_notes.extend(notes);
                for w in g.warnings {
                    if !made.warnings.contains(&w) {
                        made.warnings.push(w);
                    }
                }
                Ok::<_, String>((made, Some(bytes)))
            };
            let (mut g, bytes) = match model::person::standard(&g, rigs, settings.rig.as_deref())? {
                Some(made) => rewritten(g, made)?,
                None => (g, None),
            };
            let (grown, notes) = model::fingers::grow(&g)?;
            let (g, bytes) = match grown {
                Some(grown) => rewritten(g, (grown, notes))?,
                None => {
                    g.skin_notes.extend(notes);
                    (g, bytes)
                }
            };
            let worn = imported_model.map_or(&[][..], |d| &d.wear);
            let keep_body = imported_model.is_some_and(|d| d.keep_body);
            if worn.is_empty() {
                return Ok((g, bytes));
            }
            let garments = worn
                .iter()
                .map(|r| {
                    let made = bases
                        .get(&r.id)
                        .ok_or_else(|| format!("wear: '{}' did not import as a model", r.id))?;
                    let name = r.id.rsplit('/').next().unwrap_or(&r.id).to_string();
                    let read = |file: &str| {
                        (made.files.iter().find(|f| f.0 == file))
                            .map(|f| f.1.clone())
                            .ok_or_else(|| format!("wear: {name}: {file} was not read"))
                    };
                    Ok((name.clone(), model::load_with(&made.bytes, &read)?))
                })
                .collect::<Result<Vec<_>, String>>()?;
            let made = model::wear::dressed(&g, &garments, keep_body)?;
            rewritten(g, made)
        };
        match model::load_with(&s.bytes, &read).and_then(standard) {
            Ok((mut g, bytes)) => {
                if let Some(bytes) = bytes {
                    s.bytes = bytes;
                }
                g.skin_notes.append(&mut bound);
                let relaxed = (|| {
                    if relax_enabled(s) {
                        let settings = anim_settings(s)?;
                        model::skin_report::repair(
                            &mut g,
                            rigs,
                            settings.rig.as_deref(),
                            texture_cache,
                        )?;
                    }
                    Ok::<_, String>(())
                })();
                if let Err(error) = relaxed {
                    s.error = Some(error);
                    return None;
                }
                g.role = role;
                if let Some((read, notes)) = imported {
                    g.external
                        .extend(read.into_iter().map(|(name, bytes)| (name, bytes.into())));
                    g.warnings.extend(notes);
                }
                let base = s
                    .rel
                    .rsplit_once('/')
                    .map_or(String::new(), |(d, _)| format!("{d}/"));
                for (p, _) in &g.external {
                    // As the asset it names: `cells/../textures/a.png` is
                    // `textures/a.png` (s59).
                    let file = normalise_rel(&format!("{base}{p}"));
                    if imported_input.is_none() && authored.is_none() && file != s.rel {
                        made.consumed.push(file);
                    }
                }
                s.gltf = Some(g);
            }
            Err(e) => s.error = Some(e),
        }
    }
    s.settings.files = captured.into_inner();
    made.dependencies = dependencies.into_inner();
    Some(made)
}

/// The bundle's assets once the files other assets consume are taken out.
pub(crate) struct Resolved {
    pub(crate) known: BTreeSet<String>,
    /// Checked scene and prefab snapshots, keyed by cooked asset identity.
    pub(crate) prefab_texts: BTreeMap<String, std::sync::Arc<scene::Document>>,
}

pub(crate) fn resolve(
    assets_dir: &Path,
    sources: &mut Vec<Source>,
    ignored: &mut Vec<String>,
    mut consumed: BTreeSet<String>,
) -> Resolved {
    // A terrain's heightmap and control map are part of the terrain, an
    // environment's image part of the environment.
    for s in sources.iter() {
        let root = assets_root(s);
        consumed.extend(s.settings.files.keys().filter_map(|file| {
            root.join(file)
                .strip_prefix(assets_dir)
                .ok()
                .map(|p| p.to_string_lossy().replace('\\', "/"))
        }));
        if s.kind == &terrain::TERRAIN
            && let Ok(prepared) = terrain::get(s, &s.rel)
        {
            consumed.extend(prepared.files.iter().filter_map(|path| {
                path.strip_prefix(assets_dir)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
            }));
        }
        if let Some(prepared) = &s.rig2d {
            consumed.extend(prepared.files.iter().filter_map(|path| {
                path.strip_prefix(assets_dir)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
            }));
        }
        if let Some(timeline) = &s.timeline {
            consumed.extend(timeline.files.values().filter_map(|(path, _)| {
                path.strip_prefix(assets_dir)
                    .ok()
                    .map(|p| p.to_string_lossy().replace('\\', "/"))
            }));
        }
        if s.kind == &environment::ENVIRONMENT {
            consumed.extend(environment::environment_files(s, assets_dir));
        }
    }
    // Authored content IDs are independent of raw filenames. A terrain layer
    // remains a standalone asset even when the terrain also consumes it.
    for s in sources.iter() {
        if s.kind == &terrain::TERRAIN
            && let Ok(prepared) = terrain::get(s, &s.rel)
        {
            for layer in terrain::layer_files(&prepared.doc) {
                consumed.remove(layer);
            }
        }
    }
    // Files a .gltf references are part of that model, not assets of their own.
    sources.retain(|s| !consumed.contains(&s.rel));
    ignored.retain(|r| !consumed.contains(r));
    // TS primary and derived outputs join this set from the actual content
    // graph in the caller, not a guessed list of special-case suffixes.
    let known: BTreeSet<String> = sources.iter().map(|s| s.rel.clone()).collect();
    let prefab_texts = sources
        .iter()
        .filter_map(|s| s.scene.as_ref().map(|doc| (s.rel.clone(), doc.clone())))
        .collect();
    Resolved {
        known,
        prefab_texts,
    }
}

/// The art contract's stage: the project's look, the 2D conformance and the
/// options the 3D conformance cooks with.
pub(crate) struct Contracted {
    pub(crate) contract: Option<(String, crate::look::LookFile)>,
    pub(crate) conformed: Vec<ConformEntry>,
    pub(crate) options: CookOptions,
}

pub(crate) fn contract(
    project: &Project,
    content: &source_content::Graph,
    sources: &mut Vec<Source>,
    known: &BTreeSet<String>,
    options: &CookOptions,
    texture_cache: Option<&Path>,
    early_errors: &mut Vec<EarlyError>,
) -> Result<Contracted, CookError> {
    let assets_dir = project.assets_dir.as_path();
    // The project's look (project.ts's `look`): its art
    // contract, read before anything cooks. A line that
    // names no look of the bundle is that asset's error.
    let mut contract: Option<(String, crate::look::LookFile)> = None;
    // Its `Stylise` paint fields, which the 3D pass paints a model's colour
    // textures with in texel space (painterly 3D).
    let mut mesh_paint = None;
    // Its resolved Look / Mood colour context for VFX `$lookOutline` and `colorSource`.
    let mut vfx_look_ctx: Option<og_render_data::LookColorContext> = None;
    let project_look = project.source.input.look.as_ref().map(|look| match look {
        source_schemas::procedural::LookBase::Asset(reference) => {
            content.outputs[&reference.id].asset.clone()
        }
        source_schemas::procedural::LookBase::Preset(name) => format!("@looks/{name}"),
    });
    if let Some(id) = project_look {
        match sources.iter().find(|s| s.rel == id) {
            Some(s) if s.kind == &look::LOOK => {
                // The project's look decides the art contract, the UI pack
                // and what the models' textures cook to: one that fails stops
                // the cook with nothing changed, as a project.ts that fails
                // does, instead of cooking the project without it and again
                // once it is fixed (a mistyped mood recooked every model
                // texture twice).
                let full = look::flattened(s, assets_dir, &|id| known.contains(id))
                    .map_err(|e| CookError(format!("assets/{id}: {e} (project.ts's look)")))?;
                let c = look::contract_from(&full);
                {
                    let palette = |p: &str| -> Option<Vec<[u8; 3]>> {
                        if let Some(src) = sources
                            .iter()
                            .find(|s| s.rel == p && s.kind == &look::PALETTE)
                        {
                            return crate::look::parse_palette(
                                &src.path.to_string_lossy(),
                                &String::from_utf8_lossy(&src.bytes),
                            )
                            .ok();
                        }
                        let bytes = match look::builtin(p) {
                            Some((_, b)) => b.to_vec(),
                            None => {
                                std::fs::read(assets_dir.join(crate::runtime::asset_id(p))).ok()?
                            }
                        };
                        crate::look::parse_palette(p, &String::from_utf8_lossy(&bytes)).ok()
                    };
                    vfx_look_ctx = Some(full.color_context_with(palette));
                    match conform::texture2d::paint_of(&full, assets_dir) {
                        Ok(p) => mesh_paint = p.active().then_some(p),
                        Err(e) => early_errors.push((id.clone(), "look", e)),
                    }
                }
                contract = Some((id, c));
            }
            Some(_) => early_errors.push((
                id,
                "look",
                "project.ts's `look` names it, and it is not a look output".into(),
            )),
            None => early_errors.push((
                id.clone(),
                "look",
                format!("project.ts's `look` names assets/{id}, which does not exist"),
            )),
        }
    }
    // Resolve semantic Look / Mood colour bindings (`$lookOutline` in `file.vfx2d`
    // and `colorSource` in `file.vfx` / `file.effect` / `file.particles`) against
    // the active project Look before texture conformance and planning.
    if let Some(look_ctx) = &vfx_look_ctx {
        let mut sheet_updates: Vec<(String, Vec<u8>)> = Vec::new();
        for s in sources.iter_mut() {
            if let Some(fx) = s.fx.as_mut() {
                fx.resolve_colors(look_ctx);
            }
            if s.flipbook.is_some()
                && let Ok(val) = s.input::<serde_json::Value>()
                && val
                    .get("recipe")
                    .and_then(|r| r.get("outlineColor"))
                    .and_then(serde_json::Value::as_str)
                    == Some("$lookOutline")
            {
                match vfx2d::build_with_look(&s.rel, &val, Some(look_ctx)) {
                    Ok(built) => {
                        let sheet_rel = animated::sheet_texture_id(&s.rel);
                        s.flipbook = Some(built.sheet);
                        s.conformed = Some(std::sync::Arc::new(built.png.clone()));
                        sheet_updates.push((sheet_rel, built.png));
                    }
                    Err(e) => s.error = Some(e),
                }
            }
        }
        for (sheet_rel, png) in sheet_updates {
            if let Some(tex) = sources.iter_mut().find(|s| s.rel == sheet_rel) {
                tex.bytes = png;
                tex.hash = source_hash(tex);
            }
        }
    }
    // What the 3D pass keeps as made: read before the
    // 2D pass, which takes a sheet's own `conform` line out of its text.
    let project_conform = conform::ProjectConform {
        off: project
            .source
            .input
            .conform
            .as_ref()
            .map_or_else(Vec::new, |c| c.off.clone()),
    };
    let mut mesh_off: BTreeMap<String, String> = BTreeMap::new();
    for s in sources
        .iter()
        .filter(|s| [&crate::cook::model::MODEL, &flipbook::FLIPBOOK].contains(&s.kind))
    {
        let why = own_conform_off(s).or_else(|| {
            project_conform
                .off_by(&s.rel)
                .map(|p| format!("project.ts's conform.off: \"{p}\""))
        });
        if let Some(why) = why {
            mesh_off.insert(s.rel.clone(), why);
        }
    }
    // Conformance: the 2D textures, to the contract.
    let (conformed, mesh_textures) = conform::texture2d::conform(
        &project_conform,
        project.profile,
        assets_dir,
        sources,
        known,
        contract.as_ref(),
    )
    .map_err(CookError)?;
    // In a 3D project a texture nothing else claims is a mesh's
    // (`conform::TextureRole::Mesh`): the mesh pass holds it, unless it or
    // project.ts opts it out.
    for s in sources.iter().filter(|s| mesh_textures.contains(&s.rel)) {
        let why = own_conform_off(s).or_else(|| {
            project_conform
                .off_by(&s.rel)
                .map(|p| format!("project.ts conform.off: \"{p}\""))
        });
        if let Some(why) = why {
            mesh_off.insert(s.rel.clone(), why);
        }
    }
    // The 3D conformance reads the contract: every
    // model, the textures it uses, clips and flipbooks are held to it.
    let mut with_contract = options.clone();
    if let Some((id, c)) = &contract {
        let palette = |p: &str| -> Result<Vec<[u8; 3]>, String> {
            let bytes = match look::builtin(p) {
                Some((_, b)) => b.to_vec(),
                None => std::fs::read(assets_dir.join(crate::runtime::asset_id(p)))
                    .map_err(|e| e.to_string())?,
            };
            crate::look::parse_palette(p, &String::from_utf8_lossy(&bytes))
        };
        match conform::mesh::Conform::of(c, &palette) {
            Ok(m) => {
                with_contract.mesh.conform = m.map(|mut m| {
                    m.paint = mesh_paint.clone();
                    m.off = mesh_off.clone();
                    m.textures = mesh_textures.clone();
                    m
                })
            }
            Err(e) => early_errors.push((id.clone(), "look", e)),
        }
    }
    // A procedural model past its face budget is rebuilt from its captured
    // native input at the style's segment counts before the 3D pass
    // decimates what is left. Its stamp already carries the budget
    // (`Conform::model_desc`).
    if let Some(c) = &with_contract.mesh.conform {
        for s in sources
            .iter_mut()
            .filter(|s| s.error.is_none() && !c.off.contains_key(&s.rel))
        {
            let (Some(model), Some(g)) = (&s.authored_model, &s.gltf) else {
                continue;
            };
            // A fractured model keeps its chunks; the decimation that
            // follows holds it to the budget.
            if s.fracture.is_some() || model.process().is_some() {
                continue;
            }
            // A faceted look draws a plant's crown as solid masses.
            if model.grows_plant() && c.solid_canopies() {
                let role = g.role;
                match model
                    .glb(0, og_shape::generators::Canopy::Masses, texture_cache)
                    .and_then(|(glb, _)| {
                        Ok((model::load_with(&glb, &|file| model.read(file))?, glb))
                    }) {
                    Ok((mut g, glb)) => {
                        g.role = role;
                        s.bytes = glb;
                        s.gltf = Some(g);
                    }
                    Err(e) => s.error = Some(e),
                }
                continue;
            }
            if !c.applies(g) {
                continue;
            }
            let (budget, _) = c.budget(g);
            let role = g.role;
            let written = conform::mesh::drawn_triangles(g);
            let rebuilt = model
                .glb(budget, og_shape::generators::Canopy::Leaves, texture_cache)
                .and_then(|(glb, detail)| {
                    if detail >= 1.0 {
                        return Ok(None);
                    }
                    let mut g = model::load_with(&glb, &|file| model.read(file))?;
                    g.role = role;
                    g.segments = Some((detail, written));
                    Ok(Some((glb, g)))
                });
            match rebuilt {
                Ok(Some((glb, g))) => {
                    s.bytes = glb;
                    s.gltf = Some(g);
                }
                Ok(None) => {}
                Err(e) => s.error = Some(e),
            }
        }
        // Atlas relocation precedes both model and animation jobs, so their
        // vertices and every material map see the same authored-chart mapping.
        for s in sources
            .iter_mut()
            .filter(|s| s.error.is_none() && !c.off.contains_key(&s.rel))
        {
            if let Some(g) = s.gltf.as_mut()
                && let Err(e) = conform::mesh::repack(c, g)
            {
                s.error = Some(e);
            }
        }
    }
    Ok(Contracted {
        contract,
        conformed,
        options: with_contract,
    })
}

/// Streaming groups and what the web reads after its boot: where outputs go.
pub(crate) struct Grouped {
    pub(crate) groups: BTreeMap<String, stream::GroupDecl>,
    pub(crate) group_of: BTreeMap<String, String>,
    pub(crate) pack_faces: BTreeSet<String>,
    pub(crate) ui_later: BTreeSet<String>,
}

pub(crate) fn group(
    sources: &[Source],
    known: &BTreeSet<String>,
    early_errors: &mut Vec<EarlyError>,
    threads: usize,
    delivery: &super::delivery::Delivery<'_>,
    _content: &source_content::Graph,
    _code: &CodeGraph,
) -> Grouped {
    // Streaming groups (phase 3): every scene's, read before anything cooks.
    let (mut groups, mut group_of) = plan_groups(sources, known, early_errors, threads, delivery);
    // Inline emitters/effects derived from a `file.vfx` (`<vfx>#emitter-N`,
    // `<vfx>#effect-N`) travel with their parent VFX's streaming group, and
    // a plant's other individuals with its first's.
    for s in sources.iter().filter(|s| {
        [&effect::EMITTER, &effect::EFFECT].contains(&s.kind) || s.rel.contains("#individual-")
    }) {
        if !group_of.contains_key(&s.rel)
            && let Some((parent, _)) = s.rel.split_once('#')
            && let Some(group) = group_of.get(parent).cloned()
        {
            group_of.insert(s.rel.clone(), group.clone());
            groups
                .get_mut(&group)
                .expect("declared group")
                .assets
                .push(s.rel.clone());
        }
    }
    // Font packs' faces and default UI faces: cooked as
    // fonts by their own settings, to `<id>.face.ogb`, which the web reads
    // after the boot; text draws from the next face of its fallbacks until one lands.
    let mut pack_faces: BTreeSet<String> = sources
        .iter()
        .filter(|s| s.kind == &font_pack::FONT_PACK)
        .flat_map(font_pack::faces)
        .collect();
    for face in og_ui::pack::DEFAULT_FONT_ASSETS {
        if sources.iter().any(|s| s.rel == *face) {
            pack_faces.insert(face.to_string());
        }
    }
    let ui_later = og_ui::pack::Layer::default_pack()
        .unnamed_assets()
        .into_iter()
        .map(str::to_owned)
        .collect();
    Grouped {
        groups,
        group_of,
        pack_faces,
        ui_later,
    }
}

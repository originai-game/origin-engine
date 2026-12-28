//! Checked scene trees become packed component/resource rows. Prefab expansion,
//! streaming, paths and HLOD consume the same captured native document.
use super::{
    CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, hash_bytes, prefab, stamp,
};
use crate::format::{self, *};
use og_blob::BlobWriter;
use og_core::Schema;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

mod individuals;
mod input;
mod plots;
pub(in crate::cook) mod roads;
mod scatter;
pub use input::{Document, SourceSite};
pub(crate) use roads::{ROADS, ROADS_COLLISION};
pub(crate) use scatter::{GpuLayer, INSTANCES, collider, density_output, expand, placement};

/// Direct placements plus those inherited from every reached prefab.
pub fn subscenes(doc: &Document, documents: &BTreeMap<String, Arc<Document>>) -> Vec<String> {
    let mut out: BTreeSet<String> = doc.direct_subscenes().into_iter().collect();
    for id in prefab::reached(doc, documents) {
        if let Some(doc) = documents.get(&id) {
            out.extend(doc.direct_subscenes());
        }
    }
    out.into_iter().collect()
}

fn subscene_cycle(
    source: &str,
    placed: &str,
    documents: &BTreeMap<String, Arc<Document>>,
) -> Option<Vec<String>> {
    fn go(
        at: &str,
        target: &str,
        documents: &BTreeMap<String, Arc<Document>>,
        path: &mut Vec<String>,
        seen: &mut BTreeSet<String>,
    ) -> bool {
        path.push(at.into());
        if at == target {
            return true;
        }
        if seen.insert(at.into())
            && let Some(doc) = documents.get(at)
        {
            for next in subscenes(doc, documents) {
                if go(&next, target, documents, path, seen) {
                    return true;
                }
            }
        }
        path.pop();
        false
    }
    let mut path = vec![source.into()];
    go(placed, source, documents, &mut path, &mut BTreeSet::new()).then_some(path)
}

pub struct Prefabs<'a> {
    pub documents: &'a BTreeMap<String, Arc<Document>>,
    pub publish: bool,
}

pub fn cook(
    doc: &Document,
    source: &str,
    schemas: &BTreeMap<String, Schema>,
    known: &dyn Fn(&str) -> bool,
    prefabs: &Prefabs,
    stamp: u64,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let mut flattener = prefab::Flattener::new(prefabs.documents, schemas);
    let flat = if doc.prefab {
        vec![flattener.prefab(source)?]
    } else {
        flattener.scene(source, doc)?
    };
    let mut notes = Vec::new();
    for orphan in flattener.orphans.iter().filter(|o| o.source == source) {
        if prefabs.publish {
            return Err(CookError(format!(
                "a published game never ships an override that does nothing: {orphan}"
            )));
        }
        notes.push(format!("warning: {orphan}"));
    }
    notes.extend(doc.warnings.iter().map(|w| format!("warning: {w}")));
    let mut strings = Vec::new();
    let mut add = |s: &str| {
        let at = strings.len() as u32;
        strings.extend_from_slice(s.as_bytes());
        (at, s.len() as u32)
    };
    let name = if doc.prefab {
        flat[0].name.as_str()
    } else {
        doc.scene.name.as_deref().unwrap_or_default()
    };
    let (name_offset, name_len) = add(name);
    // Pre-flatten in the exact DFS order entities are emitted so forward,
    // sibling, parent and scene-wide `{ entity: "..." }` references resolve
    // deterministically before packing.
    let mut ordered: Vec<(&prefab::Node, u32)> = Vec::new();
    let mut parent_of: Vec<u32> = Vec::new();
    let mut children_of: Vec<Vec<(String, u32)>> = Vec::new();
    let mut roots: Vec<(String, u32)> = Vec::new();
    let mut instance_root_by_id: BTreeMap<u32, u32> = BTreeMap::new();
    let mut instance_root_of: Vec<Option<u32>> = Vec::new();
    let mut scene_by_name: BTreeMap<String, Vec<u32>> = BTreeMap::new();
    {
        let mut walk_stack: Vec<_> = flat.iter().rev().map(|n| (n, NONE)).collect();
        while let Some((node, parent)) = walk_stack.pop() {
            let idx = ordered.len() as u32;
            ordered.push((node, parent));
            parent_of.push(parent);
            children_of.push(Vec::new());
            if parent == NONE {
                if !node.local_name.is_empty() {
                    roots.push((node.local_name.clone(), idx));
                }
            } else if !node.local_name.is_empty() {
                children_of[parent as usize].push((node.local_name.clone(), idx));
            }
            let inst_root = node
                .link
                .as_ref()
                .map(|l| *instance_root_by_id.entry(l.instance).or_insert(idx));
            instance_root_of.push(inst_root);
            if !doc.prefab && !node.name.is_empty() {
                scene_by_name
                    .entry(node.name.clone())
                    .or_default()
                    .push(idx);
            }
            walk_stack.extend(node.children.iter().rev().map(|n| (n, idx)));
        }
    }
    let resolve_entity = |query: &str, from: Option<u32>| -> Result<u32, String> {
        let walk_from = |start: u32, parts: &[&str]| -> Option<u32> {
            let mut cur = start;
            for &part in parts {
                match part {
                    "." => {}
                    ".." => {
                        let p = parent_of[cur as usize];
                        if p == NONE {
                            return None;
                        }
                        cur = p;
                    }
                    "" => return None,
                    name => {
                        let mut matches = children_of[cur as usize]
                            .iter()
                            .filter(|(n, _)| n == name)
                            .map(|(_, i)| *i);
                        let first = matches.next()?;
                        if matches.next().is_some() {
                            return None;
                        }
                        cur = first;
                    }
                }
            }
            Some(cur)
        };
        let parts: Vec<&str> = query.split('/').collect();
        if parts.is_empty() || parts.iter().any(|p| p.is_empty()) {
            return Err(format!("invalid entity reference '{query}'"));
        }
        if let Some(idx) = from {
            if let Some(found) = walk_from(idx, &parts) {
                return Ok(found);
            }
            if !query.starts_with('.')
                && let Some(root_idx) = instance_root_of[idx as usize]
                && let Some(found) = walk_from(root_idx, &parts)
            {
                return Ok(found);
            }
        }
        if !doc.prefab && !query.starts_with('.') {
            let mut root_matches = roots.iter().filter(|(n, _)| n == parts[0]).map(|(_, i)| *i);
            if let Some(r0) = root_matches.next()
                && root_matches.next().is_none()
                && let Some(found) = walk_from(r0, &parts[1..])
            {
                return Ok(found);
            }
            if !query.contains('/')
                && let Some(list) = scene_by_name.get(query)
            {
                return match list.as_slice() {
                    [only] => Ok(*only),
                    _ => Err(format!(
                        "ambiguous entity reference '{query}': {} entities share that name; use a relative or full path",
                        list.len()
                    )),
                };
            }
        }
        Err(format!("unknown entity reference '{query}'"))
    };
    let rewrite_entity_patch = |record: &crate::cook::source_records::PackedRecord,
                                patch: &mut Map<String, Value>,
                                from: Option<u32>|
     -> Result<(), String> {
        fn rewrite_val(
            v: &mut Value,
            resolve: &dyn Fn(&str) -> Result<u32, String>,
        ) -> Result<(), String> {
            if let Some(arr) = v.as_array_mut() {
                for item in arr {
                    rewrite_val(item, resolve)?;
                }
                return Ok(());
            }
            if let Some(target) = v.get("entity").and_then(Value::as_str) {
                let idx = resolve(target)?;
                *v = serde_json::json!({ "$ogEntityIndex": idx });
            }
            Ok(())
        }
        let r = |q: &str| resolve_entity(q, from);
        for (field, value) in patch.iter_mut() {
            if record.column(field) == Some("Entity") {
                rewrite_val(value, &r)
                    .map_err(|e| format!("{}.{field}: {e}", record.schema.name))?;
            }
        }
        Ok(())
    };

    let mut entities = Vec::new();
    let mut lines = Vec::new();
    let mut origins = Vec::new();
    let mut sites = Vec::new();
    let mut overrides = BTreeMap::new();
    let mut refs: Vec<String> = Vec::new();
    let mut subscene_ids: Vec<String> = Vec::new();
    let mut subscene_rows = Vec::new();
    let mut prefab_ids: Vec<String> = Vec::new();
    let mut prefab_rows = Vec::new();
    let mut instance_roots = BTreeMap::new();
    let mut component_data: BTreeMap<String, Vec<(u32, Vec<u8>)>> = BTreeMap::new();
    // Sparse typed relocations: entity -> record -> field -> content token.
    let mut bindings: BTreeMap<u32, BTreeMap<String, Map<String, Value>>> = BTreeMap::new();
    let mut resource_bindings: BTreeMap<String, Map<String, Value>> = BTreeMap::new();
    for (idx, (node, parent)) in ordered.into_iter().enumerate() {
        let index = idx as u32;
        origins.push(node.file.clone());
        sites.push(&node.sites);
        if node.link.is_some() {
            let fields: Vec<_> = node
                .origins
                .iter()
                .filter(|(_, owner)| owner.as_str() == source)
                .map(|((component, field), _)| format!("{component}.{field}"))
                .collect();
            if !fields.is_empty() {
                overrides.insert(index, fields);
            }
        }
        let (name_offset, name_len) = add(&node.name);
        let mut instance = NONE;
        if let Some(model) = &node.model {
            if !known(model) {
                return Err(CookError(format!(
                    "{}:{}: model '{model}' is not an asset of this project",
                    doc.file, node.line
                )));
            }
            instance = refs.iter().position(|r| r == model).unwrap_or_else(|| {
                refs.push(model.clone());
                refs.len() - 1
            }) as u32;
        }
        if let Some(sub) = &node.subscene {
            if !prefabs.documents.get(sub).is_some_and(|d| !d.prefab) {
                return Err(CookError(format!(
                    "{}:{}: '{sub}' is not a checked scene",
                    doc.file, node.line
                )));
            }
            if let Some(chain) = subscene_cycle(source, sub, prefabs.documents) {
                return Err(CookError(format!(
                    "{}:{}: sub-scene places this scene again: {}",
                    doc.file,
                    node.line,
                    chain.join(" -> ")
                )));
            }
            let scene = subscene_ids
                .iter()
                .position(|r| r == sub)
                .unwrap_or_else(|| {
                    subscene_ids.push(sub.clone());
                    subscene_ids.len() - 1
                }) as u32;
            subscene_rows.push(SubsceneRow {
                entity: index,
                scene,
            });
        }
        let mut components = node.components.clone();
        if let Some(c) = components.get_mut("og.Collider")
            && c.get("shape").and_then(Value::as_str) == Some("capsules")
            && !c.contains_key("mesh")
            && let Some(model) = node.capsule_model()
        {
            c.insert("mesh".into(), serde_json::json!({"$ogRef": model}));
        }
        if let Some(flag) = node.static_model {
            if instance == NONE {
                return Err(CookError(format!(
                    "{}:{}: static marks a model for baked lighting: the entity has no model",
                    doc.file, node.line
                )));
            }
            let model = components.entry("og.Model".into()).or_default();
            if model.insert("static".into(), Value::Bool(flag)).is_some() {
                return Err(CookError(format!(
                    "{}:{}: og.Model.static is set twice",
                    doc.file, node.line
                )));
            }
        }
        for (name, patch) in &mut components {
            let record = doc.records.get(name).ok_or_else(|| {
                CookError(format!(
                    "{}:{}: no declared record {name}",
                    doc.file, node.line
                ))
            })?;
            rewrite_entity_patch(record, patch, Some(index))
                .map_err(|e| CookError(format!("{}:{}: {e}", doc.file, node.line)))?;
            let (bytes, relocations) = record
                .pack(patch)
                .map_err(|e| CookError(format!("{}:{}: {e}", doc.file, node.line)))?;
            if !relocations.is_empty() {
                bindings
                    .entry(index)
                    .or_default()
                    .insert(name.clone(), relocations);
            }
            component_data
                .entry(name.clone())
                .or_default()
                .push((index, bytes));
        }
        entities.push(EntityRow {
            name_offset,
            name_len,
            parent,
            instance,
        });
        lines.push(SceneLineRow {
            line: node.line as u32,
        });
        let origin = match &node.link {
            None => PrefabRow {
                prefab: NONE,
                node: NONE,
                root: NONE,
            },
            Some(link) => {
                let root = *instance_roots.entry(link.instance).or_insert(index);
                let prefab = prefab_ids
                    .iter()
                    .position(|r| r == &link.prefab)
                    .unwrap_or_else(|| {
                        prefab_ids.push(link.prefab.clone());
                        prefab_ids.len() - 1
                    }) as u32;
                PrefabRow {
                    prefab,
                    node: link.node,
                    root,
                }
            }
        };
        prefab_rows.push(origin);
    }
    let mut components = Vec::new();
    let mut payloads = Vec::new();
    for (name, rows) in component_data {
        let schema = &doc.records[&name].schema;
        let hash = schema.layout_hash();
        let size = og_core::Layout::of(schema).size();
        let (name_offset, name_len) = add(&name);
        components.push(ComponentRow {
            name_offset,
            name_len,
            layout_hash_lo: hash as u32,
            layout_hash_hi: (hash >> 32) as u32,
            rows: rows.len() as u32,
            inferred: 0,
        });
        let mut bytes = Vec::with_capacity(rows.len() * (4 + size));
        for (entity, row) in rows {
            bytes.extend_from_slice(&entity.to_le_bytes());
            bytes.extend_from_slice(&row);
        }
        payloads.push((name, bytes, (4 + size) as u32, hash, schema.to_json()));
    }
    let mut resources = Vec::new();
    let mut resource_payloads = Vec::new();
    for (name, patch) in &doc.scene.resources {
        let record = &doc.records[name];
        let mut patch = patch.clone();
        rewrite_entity_patch(record, &mut patch, None).map_err(CookError)?;
        let (packed, relocations) = record.pack(&patch).map_err(CookError)?;
        if !relocations.is_empty() {
            resource_bindings.insert(name.clone(), relocations);
        }
        let layout = og_core::Layout::of(&record.schema);
        let mut schema = record.schema.clone();
        let mut bytes = Vec::new();
        for (i, field) in record.schema.fields.iter().enumerate() {
            if patch.contains_key(&field.name) {
                bytes.extend_from_slice(&packed[layout.range(i)]);
            }
        }
        schema.fields.retain(|f| patch.contains_key(&f.name));
        let hash = schema.layout_hash();
        let (name_offset, name_len) = add(name);
        resources.push(ComponentRow {
            name_offset,
            name_len,
            layout_hash_lo: hash as u32,
            layout_hash_hi: (hash >> 32) as u32,
            rows: 1,
            inferred: 0,
        });
        resource_payloads.push((
            name.clone(),
            bytes,
            og_core::Layout::of(&schema).size() as u32,
            hash,
            schema.to_json(),
        ));
    }
    let mut ref_rows = |ids: &[String]| {
        ids.iter()
            .map(|id| {
                let (id_offset, id_len) = add(id);
                RefRow { id_offset, id_len }
            })
            .collect::<Vec<_>>()
    };
    let models = ref_rows(&refs);
    let subs = ref_rows(&subscene_ids);
    let pref = ref_rows(&prefab_ids);
    let meta = SceneMeta {
        entity_count: entities.len() as u32,
        component_count: components.len() as u32,
        ref_count: models.len() as u32,
        name_offset,
        name_len,
    };
    let mut writer = BlobWriter::new(format::Scene::type_hash(), stamp);
    writer
        .table("meta", &[meta], row_hash::<SceneMeta>())
        .table("entities", &entities, row_hash::<EntityRow>())
        .table("refs", &models, row_hash::<RefRow>())
        .table("components", &components, row_hash::<ComponentRow>())
        .raw("strings", strings, 1);
    for (name, bytes, stride, hash, json) in payloads {
        writer.rows(&format!("c.{name}"), bytes, stride, hash).raw(
            &format!("s.{name}"),
            json.into_bytes(),
            1,
        );
    }
    if !prefab_ids.is_empty() {
        writer
            .table("prefabs", &prefab_rows, row_hash::<PrefabRow>())
            .table("prefab_refs", &pref, row_hash::<RefRow>());
    }
    if !subscene_rows.is_empty() {
        writer
            .table("subscenes", &subscene_rows, row_hash::<SubsceneRow>())
            .table("subscene_refs", &subs, row_hash::<RefRow>());
    }
    if !prefabs.publish {
        writer.table("lines", &lines, row_hash::<SceneLineRow>());
        writer.raw(
            "sources",
            serde_json::to_vec(&sites).map_err(|e| CookError(e.to_string()))?,
            1,
        );
        writer.raw(
            "origins",
            serde_json::to_vec(&(origins, overrides)).map_err(|e| CookError(e.to_string()))?,
            1,
        );
    }
    if !resources.is_empty() {
        writer.table("resources", &resources, row_hash::<ComponentRow>());
        for (name, bytes, stride, hash, json) in resource_payloads {
            writer
                .rows(&format!("r.{name}"), bytes, stride.max(1), hash)
                .raw(&format!("rs.{name}"), json.into_bytes(), 1);
        }
    }
    writer.raw(
        "bindings",
        serde_json::to_vec(&(bindings, resource_bindings)).map_err(|e| CookError(e.to_string()))?,
        1,
    );
    let mut paths = Vec::new();
    for (name, input) in &doc.scene.paths {
        use crate::cook::source_schemas::media::timeline::PathKind as Input;
        let path = og_timeline::PathDesc {
            points: input
                .points
                .iter()
                .copied()
                .map(og_core::glam::Vec3::from_array)
                .collect(),
            closed: input.closed.unwrap_or(false),
            tension: input.tension.unwrap_or(0.5),
            kind: match input.kind.as_ref().unwrap_or(&Input::CatmullRom) {
                Input::CatmullRom => og_timeline::PathKind::CatmullRom,
                Input::Bezier => og_timeline::PathKind::Bezier,
                Input::Linear => og_timeline::PathKind::Linear,
            },
        };
        if name.is_empty() {
            return Err(CookError("a path needs a nonempty name".into()));
        }
        og_timeline::Path::new(path.clone()).map_err(CookError)?;
        paths.push((name.clone(), path));
    }
    if !paths.is_empty() {
        writer.raw("paths", og_timeline::paths_to_bytes(&paths), 1);
    }
    notes.push(format!(
        "{} entities, {} component table(s), {} model reference(s)",
        entities.len(),
        components.len(),
        refs.len()
    ));
    Ok((writer.finish(), notes))
}

pub(crate) static SCENE: KindDef = KindDef {
    name: "scene",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_scene,
};
pub(crate) static PREFAB: KindDef = KindDef {
    name: "prefab",
    extensions: &[],
    by_content: false,
    streams: false,
    plan: plan_scene,
};
pub(crate) static KINDS: &[&KindDef] = &[&SCENE, &PREFAB];

fn plan_scene<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let Some(doc) = &s.scene else {
        state.early_errors.push((
            s.rel.clone(),
            "scene",
            "missing checked scene document".into(),
        ));
        return;
    };
    let reached = prefab::reached(doc, cx.prefab_texts);
    let mut references: BTreeSet<String> = doc.references().into_iter().collect();
    let mut placed = Vec::new();
    for id in &reached {
        let other = cx.prefab_texts.get(id);
        if let Some(other) = other {
            references.extend(other.references());
        }
        placed.push(format!(
            "{id}#{}",
            other.map_or(0, |d| hash_bytes(
                &serde_json::to_vec(d.as_ref()).expect("native scene")
            ))
        ));
    }
    let references = references
        .into_iter()
        .map(|id| format!("{id}={}", cx.known.contains(&id)))
        .collect::<Vec<_>>()
        .join("\n");
    let records = serde_json::to_vec(doc.records.as_ref()).expect("record metadata");
    // Scatter/district snapshots include derived placements. Their author IR
    // alone is unchanged when a referenced terrain surface changes.
    let document = serde_json::to_vec(doc.as_ref()).expect("native scene");
    let st = stamp(
        &[Area::Scene],
        &[
            b"native-scene",
            &hash,
            &cx.schema_hash,
            &records,
            &document,
            references.as_bytes(),
            placed.join("\n").as_bytes(),
            &[cx.options.publish as u8],
        ],
    );
    outs.push((
        s.rel.clone(),
        format::Scene::NAME,
        st,
        Box::new(SceneJob(s)),
    ));
    if let Some(set) = &doc.instances {
        let st = stamp(&[Area::Scene], &[b"instance-set", &hash, set.as_slice()]);
        outs.push((
            format!("{}#{}", s.rel, scatter::INSTANCES),
            format::InstanceSet::NAME,
            st,
            Box::new(InstancesJob(set.clone())),
        ));
    }
    for (n, size, map) in &doc.densities {
        let st = stamp(
            &[Area::Scene],
            &[
                b"scatter-density",
                &hash,
                &size[0].to_le_bytes(),
                map.as_slice(),
                format!("{:?}", cx.options.texture).as_bytes(),
            ],
        );
        outs.push((
            format!("{}#{}", s.rel, scatter::density_output(*n)),
            format::Texture::NAME,
            st,
            Box::new(DensityJob(*size, map.clone())),
        ));
    }
    if s.kind == &SCENE {
        super::hlod::plan(cx, state, s, doc, outs);
    }
}

/// A scatter GPU layer's density map into a single-channel texture.
struct DensityJob([u32; 2], std::sync::Arc<Vec<u8>>);
impl Job for DensityJob {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let [width, height] = self.0;
        let img = super::texture::Image {
            width,
            height,
            rgba: self.1.iter().flat_map(|&v| [v, v, v, 255]).collect(),
        };
        let blob = super::texture::cook(&img, format::kind::SINGLE, &ex.options.texture, p.stamp)?;
        Ok((blob, vec![format!("{width} × {height} density map")]))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(&self.1, true)
    }
}

/// A scatter's instance set into its `og.InstanceSet` blob.
struct InstancesJob(std::sync::Arc<Vec<u8>>);
impl Job for InstancesJob {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let count = (self.0.len().saturating_sub(28) / 32) as u32;
        let mut w = BlobWriter::new(format::InstanceSet::type_hash(), p.stamp);
        w.table(
            "meta",
            &[format::InstanceSetMeta { count }],
            row_hash::<format::InstanceSetMeta>(),
        )
        .raw("set", self.0.to_vec(), 8);
        Ok((w.finish(), vec![format!("{count} instances")]))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(&self.0, false)
    }
}

struct SceneJob<'a>(&'a Source);
impl Job for SceneJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let source = self.0;
        let doc = source
            .scene
            .as_ref()
            .ok_or_else(|| CookError("missing checked scene".into()))?;
        cook(
            doc,
            &source.rel,
            ex.schemas,
            &|id| ex.known.contains(id),
            &Prefabs {
                documents: ex.prefab_texts,
                publish: ex.options.publish,
            },
            p.stamp,
        )
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}

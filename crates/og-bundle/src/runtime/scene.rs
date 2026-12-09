//! Decoded scenes, component tables and lightmaps.

use super::*;

/// One entity of a scene.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EntityDesc {
    pub name: String,
    pub parent: Option<usize>,
    /// The asset id of a model this entity instantiates (its default scene
    /// becomes the entity's children).
    pub instance: Option<String>,
    /// Where it came from when it was placed from a prefab.
    pub prefab: Option<PrefabOrigin>,
    /// The asset id of a scene placed under it (`scene "<id>"`, a
    /// sub-scene): spawned with it, or when its cell loads.
    pub subscene: Option<String>,
    /// The line that declares it in the scene's text ([`SceneLineRow`]);
    /// `None` from a publish cook.
    pub line: Option<u32>,
}

/// An entity's prefab origin (prefabs): the prefab
/// placed (an index into [`SceneDesc::prefabs`]), the node's index in that
/// prefab's own entity table, and the entity index of its instance's root.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrefabOrigin {
    pub prefab: usize,
    pub node: u32,
    pub root: usize,
}

/// One component type's values in a scene, stored flat in contiguous memory
/// sorted by entity index (2 allocations per table instead of 1 per entity).
#[derive(Clone, Debug, PartialEq)]
pub struct ComponentTable {
    pub name: String,
    /// The schema the rows are packed with (from the cook's schema set, or
    /// inferred from the scene text when `inferred`). A host migrates rows to
    /// its registered layout by field name.
    pub schema: og_core::Schema,
    pub inferred: bool,
    /// Entity indices in sorted order (parallel to chunks of `stride` in `data`).
    pub entities: Vec<usize>,
    /// Packed byte size of one row (`og_core::Layout::of(&schema).size()`).
    pub stride: usize,
    /// Packed field bytes for all rows (`entities.len() * stride`).
    pub data: Vec<u8>,
}

impl ComponentTable {
    /// Number of entity rows in this component table.
    pub fn len(&self) -> usize {
        self.entities.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entities.is_empty()
    }

    /// Iterates `(entity_index, packed_bytes)` in sorted entity order.
    pub fn iter(&self) -> impl Iterator<Item = (usize, &[u8])> + '_ {
        let stride = self.stride;
        self.entities
            .iter()
            .enumerate()
            .map(move |(i, &e)| (e, &self.data[i * stride..(i + 1) * stride]))
    }

    /// The packed value of `entity`, if it has this component (the first
    /// row for it). A binary search: a scene's spawn asks every table for
    /// every entity, and a linear one made a 5,000-entity scene quadratic.
    pub fn get(&self, entity: usize) -> Option<&[u8]> {
        let i = self.entities.partition_point(|&e| e < entity);
        self.entities
            .get(i)
            .filter(|&&e| e == entity)
            .map(|_| &self.data[i * self.stride..(i + 1) * self.stride])
    }
}

/// A scene's baked lighting as cooked (`Bundle::lightmap`).
#[derive(Clone, Debug, PartialEq)]
pub struct CookedLightmap {
    pub file: crate::lightmap::LightmapFile,
    pub width: u32,
    pub height: u32,
    /// Per array layer, RGBA f16 bits, rows top to bottom: each page's
    /// irradiance and direction layers (`lightmap::page_layers`).
    pub pages: Vec<Vec<u16>>,
}

/// A decoded scene: plain data for the host to spawn.
#[derive(Clone, Debug, PartialEq)]
pub struct SceneDesc {
    pub id: String,
    pub name: String,
    /// Parents precede children.
    pub entities: Vec<EntityDesc>,
    /// Sorted by type name.
    pub components: Vec<ComponentTable>,
    /// Its named paths (`path "<name>" { ... }`), in file order.
    pub paths: Vec<(String, og_timeline::PathDesc)>,
    /// The resource fields it sets when instantiated (`resource <Name> {
    /// ... }`), sorted by name.
    pub resources: Vec<ResourceTable>,
    /// The prefabs its entities were placed from, by asset id
    /// ([`EntityDesc::prefab`]); empty when none was.
    pub prefabs: Vec<String>,
    /// Content identities retained until the registered column's loader runs.
    pub bindings: std::collections::BTreeMap<usize, RecordBindings>,
    pub resource_bindings: RecordBindings,
    /// Original TS file per entity, omitted in publish cooks and imported models.
    pub origins: Vec<String>,
    /// Captured declaration sites by entity row and `Component.field`.
    /// Empty for publish cooks and imported models; never inferred from names.
    pub sources: Vec<std::collections::BTreeMap<String, serde_json::Value>>,
    pub overrides: std::collections::BTreeMap<usize, Vec<String>>,
}

pub type RecordBindings =
    std::collections::BTreeMap<String, serde_json::Map<String, serde_json::Value>>;

/// One resource's fields in a scene: `schema` holds only the fields the
/// text lists (the others keep the world's values) and `bytes` their
/// packed values.
#[derive(Clone, Debug, PartialEq)]
pub struct ResourceTable {
    pub name: String,
    pub schema: og_core::Schema,
    pub inferred: bool,
    pub bytes: Vec<u8>,
}

impl SceneDesc {
    pub(super) fn decode(id: &str, blob: &Blob) -> Result<SceneDesc, LoadError> {
        let meta = one::<SceneMeta>(blob)?;
        let entities = table::<EntityRow>(blob, "entities")?;
        let refs = table::<RefRow>(blob, "refs")?;
        let comps = table::<ComponentRow>(blob, "components")?;
        let strings = blob.raw("strings")?;
        let bad = |r: String| invalid(blob, r);
        let s = |o: u32, l: u32| {
            pool_str(strings, o, l)
                .map(str::to_string)
                .ok_or_else(|| bad("string out of range".into()))
        };
        let ref_ids = refs
            .iter()
            .map(|r| s(r.id_offset, r.id_len))
            .collect::<Result<Vec<_>, _>>()?;
        let mut out = Vec::with_capacity(entities.len());
        for (i, e) in entities.iter().enumerate() {
            let parent = opt(e.parent);
            if parent.is_some_and(|p| p >= i) {
                return Err(bad(format!("entity {i}: parent does not precede it")));
            }
            out.push(EntityDesc {
                name: s(e.name_offset, e.name_len)?,
                parent,
                instance: match opt(e.instance) {
                    Some(r) => Some(
                        ref_ids
                            .get(r)
                            .cloned()
                            .ok_or_else(|| bad("instance out of range".into()))?,
                    ),
                    None => None,
                },
                prefab: None,
                subscene: None,
                line: None,
            });
        }
        // Older blobs and scenes without prefabs have no `prefabs` table.
        let mut prefabs = Vec::new();
        if blob.section("prefabs").is_some() {
            prefabs = table::<RefRow>(blob, "prefab_refs")?
                .iter()
                .map(|r| s(r.id_offset, r.id_len))
                .collect::<Result<Vec<_>, _>>()?;
            let rows = table::<PrefabRow>(blob, "prefabs")?;
            if rows.len() != out.len() {
                return Err(bad("prefabs: one row per entity".into()));
            }
            for (i, r) in rows.iter().enumerate() {
                let Some(p) = opt(r.prefab) else { continue };
                let root = r.root as usize;
                if p >= prefabs.len() || root > i {
                    return Err(bad(format!("entity {i}: prefab origin out of range")));
                }
                out[i].prefab = Some(PrefabOrigin {
                    prefab: p,
                    node: r.node,
                    root,
                });
            }
        }
        // A publish cook writes no `lines` table.
        if blob.section("lines").is_some() {
            let rows = table::<SceneLineRow>(blob, "lines")?;
            if rows.len() != out.len() {
                return Err(bad("lines: one row per entity".into()));
            }
            for (e, r) in out.iter_mut().zip(rows) {
                e.line = (r.line > 0).then_some(r.line);
            }
        }
        // Older blobs and scenes without sub-scenes have no `subscenes` table.
        if blob.section("subscenes").is_some() {
            let ids = table::<RefRow>(blob, "subscene_refs")?
                .iter()
                .map(|r| s(r.id_offset, r.id_len))
                .collect::<Result<Vec<_>, _>>()?;
            for r in table::<SubsceneRow>(blob, "subscenes")? {
                let id = ids
                    .get(r.scene as usize)
                    .ok_or_else(|| bad("sub-scene out of range".into()))?;
                let e = out
                    .get_mut(r.entity as usize)
                    .ok_or_else(|| bad("sub-scene entity out of range".into()))?;
                e.subscene = Some(id.clone());
            }
        }
        let mut components = Vec::with_capacity(comps.len());
        for c in &comps {
            let name = s(c.name_offset, c.name_len)?;
            let json = std::str::from_utf8(blob.raw(&format!("s.{name}"))?)
                .map_err(|_| bad(format!("schema of {name} is not UTF-8")))?;
            let schema = og_core::Schema::from_json(json)
                .map_err(|e| bad(format!("schema of {name}: {e}")))?;
            let hash = (c.layout_hash_hi as u64) << 32 | c.layout_hash_lo as u64;
            if schema.layout_hash() != hash {
                return Err(bad(format!(
                    "schema of {name} does not match its layout hash"
                )));
            }
            let (bytes, stride) = blob.rows(&format!("c.{name}"), hash)?;
            let size = og_core::Layout::of(&schema).size();
            if stride != 4 + size {
                return Err(bad(format!(
                    "{name}: {stride}-byte rows for a {size}-byte layout"
                )));
            }
            let count = bytes.len() / stride;
            let mut entities = Vec::with_capacity(count);
            let mut sorted = true;
            let mut prev = 0usize;
            for (idx, r) in bytes.chunks_exact(stride).enumerate() {
                let entity = u32::from_le_bytes(r[..4].try_into().expect("4 bytes")) as usize;
                if entity >= out.len() {
                    return Err(bad(format!("{name}: entity index out of range")));
                }
                schema
                    .check_packed(&r[4..])
                    .map_err(|e| bad(e.to_string()))?;
                if idx > 0 && entity < prev {
                    sorted = false;
                }
                prev = entity;
                entities.push(entity);
            }
            let mut data = Vec::with_capacity(count * size);
            if sorted {
                for r in bytes.chunks_exact(stride) {
                    data.extend_from_slice(&r[4..]);
                }
            } else {
                // Stable sort by entity index so the first row for an entity stays first.
                let mut order: Vec<usize> = (0..count).collect();
                order.sort_by_key(|&i| entities[i]);
                let mut sorted_entities = Vec::with_capacity(count);
                for &i in &order {
                    sorted_entities.push(entities[i]);
                    let start = i * stride + 4;
                    data.extend_from_slice(&bytes[start..start + size]);
                }
                entities = sorted_entities;
            }
            components.push(ComponentTable {
                name,
                schema,
                inferred: c.inferred != 0,
                entities,
                stride: size,
                data,
            });
        }
        // Scenes without paths have no `paths` section.
        let paths = match blob.raw_opt("paths") {
            None => Vec::new(),
            Some(bytes) => og_timeline::paths_from_bytes(bytes).map_err(bad)?,
        };
        // Older blobs and scenes without resources have no `resources` table.
        let mut resources = Vec::new();
        if blob.section("resources").is_some() {
            for r in table::<ComponentRow>(blob, "resources")? {
                let name = s(r.name_offset, r.name_len)?;
                let json = std::str::from_utf8(blob.raw(&format!("rs.{name}"))?)
                    .map_err(|_| bad(format!("schema of resource {name} is not UTF-8")))?;
                let schema = og_core::Schema::from_json(json)
                    .map_err(|e| bad(format!("schema of resource {name}: {e}")))?;
                let hash = (r.layout_hash_hi as u64) << 32 | r.layout_hash_lo as u64;
                if schema.layout_hash() != hash {
                    return Err(bad(format!(
                        "schema of resource {name} does not match its layout hash"
                    )));
                }
                let (bytes, _) = blob.rows(&format!("r.{name}"), hash)?;
                let size = og_core::Layout::of(&schema).size();
                if bytes.len() < size {
                    return Err(bad(format!(
                        "resource {name}: {} bytes for a {size}-byte layout",
                        bytes.len()
                    )));
                }
                schema
                    .check_packed(&bytes[..size])
                    .map_err(|e| bad(e.to_string()))?;
                resources.push(ResourceTable {
                    name,
                    schema,
                    inferred: r.inferred != 0,
                    bytes: bytes[..size].to_vec(),
                });
            }
        }
        let (bindings, resource_bindings): (
            std::collections::BTreeMap<usize, RecordBindings>,
            RecordBindings,
        ) = match blob.raw_opt("bindings") {
            Some(bytes) => {
                serde_json::from_slice(bytes).map_err(|e| bad(format!("content bindings: {e}")))?
            }
            None => Default::default(),
        };
        for (entity, records) in &bindings {
            if *entity >= out.len() {
                return Err(bad("binding entity index out of range".into()));
            }
            for (name, fields) in records {
                let table = components
                    .iter()
                    .find(|t| t.name == *name && t.get(*entity).is_some())
                    .ok_or_else(|| {
                        bad(format!(
                            "binding has no component {name} on entity {entity}"
                        ))
                    })?;
                if fields.keys().any(|f| table.schema.field_index(f).is_none()) {
                    return Err(bad(format!("binding has unknown {name} field")));
                }
            }
        }
        for (name, fields) in &resource_bindings {
            let table = resources
                .iter()
                .find(|t| t.name == *name)
                .ok_or_else(|| bad(format!("binding has no resource {name}")))?;
            if fields.keys().any(|f| table.schema.field_index(f).is_none()) {
                return Err(bad(format!("binding has unknown {name} field")));
            }
        }
        let (origins, overrides): (Vec<String>, std::collections::BTreeMap<usize, Vec<String>>) =
            match blob.raw_opt("origins") {
                Some(bytes) => serde_json::from_slice(bytes)
                    .map_err(|e| bad(format!("source origins: {e}")))?,
                None => Default::default(),
            };
        if (!origins.is_empty() && origins.len() != out.len())
            || overrides.keys().any(|i| *i >= out.len())
        {
            return Err(bad("source origin entity index out of range".into()));
        }
        let sources: Vec<std::collections::BTreeMap<String, serde_json::Value>> =
            match blob.raw_opt("sources") {
                Some(bytes) => {
                    serde_json::from_slice(bytes).map_err(|e| bad(format!("source sites: {e}")))?
                }
                None => Vec::new(),
            };
        if !sources.is_empty() && sources.len() != out.len() {
            return Err(bad("source site entity index out of range".into()));
        }
        Ok(SceneDesc {
            id: id.to_string(),
            name: s(meta.name_offset, meta.name_len)?,
            entities: out,
            components,
            paths,
            resources,
            prefabs,
            bindings,
            resource_bindings,
            origins,
            sources,
            overrides,
        })
    }
}

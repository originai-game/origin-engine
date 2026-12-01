//! HLOD (docs/design.md §10.6): a scene's distant static models merged
//! into proxies, each one ordinary cooked model drawn in place of the
//! models it stands in for.
//!
//! A checked scene's `hlod` settings specify a leaf cell size in metres
//! (default 64), maximum proxy error (default size / 256; doubles per level)
//! and longest texture side (default 1024). Entities opt in with `static:
//! true` and `model: ref('module/content-id')` in their TS declaration.
//!
//! **Members.** A scene's `static` model entities (the scene's own and its
//! prefabs'; a sub-scene's are its own scene's). A model keeps drawing
//! itself, and is counted in the cook report with the reason, when it is
//! skinned or morphed, has an impostor (already its distant stand-in), a
//! cut-out or translucent material (leaf cards merge into no surface), a
//! `fracture` block or GPU instances, sets `tint`, `flash`, `variant` or
//! `sway`, is hidden, or is larger than a leaf's cell.
//!
//! **The tree.** A quadtree over x and z of the members' centres: a leaf
//! is a `size` cell holding two members or more, and each level above is
//! the cell twice as wide. A node with one child and nothing else is that
//! child; a member alone in its cell goes to the first node above with
//! company, as a leaf of its own beside that node's children, so a node
//! with children holds no model itself and the leaves show every model.
//! Nodes are laid depth first, a node's members its children's and then
//! its own.
//!
//! **A proxy** is built per node, a leaf's from its members' source
//! geometry in the scene's space and a higher node's from its children's
//! proxies with the members of its own: welded by position, without the
//! parts that lie flush on a larger one (a window on its wall: no edge
//! collapse removes a part), simplified by meshoptimizer (parts smaller
//! than its limit pruned) with the limit lowered until the measured error
//! is within the node's,
//! given normals again (split at creases past 45°), charted by xatlas at
//! one texel per error, and painted from what it stands in for by
//! og-bake's `transfer` (base colour, roughness, metalness, emission).
//! Building a level from the one below keeps a node's work to the size of
//! what it draws, where merging a town's sources for its root would not
//! fit in memory; the error it inherits is added to its own.
//!
//! Its error is measured, never assumed: how far a vertex the
//! simplification removed stands off the proxy's surface (for a part that
//! was pruned whole, no farther than the part's own size), plus its
//! children's, or one texel on the surface, whichever is larger. The
//! runtime draws the proxy while that error projects under a pixel
//! (og-render's `lod`), the rule a model's own levels are drawn by.
//!
//! **Outputs**, beside the scene's blob and in the first group, since a
//! proxy draws while its members are away: `<scene>#hlod` (`og.Hlod`, the
//! tree and the members), and per node `<scene>#hlod-<n>` (an `og.Model`
//! of one level: the tree is its levels of detail) with its
//! textures `<scene>#hlod-<n>-base`, `-surface`, `-normal` and, when a
//! member emits light, `-emissive`. When `texels` passes the mip tail
//! (`og_bundle::runtime::MIP_TAIL`) each is streamed by level, as a model's
//! `stream_textures` are: the output holds its tail, which loads with the
//! scene, and `#mips` its whole chain, read only while its proxy is drawn
//! large enough to want it (og-runtime's `stream::mips`). A node's stamp is its members' models and where
//! they stand, so an edit elsewhere in the scene cooks no proxy again.
//!
//! One thread per node, each in a fixed order: the same scene gives the
//! same bytes.

use super::model::{self, GltfSource};
use super::texture::{self, Image};
use super::vox::Bin;
use super::{
    CookError, CookOptions, Cx, Exec, Job, MeshOptions, Out, PlanState, Planned, Source, mesh_for,
    prefab, stamp,
};
use crate::cook::Split;
use crate::cook::formats::scene::Document;
use crate::cook::source_schemas::world::scene::HlodInput;
use crate::format::{
    self, Area, BlobKind, HlodCellRow, HlodMemberRow, HlodMeta, HlodNodeRow, NONE, kind, row_hash,
};
use crate::hlod::{hlod_id, node_id};
use glam::{Mat3, Mat4, Quat, Vec2, Vec3, Vec4};
use og_bake::scene::{Image as Texels, Mesh};
use og_bake::transfer::{Mips, Source as Detailed, Surface, Target, TransferSettings, transfer};
use og_blob::BlobWriter;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

mod geometry;
mod images;
mod jobs;
mod proxy;
use geometry::{Flat, creased, flatten, placed, removed_error, without_flush};
use images::{bounded, byte, linear_to_srgb, texels};
use jobs::{PageJob, ProxyJob, TreeJob};

/// The levels above the leaves a tree may have (a root 1024 leaves wide).
const MAX_LEVELS: u32 = 10;
/// The most triangles a proxy keeps; past it the simplification stops
/// keeping the surface's shape, and the measured error says by how much.
const MAX_TRIANGLES: usize = 60_000;
/// Faces meeting at more than this angle keep their own normals (cos 45°).
const CREASE_COS: f32 = 0.707;
/// The longest side a member's texture is read at (a proxy's texel is
/// centimetres to metres of surface; no proxy reads a finer level).
const IMAGE_SIDE: u32 = 512;
/// Points asked per texel along each side by the transfer.
const SAMPLES: u32 = 2;

/// A scene's `hlod` block.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub size: f32,
    pub error: f32,
    pub texels: u32,
}

impl Settings {
    fn parse(input: &HlodInput) -> Result<Settings, String> {
        let mut s = Settings {
            size: input.size.unwrap_or(64.0),
            error: input.error.unwrap_or(0.0),
            texels: input.texels.unwrap_or(1024),
        };
        if !(4.0..=4096.0).contains(&s.size) {
            return Err(format!(
                "hlod.size {} is a leaf cell's side in metres, 4 to 4096",
                s.size
            ));
        }
        if s.error == 0.0 {
            s.error = s.size / 256.0;
        }
        if !(s.error > 0.0 && s.error <= s.size * 0.25) {
            return Err(format!(
                "hlod.error {} is how far a leaf's proxy may stand off its models in metres: above 0, at most a quarter of size ({})",
                s.error,
                s.size * 0.25
            ));
        }
        if !(64..=4096).contains(&s.texels) {
            return Err(format!(
                "hlod.texels {} is the longest side of a proxy's textures, 64 to 4096",
                s.texels
            ));
        }
        Ok(s)
    }

    fn bytes(&self) -> Vec<u8> {
        [
            self.size.to_le_bytes(),
            self.error.to_le_bytes(),
            self.texels.to_le_bytes(),
        ]
        .concat()
    }
}

/// One member: a static model entity of the scene.
struct Member<'a> {
    /// Its index in the scene's entities (the scene cook's order).
    entity: u32,
    /// Its matrix in the scene's space.
    matrix: Mat4,
    source: &'a Source,
    /// Its box in the scene's space.
    lo: Vec3,
    hi: Vec3,
    emissive: bool,
}

/// What of a model the plan reads: its box in its own space and whether a
/// material of it emits light.
#[derive(Clone, Copy)]
struct Fit {
    lo: Vec3,
    hi: Vec3,
    emissive: bool,
}

/// Whether a model can be merged, else why it draws itself.
fn fit(s: &Source, options: &CookOptions) -> Result<Fit, &'static str> {
    let Some(g) = s.gltf.as_ref() else {
        return Err("not a model");
    };
    let doc = &g.doc;
    if doc.skins().next().is_some()
        || doc
            .meshes()
            .any(|m| m.primitives().any(|p| p.morph_targets().next().is_some()))
    {
        return Err("skinned or morphed");
    }
    if s.fracture.is_some() {
        return Err("destructible");
    }
    if mesh_for(s, options).is_ok_and(|m| m.impostor.is_some()) {
        return Err("with an impostor");
    }
    if g.json
        .get("extensionsUsed")
        .and_then(|v| v.as_array())
        .is_some_and(|a| a.iter().any(|e| e == "EXT_mesh_gpu_instancing"))
    {
        return Err("GPU-instanced");
    }
    if doc.materials().any(|m| {
        m.alpha_mode() == gltf::material::AlphaMode::Mask
            || m.extension_value("KHR_materials_diffuse_transmission")
                .is_some()
    }) {
        return Err("cut-out or translucent");
    }
    let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
    for (p, world) in super::conform::mesh::scene_primitives(g) {
        if p.mode() != gltf::mesh::Mode::Triangles {
            continue;
        }
        let b = p.bounding_box();
        for k in 0..8 {
            let corner = Vec3::new(
                if k & 1 == 0 { b.min[0] } else { b.max[0] },
                if k & 2 == 0 { b.min[1] } else { b.max[1] },
                if k & 4 == 0 { b.min[2] } else { b.max[2] },
            );
            let c = world.transform_point3(corner);
            if c.is_finite() {
                lo = lo.min(c);
                hi = hi.max(c);
            }
        }
    }
    if lo.cmpgt(hi).any() {
        return Err("without triangles");
    }
    Ok(Fit {
        lo,
        hi,
        emissive: doc.materials().any(|m| m.emissive_factor() != [0.0; 3]),
    })
}

/// A `Transform` block's matrix, as the runtime composes it.
fn transform(b: &serde_json::Map<String, serde_json::Value>) -> Mat4 {
    let lanes = |key: &str, default: &[f32]| -> Vec<f32> {
        b.get(key)
            .and_then(serde_json::Value::as_array)
            .map(|values| {
                values
                    .iter()
                    .filter_map(|v| v.as_f64().map(|n| n as f32))
                    .collect::<Vec<f32>>()
            })
            .filter(|v| v.len() == default.len())
            .unwrap_or_else(|| default.to_vec())
    };
    let (p, q, s) = (
        lanes("position", &[0.0; 3]),
        lanes("quaternion", &[0.0, 0.0, 0.0, 1.0]),
        lanes("scale", &[1.0; 3]),
    );
    Mat4::from_scale_rotation_translation(
        Vec3::from_slice(&s),
        Quat::from_slice(&q),
        Vec3::from_slice(&p),
    )
}

/// A cell entity of a scene: its index, its matrix in the scene's space
/// and its sub-scene.
type PlacedCell = (u32, Mat4, String);

/// The scene's members, with how many static models draw themselves by
/// reason, and its cells (entities with a `scene` line and a StreamCell).
/// Entities are counted as the scene cook lays them: depth first, parents
/// first.
fn collect<'a>(
    cx: &Cx<'a>,
    flat: &[prefab::Node],
    settings: &Settings,
) -> (
    Vec<Member<'a>>,
    BTreeMap<&'static str, usize>,
    Vec<PlacedCell>,
) {
    let mut cells = Vec::new();
    let by_rel: BTreeMap<&str, &'a Source> =
        cx.sources.iter().map(|s| (s.rel.as_str(), s)).collect();
    let mut fits: BTreeMap<&str, Result<Fit, &'static str>> = BTreeMap::new();
    let mut members = Vec::new();
    let mut left: BTreeMap<&'static str, usize> = BTreeMap::new();
    let mut index = 0u32;
    let mut stack: Vec<(&prefab::Node, Mat4)> =
        flat.iter().rev().map(|n| (n, Mat4::IDENTITY)).collect();
    while let Some((n, parent)) = stack.pop() {
        let entity = index;
        index += 1;
        let local = n
            .components
            .get("og.Transform")
            .map_or(Mat4::IDENTITY, transform);
        let model = n.model.as_ref();
        let mut is_static = n.static_model == Some(true);
        let mut own_look = None;
        if let Some(b) = n.components.get("og.Model") {
            is_static |= b.get("static").and_then(serde_json::Value::as_bool) == Some(true);
            for (field, value) in b {
                match field.as_str() {
                    "visible" if value.as_bool() == Some(false) => own_look = Some("hidden"),
                    "tint" | "flash" | "variant" | "sway" => {
                        own_look = Some("with a tint, flash, variant or sway of its own")
                    }
                    _ => {}
                }
            }
        }
        let world = parent * local;
        stack.extend(n.children.iter().rev().map(|c| (c, world)));
        if let Some(sub) = &n.subscene
            && n.components.contains_key("og.StreamCell")
        {
            cells.push((entity, world, sub.clone()));
        }
        let (Some(model), true) = (model, is_static) else {
            continue;
        };
        let Some((&rel, &source)) = by_rel.get_key_value(model.as_str()) else {
            continue;
        };
        let fit = *fits.entry(rel).or_insert_with(|| fit(source, cx.options));
        let fit = match (own_look, fit) {
            (Some(why), _) | (None, Err(why)) => {
                *left.entry(why).or_default() += 1;
                continue;
            }
            (None, Ok(f)) => f,
        };
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for k in 0..8 {
            let c = world.transform_point3(Vec3::new(
                if k & 1 == 0 { fit.lo.x } else { fit.hi.x },
                if k & 2 == 0 { fit.lo.y } else { fit.hi.y },
                if k & 4 == 0 { fit.lo.z } else { fit.hi.z },
            ));
            lo = lo.min(c);
            hi = hi.max(c);
        }
        if !(lo.is_finite() && hi.is_finite()) {
            *left.entry("placed nowhere finite").or_default() += 1;
            continue;
        }
        if (hi - lo).length() * 0.5 > settings.size {
            *left.entry("larger than a cell").or_default() += 1;
            continue;
        }
        members.push(Member {
            entity,
            matrix: world,
            source,
            lo,
            hi,
            emissive: fit.emissive,
        });
    }
    (members, left, cells)
}

/// A node as the tree is grown: its children, and the members of its own.
struct Grown {
    level: u32,
    children: Vec<Grown>,
    own: Vec<usize>,
}

/// The node over `members` (indices), all in one cell of `level`; `Err`:
/// too few for a node, handed up.
fn grow(
    level: u32,
    members: Vec<usize>,
    cell: &dyn Fn(usize, u32) -> (i32, i32),
    wrap: bool,
) -> Result<Grown, Vec<usize>> {
    if level == 0 {
        return if members.len() >= 2 {
            Ok(Grown {
                level,
                children: Vec::new(),
                own: members,
            })
        } else {
            Err(members)
        };
    }
    let mut cells: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    for m in members {
        cells.entry(cell(m, level - 1)).or_default().push(m);
    }
    let (mut children, mut own) = (Vec::new(), Vec::new());
    for (_, m) in cells {
        match grow(level - 1, m, cell, wrap) {
            Ok(g) => children.push(g),
            Err(m) => own.extend(m),
        }
    }
    if children.len() == 1 && own.is_empty() {
        return Ok(children.pop().expect("one child"));
    }
    if children.is_empty() && own.len() < 2 {
        return Err(own);
    }
    own.sort_unstable();
    // Beside children each is a leaf of its own, so every model is in a
    // node without children: the finest proxies of a tree show all of it.
    if wrap && !children.is_empty() {
        children.extend(own.drain(..).map(|m| Grown {
            level: 0,
            children: Vec::new(),
            own: vec![m],
        }));
    }
    Ok(Grown {
        level,
        children,
        own,
    })
}

/// A node of the planned tree.
struct NodePlan {
    parent: Option<usize>,
    end: usize,
    /// Its members, its descendants' first: a range of the members.
    first: usize,
    count: usize,
    /// Of them, its own: the range's end.
    own: usize,
    level: u32,
    children: Vec<usize>,
    /// Over cells: the cells' roots it stands for (of `Shared::cells`).
    cells: Vec<usize>,
    center: Vec3,
    radius: f32,
    emissive: bool,
    stamp: u64,
}

fn lay(
    g: Grown,
    parent: Option<usize>,
    nodes: &mut Vec<NodePlan>,
    order: &mut Vec<usize>,
) -> usize {
    let me = nodes.len();
    nodes.push(NodePlan {
        parent,
        end: 0,
        first: order.len(),
        count: 0,
        own: g.own.len(),
        level: g.level,
        children: Vec::new(),
        cells: Vec::new(),
        center: Vec3::ZERO,
        radius: 0.0,
        emissive: false,
        stamp: 0,
    });
    let children: Vec<usize> = g
        .children
        .into_iter()
        .map(|c| lay(c, Some(me), nodes, order))
        .collect();
    order.extend(g.own);
    let end = nodes.len();
    let n = &mut nodes[me];
    n.children = children;
    n.end = end;
    n.count = order.len() - n.first;
    me
}

/// Lays a node over cells (`g.own` cell indices) and its children after
/// the scene's own nodes; it holds no member (`first`: past them all).
fn lay_cells(g: Grown, parent: Option<usize>, nodes: &mut Vec<NodePlan>, first: usize) -> usize {
    let me = nodes.len();
    nodes.push(NodePlan {
        parent,
        end: 0,
        first,
        count: 0,
        own: 0,
        level: g.level,
        children: Vec::new(),
        cells: g.own,
        center: Vec3::ZERO,
        radius: 0.0,
        emissive: false,
        stamp: 0,
    });
    let children: Vec<usize> = g
        .children
        .into_iter()
        .map(|c| lay_cells(c, Some(me), nodes, first))
        .collect();
    let end = nodes.len();
    nodes[me].children = children;
    nodes[me].end = end;
    me
}

/// A built proxy: its mesh in the scene's space and its pages.
struct Proxy {
    positions: Vec<Vec3>,
    normals: Vec<Vec3>,
    /// MikkTSpace on the page, with the bitangent up the image.
    tangents: Vec<Vec4>,
    /// On the page, 0 to 1, v down.
    uvs: Vec<Vec2>,
    indices: Vec<u32>,
    width: u32,
    height: u32,
    /// sRGB base colour, RGBA8.
    base: Vec<u8>,
    /// glTF's metallic-roughness layout: roughness in green, metalness in
    /// blue.
    surface: Vec<u8>,
    /// Tangent-space normals: what its models' surfaces and normal maps
    /// show that its simpler surface does not.
    normal: Vec<u8>,
    /// sRGB emission over `emissive_scale`.
    emissive: Vec<u8>,
    emissive_scale: f32,
    /// How far its surface stands off its members' (its children's too).
    geometry: f32,
    /// The length of surface one texel covers.
    texel: f32,
    /// The triangles of the members it stands in for.
    source_triangles: usize,
}

impl Proxy {
    fn error(&self) -> f32 {
        self.geometry.max(self.texel)
    }
}

/// A node's proxy, built once by whichever job asks first.
type Built = OnceLock<Result<Arc<Proxy>, String>>;
type ProxyCell = Arc<Built>;

/// The proxy of the node whose stamp is `stamp`, as every plan of this
/// process shares it while one holds it.
fn registered(stamp: u64) -> ProxyCell {
    static BUILT: Mutex<BTreeMap<u64, std::sync::Weak<Built>>> = Mutex::new(BTreeMap::new());
    let mut built = BUILT.lock().expect("no poisoning");
    if let Some(cell) = built.get(&stamp).and_then(std::sync::Weak::upgrade) {
        return cell;
    }
    built.retain(|_, w| w.strong_count() > 0);
    let cell = ProxyCell::default();
    built.insert(stamp, Arc::downgrade(&cell));
    cell
}

/// A cell under a node over cells: the cell entity, its matrix in the
/// scene's space, its sub-scene's tree (an index of `Shared::subs`) and
/// the root of it the node stands in for.
#[derive(Clone, Copy)]
struct CellRef {
    entity: u32,
    matrix: Mat4,
    sub: usize,
    root: usize,
}

/// A model's flattened source, made once by whichever node asks first.
type FlatCell = Arc<OnceLock<Result<Arc<Flat>, String>>>;
/// A model's image by its asset, its index and whether it is sRGB.
type ImageKey<'a> = (&'a str, usize, bool);

/// What a scene's HLOD jobs share: the plan, and each node's proxy built
/// once by the first job that needs it.
struct Shared<'a> {
    scene: String,
    /// The scene: its streamed pages' whole chains are cached on it.
    source: &'a Source,
    settings: Settings,
    members: Vec<Member<'a>>,
    nodes: Vec<NodePlan>,
    left: BTreeMap<&'static str, usize>,
    /// Per node, its proxy: shared by stamp with every other plan that
    /// builds the same node ([`registered`]), so a cell's root is built
    /// once for its own scene and the scene over its cells.
    proxies: Vec<ProxyCell>,
    /// The cells its nodes over cells stand for, and their sub-scenes'
    /// trees (planned without outputs of their own).
    cells: Vec<CellRef>,
    subs: Vec<Arc<Shared<'a>>>,
    flats: Mutex<BTreeMap<&'a str, FlatCell>>,
    images: Mutex<BTreeMap<ImageKey<'a>, Arc<Mips>>>,
}

/// A proxy's textures, in the order of its glTF's images.
const PAGES: [&str; 4] = ["base", "surface", "normal", "emissive"];

fn page_id(scene: &str, n: usize, page: usize) -> String {
    format!("{}-{}", node_id(scene, n), PAGES[page])
}

/// A scene's tree as planned: its nodes, their members and, `with_cells`,
/// the nodes over its cells; with the tree's stamp. None when the scene
/// does not flatten (its own cook reports why).
fn planned<'a>(
    cx: &Cx<'a>,
    s: &'a Source,
    doc: &Document,
    settings: Settings,
    with_cells: bool,
) -> Option<(Arc<Shared<'a>>, u64)> {
    // The scene's own cook reports what does not flatten.
    let flat = prefab::Flattener::new(cx.prefab_texts, cx.schemas)
        .scene(&s.rel, doc)
        .ok()?;
    let (found, left, placed_cells) = collect(cx, &flat, &settings);
    let center = |m: usize| (found[m].lo + found[m].hi) * 0.5;
    let cell = |m: usize, level: u32| {
        let c = center(m);
        let side = |v: f32| ((v / settings.size).floor() as i32) >> level.min(30);
        (side(c.x), side(c.z))
    };
    let mut roots: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
    for m in 0..found.len() {
        roots.entry(cell(m, MAX_LEVELS)).or_default().push(m);
    }
    let mut nodes = Vec::new();
    let mut order = Vec::new();
    let mut alone = 0;
    for (_, m) in roots {
        match grow(MAX_LEVELS, m, &cell, true) {
            Ok(g) => {
                lay(g, None, &mut nodes, &mut order);
            }
            Err(m) => alone += m.len(),
        }
    }
    let mut left = left;
    if alone > 0 {
        left.insert("with no other model near", alone);
    }
    // The members in the tree's order.
    let mut found: Vec<Option<Member>> = found.into_iter().map(Some).collect();
    let members: Vec<Member> = order
        .iter()
        .map(|&m| found[m].take().expect("a member is in one node"))
        .collect();
    let settings_bytes = settings.bytes();
    for n in &mut nodes {
        let mine = &members[n.first..n.first + n.count];
        let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        let mut described = Vec::new();
        for m in mine {
            lo = lo.min(m.lo);
            hi = hi.max(m.hi);
            n.emissive |= m.emissive;
            described.extend_from_slice(m.source.rel.as_bytes());
            described.push(0);
            described.extend_from_slice(&m.source.hash.to_le_bytes());
            described.extend_from_slice(format!("{:?}", m.source.settings).as_bytes());
            described.extend_from_slice(bytemuck::cast_slice(&m.matrix.to_cols_array()));
        }
        n.center = (lo + hi) * 0.5;
        n.radius = ((hi - lo) * 0.5).length().max(1e-3);
        n.stamp = stamp(
            &[Area::Hlod],
            &[
                b"hlod-node",
                Area::Hlod.identity().as_bytes(),
                &settings_bytes,
                &n.level.to_le_bytes(),
                &(n.own as u64).to_le_bytes(),
                cx.mesh_desc.as_bytes(),
                cx.tex_desc.as_bytes(),
                &described,
            ],
        );
    }
    // Over the cells: each cell's sub-scene's roots, at the cell, grouped
    // as members are, after the scene's own nodes.
    let (mut cells, mut subs) = (Vec::new(), Vec::new());
    if with_cells {
        let mut by_rel: BTreeMap<&str, usize> = BTreeMap::new();
        for (entity, matrix, sub) in &placed_cells {
            let at = match by_rel.get(sub.as_str()) {
                Some(&at) => Some(at),
                None => cx
                    .sources
                    .iter()
                    .find(|x| x.rel == *sub)
                    .and_then(|x| {
                        let doc = x.scene.as_ref()?;
                        let settings = Settings::parse(doc.scene.hlod.as_ref()?).ok()?;
                        planned(cx, x, doc, settings, false)
                    })
                    .map(|(tree, _)| {
                        subs.push(tree);
                        by_rel.insert(sub.as_str(), subs.len() - 1);
                        subs.len() - 1
                    }),
            };
            let Some(at) = at else { continue };
            let tree: &Shared = &subs[at];
            for root in (0..tree.nodes.len()).filter(|&r| tree.nodes[r].parent.is_none()) {
                cells.push(CellRef {
                    entity: *entity,
                    matrix: *matrix,
                    sub: at,
                    root,
                });
            }
        }
        let at = |c: usize| {
            cells[c]
                .matrix
                .transform_point3(subs[cells[c].sub].nodes[cells[c].root].center)
        };
        let cell_of = |c: usize, level: u32| {
            let p = at(c);
            let side = |v: f32| ((v / settings.size).floor() as i32) >> level.min(30);
            (side(p.x), side(p.z))
        };
        let mut groups: BTreeMap<(i32, i32), Vec<usize>> = BTreeMap::new();
        for c in 0..cells.len() {
            groups.entry(cell_of(c, MAX_LEVELS)).or_default().push(c);
        }
        for (_, c) in groups {
            if let Ok(g) = grow(MAX_LEVELS, c, &cell_of, false) {
                lay_cells(g, None, &mut nodes, members.len());
            }
        }
        // Each over its cells' roots and its children: where they stand,
        // a level above the highest, and a stamp of what they are.
        let over: Vec<usize> = (0..nodes.len())
            .rev()
            .filter(|&n| !nodes[n].cells.is_empty() || nodes[n].count == 0)
            .collect();
        for n in over {
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let (mut level, mut emissive, mut described) = (0, false, Vec::new());
            for &c in &nodes[n].cells {
                let cell = &cells[c];
                let root = &subs[cell.sub].nodes[cell.root];
                let centre = cell.matrix.transform_point3(root.center);
                let scale = cell
                    .matrix
                    .to_scale_rotation_translation()
                    .0
                    .abs()
                    .max_element();
                lo = lo.min(centre - root.radius * scale);
                hi = hi.max(centre + root.radius * scale);
                level = level.max(root.level + 1);
                emissive |= root.emissive;
                described.extend_from_slice(&root.stamp.to_le_bytes());
                described.extend_from_slice(&cell.entity.to_le_bytes());
                described.extend_from_slice(bytemuck::cast_slice(&cell.matrix.to_cols_array()));
            }
            for &c in &nodes[n].children.clone() {
                let child = &nodes[c];
                lo = lo.min(child.center - child.radius);
                hi = hi.max(child.center + child.radius);
                level = level.max(child.level + 1);
                emissive |= child.emissive;
                described.extend_from_slice(&child.stamp.to_le_bytes());
            }
            let node = &mut nodes[n];
            node.center = (lo + hi) * 0.5;
            node.radius = ((hi - lo) * 0.5).length().max(1e-3);
            node.level = level;
            node.emissive = emissive;
            node.stamp = stamp(
                &[Area::Hlod],
                &[
                    b"hlod-cells",
                    Area::Hlod.identity().as_bytes(),
                    &settings_bytes,
                    &level.to_le_bytes(),
                    &described,
                ],
            );
        }
    }
    let node_stamps: Vec<u8> = nodes.iter().flat_map(|n| n.stamp.to_le_bytes()).collect();
    let entities: Vec<u8> = members
        .iter()
        .flat_map(|m| m.entity.to_le_bytes())
        .collect();
    let left_desc = format!("{left:?}");
    let tree_stamp = stamp(
        &[Area::Hlod],
        &[
            b"hlod",
            Area::Hlod.identity().as_bytes(),
            &settings_bytes,
            &node_stamps,
            &entities,
            left_desc.as_bytes(),
        ],
    );
    Some((
        Arc::new(Shared {
            scene: s.rel.clone(),
            source: s,
            settings,
            proxies: nodes.iter().map(|n| registered(n.stamp)).collect(),
            cells,
            subs,
            members,
            nodes,
            left,
            flats: Mutex::default(),
            images: Mutex::default(),
        }),
        tree_stamp,
    ))
}

/// Plans a scene's HLOD outputs: nothing without an `hlod` block.
pub(crate) fn plan<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    doc: &Document,
    outs: &mut Vec<Out<'a>>,
) {
    let Some(input) = &doc.scene.hlod else {
        return;
    };
    let refused = |state: &mut PlanState, e: String| {
        state.early_errors.push((s.rel.clone(), "scene", e));
    };
    let settings = match Settings::parse(input) {
        Ok(v) => v,
        Err(e) => return refused(state, e),
    };
    let Some((shared, tree_stamp)) = planned(cx, s, doc, settings, true) else {
        return;
    };
    // The cook's workers take outputs in this order, and a proxy waits
    // for its children's: the proxies first, each node after everything
    // under it (a later index, laid depth first), so the workers start on
    // as many leaves; then the pages and the tree, which only read them.
    for (n, node) in shared.nodes.iter().enumerate().rev() {
        outs.push((
            node_id(&s.rel, n),
            format::Model::NAME,
            stamp(
                &[Area::Hlod, Area::Model],
                &[b"hlod-model", &node.stamp.to_le_bytes()],
            ),
            Box::new(ProxyJob(shared.clone(), n)),
        ));
    }
    for (n, node) in shared.nodes.iter().enumerate() {
        for page in 0..if node.emissive { 4 } else { 3 } {
            let st = |word: &[u8]| {
                stamp(
                    &[Area::Hlod, Area::Texture],
                    &[b"hlod-page", &[page as u8], &node.stamp.to_le_bytes(), word],
                )
            };
            let id = page_id(&s.rel, n, page);
            let job = |split| Box::new(PageJob(shared.clone(), n, page, split));
            // Streamed by level when a page may pass the mip tail: the
            // tail loads with the scene, the whole chain only when its
            // proxy is drawn large enough to want it.
            if settings.texels > crate::runtime::MIP_TAIL {
                let mips = st(b"mips");
                outs.push((
                    id.clone(),
                    format::Texture::NAME,
                    st(b"tail"),
                    job(Split::Tail(mips)),
                ));
                outs.push((
                    crate::runtime::mips_id(&id),
                    format::Texture::NAME,
                    mips,
                    job(Split::Mips),
                ));
            } else {
                outs.push((id, format::Texture::NAME, st(b""), job(Split::Whole(None))));
            }
        }
    }
    outs.push((
        hlod_id(&s.rel),
        format::Hlod::NAME,
        tree_stamp,
        Box::new(TreeJob(shared.clone())),
    ));
}

//! Typed terrain declarations share a checked surface with navigation/scatter.
//! Existing native kernels own noise, erosion, rivers, controls and edits.
//! The writer keeps independently compressed tile/LOD heights, horizons,
//! controls and holes.

use super::{
    CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, assets_root, model, stamp,
};
use crate::format::{self, Area, BlobKind};
use glam::{DVec2, DVec3};
use og_blob::BlobWriter;

mod semantics;

pub(crate) struct Prepared {
    pub doc: TerrainDoc,
    pub hash: u64,
    /// The hash of all but the settings, which a district's streets join.
    base: u64,
    pub files: Vec<std::path::PathBuf>,
    field: std::sync::OnceLock<Result<Field, String>>,
    inputs: std::collections::BTreeMap<String, Vec<u8>>,
    fields: std::sync::Arc<super::field::Fields>,
    streets: Vec<super::district::terrain::DistrictStreets>,
    id: String,
    origin: crate::cook::generator::source::Diagnostic,
    /// The cooked surface ([`SURFACE_DIR`]), read back while its stamp is
    /// `hash`.
    cooked: std::path::PathBuf,
    /// Its generation's finished stages
    /// ([`STAGE_DIR`]).
    stages: std::path::PathBuf,
}

/// Each terrain's last surface, `<dir>/<id>.ogb`, stamped with its
/// [`Prepared::hash`]: scatter, navigation and the terrain writer read it
/// back instead of regenerating the terrain (a 1025² eroded island took
/// 43 s for every scatter edit). Exact f32 samples, so a warm cook projects
/// onto the same heights as a cold one.
pub(crate) const SURFACE_DIR: &str = ".og/cook/terrain";
/// The stage stores' directory under the project, one store per terrain.
const STAGE_DIR: &str = ".og/cook/terrain-stages";

/// The finished stages kept in `dir`, by this cook's terrain code.
fn stage_store(dir: &std::path::Path) -> og_generation::DiskStore {
    og_generation::DiskStore::new(dir.to_owned(), format::identities(&[Area::Terrain]))
}

const SURFACE_TYPE_HASH: u64 = 0x5465_7272_5375_7266; // "TerrSurf"

impl Prepared {
    /// Warm output plans need only the input key. Actual consumers share one
    /// immutable surface, computed on their worker or read from its cooked
    /// copy, never a quantized reload.
    pub(crate) fn surface(&self) -> Result<&Field, String> {
        self.field
            .get_or_init(|| {
                if let Some(field) = Field::read(&self.cooked, self.hash) {
                    return Ok(field);
                }
                let mut store = stage_store(&self.stages);
                let field = self.make(&mut store, &mut |_, _| {})?;
                store.prune();
                // A cache: a failed write only costs the next cook a rebuild.
                let _ = field.write(&self.cooked, self.hash);
                Ok(field)
            })
            .as_ref()
            .map_err(|message| self.diagnostic(message))
    }

    /// The terrain with `streets` laid into it: what the districts laid
    /// on it lie on. Its stages come from the same per-stage store the
    /// surface's do, so the surface made later reads them back.
    pub(crate) fn with_streets(
        &self,
        streets: &[super::district::terrain::DistrictStreets],
    ) -> Result<Field, String> {
        let mut store = stage_store(&self.stages);
        field(
            &self.doc,
            &self.inputs,
            &self.fields,
            streets,
            &mut store,
            &mut |_, _| {},
        )
        .map_err(|message| self.diagnostic(&message))
    }

    /// Takes the district streets `s` (its source) now holds into its
    /// surface and its stamp.
    pub(crate) fn settle(&mut self, s: &Source) {
        self.streets = s.settings.streets.clone();
        self.hash = surface_hash(self.base, s);
    }

    /// The surface made again, uncached, with `stage` seeing the heights
    /// after each stage that ran, by its name: the generator's
    /// ([`og_worldgen::terrain::Recipe::run`], its edit layers and
    /// district streets among them).
    pub(crate) fn staged(&self, stage: &mut dyn FnMut(&str, &[f32])) -> Result<Field, String> {
        self.make(&mut og_worldgen::graph::NoStore, stage)
            .map_err(|message| self.diagnostic(&message))
    }

    fn make(
        &self,
        store: &mut dyn og_worldgen::graph::Store,
        stage: &mut dyn FnMut(&str, &[f32]),
    ) -> Result<Field, String> {
        let streets: Vec<_> = self
            .streets
            .iter()
            .filter(|c| c.terrain == self.id)
            .cloned()
            .collect();
        field(
            &self.doc,
            &self.inputs,
            &self.fields,
            &streets,
            store,
            stage,
        )
    }

    fn diagnostic(&self, message: &str) -> String {
        crate::cook::generator::source::Diagnostic {
            message: message.to_owned(),
            ..self.origin.clone()
        }
        .to_string()
    }
}

/// The outputs of the terrain `d` generates beside its own: `#spots` where it
/// has caves.
pub(crate) fn outputs(
    d: Option<&og_api::wire::TerrainDesc>,
) -> std::collections::BTreeMap<String, String> {
    let caves = d.is_some_and(|d| {
        (d.stages.iter()).any(|s| matches!(s, og_api::wire::TerrainStage::Caves(_)))
    });
    let spots = caves.then(|| ("spots".into(), super::table::TABLE.name.into()));
    spots.into_iter().collect()
}

/// The table of og.Spot of the terrain `id`'s caves ([`outputs`]).
pub(crate) fn spots(
    root: &std::path::Path,
    id: &str,
    p: &Prepared,
) -> Result<Option<Source>, String> {
    if outputs(p.doc.generate.as_ref()).is_empty() {
        return Ok(None);
    }
    let mut lights = 0;
    let mut rooms = 0;
    let rows: Vec<_> = (p.surface()?.spots.iter())
        .map(|&[cave, kind, x, y, z, yaw]| {
            let cave = cave as u32 + 1;
            let (kind, name) = match kind as u32 {
                0 => {
                    (lights, rooms) = (0, 0);
                    ("entrance", format!("cave{cave}-entrance"))
                }
                1 => {
                    rooms += 1;
                    ("spawn", format!("cave{cave}-room{rooms}"))
                }
                2 => ("treasure", format!("cave{cave}-treasure")),
                _ => {
                    lights += 1;
                    ("light", format!("cave{cave}-light{lights}"))
                }
            };
            serde_json::json!({"id": name, "values": {
                "kind": kind, "position": [x, y, z], "yaw": yaw,
                "sheltered": kind != "entrance",
            }})
        })
        .collect();
    let file = serde_json::json!({"$ogFile": super::table::TABLE.name, "value": {
        "record": "og.Spot", "rows": rows,
    }});
    let data = crate::cook::generator::value::Data::from_json(&file)?;
    let bytes = data.as_bytes().to_vec();
    Ok(Some(Source::made(
        root,
        format!("{id}#spots"),
        &super::table::TABLE,
        bytes,
    )))
}

pub(crate) type Terrains = std::collections::BTreeMap<String, Prepared>;

pub(crate) fn get<'a>(s: &'a Source, id: &str) -> Result<&'a Prepared, String> {
    s.terrains.get(id).ok_or_else(|| {
        format!("terrain '{id}' is not checked TS content; use its canonical module/content ID")
    })
}

pub(crate) fn layer_files(doc: &TerrainDoc) -> impl Iterator<Item = &String> {
    doc.layers.iter().flat_map(|(a, n, _)| [a, n]).flatten()
}

pub(crate) fn prepare(
    root: &std::path::Path,
    s: &Source,
    doc: TerrainDoc,
    origin: crate::cook::generator::source::Diagnostic,
) -> Result<Prepared, String> {
    let assets = assets_root(s);
    let files: Vec<_> = doc
        .heightmap
        .iter()
        .chain(&doc.control)
        .chain(&doc.holes)
        .cloned()
        .collect();
    let mut hash = og_core::hash::StableHasher::new();
    hash.write_u64(s.hash);
    if let Some(d) = &doc.generate {
        // As the project's look has it made.
        hash.write(&og_api::wire::encode_value(d));
    }
    let mut inputs = std::collections::BTreeMap::new();
    let mut paths = Vec::new();
    for path in &files {
        let checked =
            crate::cook::source_path::checked(&assets, path).map_err(|e| format!("{path}: {e}"))?;
        let bytes = std::fs::read(&checked).map_err(|e| format!("{path}: {e}"))?;
        hash.write_u64(super::hash_bytes(&bytes));
        inputs.insert(path.clone(), bytes);
        paths.push(checked);
    }
    if let Some(id) = &doc.preserve {
        hash.write_u64(super::field::get(&s.fields, id)?.hash);
    }
    let base = hash.finish();
    Ok(Prepared {
        doc,
        hash: surface_hash(base, s),
        base,
        files: paths,
        field: Default::default(),
        inputs,
        fields: s.fields.clone(),
        streets: s.settings.streets.clone(),
        cooked: root.join(SURFACE_DIR).join(format!("{}.ogb", s.rel)),
        stages: root.join(STAGE_DIR).join(&s.rel),
        id: s.rel.clone(),
        origin,
    })
}

fn surface_hash(base: u64, s: &Source) -> u64 {
    stamp(
        &[Area::Terrain],
        &[
            b"terrain surface fields",
            &base.to_le_bytes(),
            &s.settings.hash().to_le_bytes(),
        ],
    )
}

/// The stamp's dependencies: each file the terrain reads, with its hash,
/// and whether each layer texture is an asset.
pub(crate) fn terrain_dependencies(
    s: &Source,
    known: &dyn Fn(&str) -> bool,
    provided: &crate::cook::provided::Provided,
) -> String {
    let Ok(terrain) = get(s, &s.rel) else {
        return String::new();
    };
    let mut out = vec![format!("source={:016x}", terrain.hash)];
    out.extend(layer_files(&terrain.doc).map(|t| format!("{t}={}", named(known, provided, t))));
    // A layer's ground may be its texture's.
    let grounds = terrain
        .doc
        .layers
        .iter()
        .map(|(_, _, l)| (l.soft, l.pressed));
    out.extend(grounds.map(|g| format!("{g:?}")));
    out.join("\n")
}

/// What a terrain's stamp records of a layer asset: the project's own
/// (`true`), a used bundle's with its type, or neither (`false`).
fn named(
    known: &dyn Fn(&str) -> bool,
    provided: &crate::cook::provided::Provided,
    t: &str,
) -> String {
    let id = crate::runtime::asset_id(t);
    match (known(id), provided.ty(id)) {
        (true, _) => "true".into(),
        (false, Some(ty)) => format!("uses {ty}"),
        (false, None) => "false".into(),
    }
}

/// A decoded heightmap: samples in 0..1 (PNG) or as stored (EXR), row-major.
pub(crate) struct Heightmap {
    pub columns: u32,
    pub rows: u32,
    pub values: Vec<f32>,
    pub exr: bool,
}

/// Decodes a heightmap: a grey (or any) PNG to its first channel at 16
/// bits in 0..1, an EXR to its first channel as stored.
pub(crate) fn decode_heightmap(name: &str, bytes: &[u8]) -> Result<Heightmap, String> {
    let exr = name.to_ascii_lowercase().ends_with(".exr");
    let (columns, rows, values) = match super::texture::grey_exr::decode(bytes) {
        Some(grey) => grey.map_err(|e| format!("{name}: {e}"))?,
        None => {
            let img = image::load_from_memory(bytes).map_err(|e| format!("{name}: {e}"))?;
            let values = if exr {
                img.to_rgb32f().into_raw().chunks(3).map(|p| p[0]).collect()
            } else {
                (img.to_luma16().into_raw().into_iter())
                    .map(|v| v as f32 / 65535.0)
                    .collect()
            };
            (img.width(), img.height(), values)
        }
    };
    if columns < 2 || rows < 2 {
        return Err(format!(
            "{name} is {columns} × {rows}: a heightmap needs at least 2 × 2"
        ));
    }
    if values.iter().any(|v| !v.is_finite()) {
        return Err(format!("{name} holds a value that is not a finite number"));
    }
    Ok(Heightmap {
        columns,
        rows,
        values,
        exr,
    })
}

/// A terrain file's settings, read and checked.
pub(crate) struct TerrainDoc {
    /// Explicit raw height image under the owning module, if image-sourced.
    pub heightmap: Option<String>,
    /// Its generation (og.procgen.heightmap's TerrainDesc), if generated.
    pub generate: Option<og_api::wire::TerrainDesc>,
    pub heightfield: Option<super::super::generator::Heightfield>,
    pub preserve: Option<String>,
    /// The control maps (asset paths), one per four layers.
    pub control: Vec<String>,
    /// The hole map (an asset path).
    pub holes: Option<String>,
    /// A heightfield source's own hole mask, one byte per cell.
    pub cut: Option<Vec<u8>>,
    pub height: [f32; 2],
    pub size: Option<[f32; 2]>,
    pub tile: u32,
    pub height_blend: f32,
    pub tracks: og_render_data::TrackLook,
    pub cast_shadows: bool,
    pub collision: bool,
    pub lod_spacing: f32,
    pub lod_ring: u32,
    pub layers: Vec<(Option<String>, Option<String>, og_render_data::TerrainLayer)>,
}

/// The ground a layer without a `ground` lies on for certain: the snow, the
/// dry sand and the wet soil of a file.surface, `desc`.
pub(crate) fn ground_of(desc: &og_api::wire::SurfaceDesc) -> Option<og_api::wire::TerrainGround> {
    use og_api::wire::{SurfacePattern, TerrainGround};
    match desc.pattern {
        SurfacePattern::Snow => Some(TerrainGround::Snow),
        SurfacePattern::Sand if desc.moisture < 0.4 => Some(TerrainGround::Sand),
        SurfacePattern::Soil if desc.moisture >= 0.4 => Some(TerrainGround::Mud),
        _ => None,
    }
}

/// `ground_of` answers a layer texture's own [`ground_of`], if a file.surface
/// makes it.
pub(crate) fn declaration(
    input: crate::cook::source_schemas::procedural::terrain::TerrainInput,
    form: &og_core::form::Form,
    ground_of: &dyn Fn(&str) -> Option<og_api::wire::TerrainGround>,
) -> Result<TerrainDoc, String> {
    use crate::cook::source_schemas::procedural::terrain::TerrainSource;
    let generate = (input.generate).map(|d| og_generation::terrain_styled(d.0, form));
    let mut heightmap = None;
    let mut heightfield = None;
    let mut cut = None;
    let height = match input.source {
        Some(TerrainSource::Image { source, height }) => {
            let exr = source.to_ascii_lowercase().ends_with(".exr");
            heightmap = Some(source);
            height.unwrap_or(if exr { [0.0, 1.0] } else { [0.0, 100.0] })
        }
        Some(TerrainSource::Heightfield { field, holes }) => {
            field.validate()?;
            if let Some(h) = &holes {
                if input.holes.is_some() {
                    return Err(
                        "a heightfield source's holes and the holes image are exclusive: give one"
                            .into(),
                    );
                }
                if h.len() as u64 != u64::from(field.columns - 1) * u64::from(field.rows - 1) {
                    return Err(format!(
                        "source.holes holds {} cells; a {} × {} heightfield has (columns - 1) × (rows - 1) = {}",
                        h.len(),
                        field.columns,
                        field.rows,
                        (field.columns - 1) * (field.rows - 1)
                    ));
                }
            }
            cut = holes;
            heightfield = Some(field);
            [0.0, 1.0]
        }
        None => [0.0, 1.0],
    };
    let sourced = heightmap.is_some() || heightfield.is_some();
    match &generate {
        None if !sourced => return Err("a terrain needs generate, source or both".into()),
        None if input.preserve.is_some() => {
            return Err("preserve weights are the preserve stage's; give generate".into());
        }
        Some(_) if input.size.is_some() => {
            return Err(
                "a generated terrain's size is generate.size; do not also give size".into(),
            );
        }
        Some(d) if d.noise.is_some() && sourced => {
            return Err("generate.noise and source are both sources; give one".into());
        }
        Some(d) if d.noise.is_none() && !sourced => {
            return Err("generate has no noise; give its source heights as source".into());
        }
        Some(d) => {
            if let Some(f) = &heightfield
                && [f.columns, f.rows] != [d.columns, d.rows]
            {
                return Err(format!(
                    "the source heightfield is {} × {}: generate.columns × rows is {} × {}",
                    f.columns, f.rows, d.columns, d.rows
                ));
            }
            // Range and ordering checks without the samples, so a bad
            // stage fails before any image is read.
            let probe = d.noise.is_none().then(|| {
                vec![0.0f32; d.columns.clamp(2, 4097) as usize * d.rows.clamp(2, 4097) as usize]
            });
            let recipe = og_generation::terrain_recipe(d, probe, None)?;
            if og_generation::terrain_tiled(d, recipe)?.is_some() && cut.is_some() {
                return Err(
                    "a tiled terrain (generate.detail) cuts holes with the holes image, not source.holes"
                        .into(),
                );
            }
        }
        None => {}
    }
    let preserve = input.preserve.map(|r| r.id);
    if preserve.is_some()
        && !generate
            .iter()
            .flat_map(|d| &d.stages)
            .any(|s| matches!(s, og_api::wire::TerrainStage::Preserve(_)))
    {
        return Err("preserve weights are given but no stage is a preserve stage".into());
    }
    let material_layers: Vec<u32> = generate
        .iter()
        .flat_map(|d| &d.stages)
        .filter_map(|s| match s {
            og_api::wire::TerrainStage::Materials(m) => Some(&m.rules),
            _ => None,
        })
        .flatten()
        .map(|r| r.layer)
        .collect();
    let painted = !material_layers.is_empty();
    let mut layers = Vec::new();
    for v in input.layers.unwrap_or_default() {
        let mut layer = og_render_data::TerrainLayer::default();
        if let Some(color) = v.color {
            layer.color = color.into();
        }
        if let Some(color) = v.macro_color {
            layer.macro_color = color.into();
        }
        macro_rules! set { ($($key:ident),+) => { $(if let Some(value) = v.$key { layer.$key = value; })+ }; }
        set!(
            roughness,
            tile,
            triplanar,
            normal_strength,
            slope,
            slope_fade,
            altitude,
            altitude_fade,
            anti_tiling,
            height_contrast,
            cover,
            macro_tint,
            macro_relief,
            displacement,
            cell_variation,
            surface_only,
            detail,
            detail_strength,
            surface_tag
        );
        layer.bedding = v.bedding;
        let of_albedo = || ground_of(&v.albedo.as_ref()?.id);
        // Dry sand is rippled.
        let sand = of_albedo() == Some(og_api::wire::TerrainGround::Sand);
        layer.directed = v.directed.unwrap_or(sand);
        let ground = v.ground.map(|g| g.0).or_else(of_albedo);
        let soft = v.soft.map(|s| s.0).unwrap_or_default();
        (layer.soft, layer.pressed) = og_generation::soft_ground(ground, &soft);
        layers.push((v.albedo.map(|r| r.id), v.normal.map(|r| r.id), layer));
    }
    let control = input.control.unwrap_or_default();
    if control.len() > layers.len().div_ceil(4).max(1) {
        return Err("control takes at most one map per four layers".into());
    }
    if painted && !control.is_empty() {
        return Err("a materials stage writes control; do not also name control images".into());
    }
    if material_layers.iter().any(|&l| l as usize >= layers.len()) {
        return Err("a material rule's layer must name an existing terrain layer".into());
    }
    let tile = input
        .tile
        .unwrap_or_else(|| default_tile(generate.as_ref()));
    let (lod_spacing, lod_ring) = input.lod.map_or((0.0, 0), |l| {
        (l.spacing.unwrap_or(0.0), l.ring.unwrap_or(0))
    });
    if let Some(layer) = generate
        .iter()
        .flat_map(|d| &d.stages)
        .filter_map(|s| match s {
            og_api::wire::TerrainStage::Edit(e) => Some(&e.edits),
            _ => None,
        })
        .flatten()
        .find_map(|e| match e {
            og_api::wire::TerrainEditOp::Paint(p) => Some(p.layer),
            _ => None,
        })
        .filter(|&l| l as usize >= layers.len().max(1))
    {
        return Err(format!(
            "an edit paints layer {layer}: name an existing terrain material layer"
        ));
    }
    Ok(TerrainDoc {
        heightmap,
        heightfield,
        height,
        generate,
        preserve,
        size: input.size,
        tile,
        height_blend: input
            .height_blend
            .unwrap_or(og_render_data::terrain::DEFAULT_HEIGHT_BLEND),
        tracks: {
            let t = input.tracks.map(|t| t.0).unwrap_or_default();
            og_render_data::TrackLook {
                bright: t.bright,
                smooth: t.smooth,
                depth: t.depth,
                loose: t.loose,
                ragged: t.ragged,
                wet: t.wet,
            }
        },
        cast_shadows: input.cast_shadows.unwrap_or(true),
        collision: input.collision.unwrap_or(true),
        control,
        holes: input.holes,
        cut: cut.filter(|h: &Vec<u8>| h.iter().any(|&v| v != 0)),
        lod_spacing,
        lod_ring,
        layers,
    })
}

/// The render tile when the file names none: [`og_render_data::TERRAIN_TILE`]
/// quads, doubled until a tiled world's layout holds its pyramid.
fn default_tile(generate: Option<&og_api::wire::TerrainDesc>) -> u32 {
    let mut tile = og_render_data::TERRAIN_TILE;
    let Some(d) = generate else { return tile };
    let Some(t) = &d.detail else { return tile };
    let (columns, rows) = (
        t.tiles_x * (t.samples.max(2) - 1) + 1,
        t.tiles_z * (t.samples.max(2) - 1) + 1,
    );
    let size = glam::Vec2::new(d.size.x, d.size.y);
    while tile < 1024
        && og_render_data::TerrainLayout::new(size, columns, rows, tile, None).is_err()
    {
        tile *= 2;
    }
    tile
}

/// A terrain's samples, read from its heightmap (and control map) or made
/// by its generator.
#[derive(Clone)]
pub(crate) struct Field {
    pub columns: u32,
    pub rows: u32,
    /// Metres above the origin (what the runtime's terrain draws, before
    /// quantisation): a heightmap's `min + v · (max - min)`.
    pub heights: Vec<f32>,
    pub control: Option<og_render_data::TerrainControl>,
    /// Its cells cut out (`og_render_data::TerrainData::holes`; `None`: none).
    pub holes: Option<Vec<u8>>,
    /// Its extent: `size`, or a metre per sample.
    pub size: [f32; 2],
    pub exr: bool,
    /// Made by `generate`: its sea level and its rivers' length in metres.
    pub generated: Option<(Option<f32>, f32)>,
    /// What its roads and plots stages laid, in its own frame: an asset
    /// that names the terrain by content ref reads it as
    /// `terrain::get(s, id)?.surface()?.settled` (the cooked surface, so its
    /// edits never regenerate the terrain).
    pub settled: Option<og_api::wire::TerrainSettlement>,
    /// Where its roads bend tighter than their `cost.radius`, for want of
    /// room: x, z and the radius there.
    pub tight: Vec<[f32; 3]>,
    /// Its cliffs stages that built nothing
    /// ([`og_worldgen::terrain::Generated::faceless`]).
    pub faceless: Vec<[u32; 3]>,
    /// Its caves' spots, about its centre: which cave, the
    /// [`og_worldgen::caves::Kind`], x, y, z and yaw.
    pub spots: Vec<[f32; 6]>,
    /// Its water stage's rivers and lakes, about the terrain's centre.
    pub water: Option<Water>,
    /// Its cliffs stages' faces, about the terrain's centre.
    pub cliffs: Cliffs,
    /// Its generator's fields at each sample: metres to water, metres of
    /// scree, and the cliffs' talus aprons (0 to 1); each with its stage.
    pub shore: Option<Vec<f32>>,
    pub scree: Option<Vec<f32>>,
    pub aprons: Option<Vec<f32>>,
    /// True when generated as a tiled terrain (`generate.tiles`).
    pub tiled: bool,
}

/// How far a foundation's top stands over its plot's cut (m): a step's
/// rise at the least, so the plinth's top never lies in the cut's plane.
const FOUNDATION_RISE: f32 = 0.15;
/// How far its sides reach below the plot's lowest ground (m), a skirt
/// under the bank the lattice's triangles can lie below between samples.
const FOUNDATION_SINK: f32 = 0.6;

/// Each slope plot's foundation (a plots stage with `level` off and a
/// `foundation` layer): a plinth over its footprint, its top
/// [`FOUNDATION_RISE`] over the plot's cut and its sides down to
/// [`FOUNDATION_SINK`] below its lowest ground, drawn with the terrain as
/// a stamp and collided with its height field, like a cliff's face. Flat
/// faces, wound so each triangle's normal is its face's; the faces' uvs
/// are metres along the footprint and up; in the lattice's frame, as the
/// cliffs' faces (the plots stand about the terrain's centre).
fn foundations(
    d: &og_api::wire::TerrainDesc,
    plots: &[og_worldgen::terrain::Plot],
) -> Result<Vec<og_worldgen::cliffs::CliffMesh>, String> {
    let layer = d.stages.iter().find_map(|s| match s {
        og_api::wire::TerrainStage::Plots(p) if !p.level => p.foundation,
        _ => None,
    });
    let Some(layer) = layer else {
        return Ok(Vec::new());
    };
    if layer as usize >= og_render_data::MAX_TERRAIN_LAYERS {
        return Err(format!(
            "plots: foundation is a layer, 0 to 15; got {layer}"
        ));
    }
    let mut out = Vec::new();
    for plot in plots {
        let q = plot
            .footprint
            .map(|p| [p[0] + 0.5 * d.size.x, p[1] + 0.5 * d.size.y]);
        let (top, bottom) = (plot.height + FOUNDATION_RISE, plot.low - FOUNDATION_SINK);
        let mut m = og_worldgen::cliffs::CliffMesh {
            layer: Some(layer),
            bed: 0.6,
            ..Default::default()
        };
        let mut quad = |corners: [[f32; 3]; 4], normal: [f32; 3], uvs: [[f32; 2]; 4]| {
            let base = m.positions.len() as u32;
            m.positions.extend(corners);
            m.normals.extend([normal; 4]);
            m.uvs.extend(uvs);
            m.indices
                .extend([base, base + 2, base + 1, base, base + 3, base + 2]);
        };
        // The top: the footprint's order has the plane's normal down, so
        // its triangles run against it.
        quad(
            q.map(|p| [p[0], top, p[1]]),
            [0.0, 1.0, 0.0],
            q.map(|p| [p[0], p[1]]),
        );
        let mut along = 0.0;
        for i in 0..4 {
            let (a, b) = (q[i], q[(i + 1) % 4]);
            let (ex, ez) = (b[0] - a[0], b[1] - a[1]);
            let len = (ex * ex + ez * ez).sqrt().max(1e-6);
            // Outward of a positive-area footprint, its inside on the left.
            let normal = [ez / len, 0.0, -ex / len];
            // a below, b below, b above, a above: turned outward.
            quad(
                [
                    [a[0], bottom, a[1]],
                    [b[0], bottom, b[1]],
                    [b[0], top, b[1]],
                    [a[0], top, a[1]],
                ],
                normal,
                [
                    [along, bottom],
                    [along + len, bottom],
                    [along + len, top],
                    [along, top],
                ],
            );
            along += len;
        }
        out.push(m);
    }
    Ok(out)
}

/// A surface section's `f32` samples, when it has them.
fn samples(blob: &og_blob::Blob, name: &str) -> Option<Vec<f32>> {
    let b = blob.raw_opt(name)?;
    Some(
        b.as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect(),
    )
}

/// A terrain's ground ([`og_worldgen::ground::Ground`]), read in the
/// terrain's own metres about its centre.
pub(crate) struct Relief {
    lattice: og_worldgen::Lattice,
    heights: og_worldgen::Field<f32>,
    half: [f64; 2],
    holes: Option<Vec<u8>>,
}

impl Relief {
    pub(crate) fn of(field: &Field) -> Relief {
        let spacing = [
            f64::from(field.size[0]) / f64::from(field.columns.max(2) - 1),
            f64::from(field.size[1]) / f64::from(field.rows.max(2) - 1),
        ];
        Relief {
            lattice: og_worldgen::Lattice { spacing },
            heights: og_worldgen::Field {
                region: og_worldgen::Region {
                    start: [0, 0],
                    size: [field.columns, field.rows],
                    halo: 0,
                },
                data: field.heights.clone(),
            },
            half: field.size.map(|v| f64::from(v) * 0.5),
            holes: field.holes.clone(),
        }
    }

    /// Metres between its samples.
    pub(crate) fn spacing(&self) -> f64 {
        self.lattice.spacing[0]
    }

    fn ground(&self, p: DVec2) -> og_worldgen::ground::At {
        og_worldgen::ground::Ground::new(&self.lattice, &self.heights)
            .clamped(p.x + self.half[0], p.y + self.half[1])
    }

    /// Whether `(x, z)` lies on the terrain.
    pub(crate) fn inside(&self, p: DVec2) -> bool {
        og_worldgen::ground::Ground::new(&self.lattice, &self.heights)
            .at(p.x + self.half[0], p.y + self.half[1])
            .is_some()
    }

    /// The ground at `(x, z)`; `None` off the terrain or over a hole.
    pub(crate) fn on(&self, p: DVec2) -> Option<og_worldgen::ground::At> {
        let g = og_worldgen::ground::Ground {
            holes: self.holes.as_deref(),
            ..og_worldgen::ground::Ground::new(&self.lattice, &self.heights)
        };
        let (x, z) = (p.x + self.half[0], p.y + self.half[1]);
        if g.hole(x, z) {
            return None;
        }
        g.at(x, z)
    }

    /// The ground's unit normal at `(x, z)`.
    pub(crate) fn normal(&self, p: DVec2) -> DVec3 {
        DVec3::from_array(self.ground(p).normal().map(f64::from))
    }

    /// The ground's height at `(x, z)`: what the district drapes stands on
    /// the ground the terrain draws.
    pub(crate) fn at(&self, p: DVec2) -> f64 {
        f64::from(self.ground(p).height)
    }
}

/// Cliff faces past this many bytes are warned of: far more than any view
/// shows, and more than the rest of a terrain together.
const CLIFFS_HEAVY: usize = 128_000_000;

/// What makes a terrain's rock faces lighter, as the cook's warning and
/// `og preview terrain` both say it.
pub const FEWER_CLIFFS: &str = "a lower `fracture` and a larger `bed` and `joint` in the `cliffs` stage make fewer, and its `mask` leaves out the cliffs no camera comes near";

/// A generated terrain's cliff faces as the terrain blob holds them: the
/// faces, and their meshopt vertex and index streams end to end.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Cliffs {
    pub faces: Vec<format::TerrainCliffRow>,
    pub vertices: Vec<u8>,
    pub indices: Vec<u8>,
}

impl Cliffs {
    /// The cliffs stages' faces, moved from the lattice's frame (sample 0
    /// at 0) to the terrain's, centred on its entity.
    fn of(
        d: &og_api::wire::TerrainDesc,
        faces: &[og_worldgen::cliffs::CliffMesh],
    ) -> Result<Cliffs, String> {
        let mut out = Cliffs::default();
        let size = [d.size.x, d.size.y];
        for m in faces {
            let aging = og_generation::aging(d, m);
            let [fade, stain, moss] = aging.as_ref().map_or([[0.0; 3]; 3], |a| {
                [&a.fade, &a.stain, &a.moss].map(|c| [c.r, c.g, c.b])
            });
            let rows: Vec<_> = (0..m.positions.len())
                .map(|k| {
                    let [x, y, z] = og_bundle::runtime::terrain_local(size, m.positions[k]);
                    let [u, v] = m.uvs[k];
                    format::TerrainCliffVertexRow {
                        x,
                        y,
                        z,
                        normal: bytemuck::cast(model::oct_encode(m.normals[k].into())),
                        u,
                        v,
                        aged: m.aged.get(k).map_or(0, |a| u32::from_le_bytes(*a)),
                        tint: (m.tint.get(k))
                            .map_or(0, |&[r, g, b]| u32::from_le_bytes([r, g, b, 1])),
                    }
                })
                .collect();
            // Triangles near one another, and the vertices in the order they
            // first use them, are what the codecs make small.
            let mut indices = meshopt::optimize_vertex_cache(&m.indices, rows.len());
            let rows = meshopt::optimize_vertex_fetch(&mut indices, &rows);
            let vertices = model::encode_vertices(
                bytemuck::cast_slice(&rows),
                rows.len(),
                size_of::<format::TerrainCliffVertexRow>(),
            )?;
            let encoded = meshopt::encode_index_buffer(&indices, rows.len())
                .map_err(|e| format!("meshopt: {e}"))?;
            out.faces.push(format::TerrainCliffRow {
                vertex_offset: out.vertices.len() as u32,
                vertex_size: vertices.len() as u32,
                vertex_count: rows.len() as u32,
                index_offset: out.indices.len() as u32,
                index_size: encoded.len() as u32,
                index_count: indices.len() as u32,
                layer: m.layer.unwrap_or(u32::MAX),
                bed: m.bed,
                rise: m.rise,
                patch: aging.as_ref().map_or(0.0, |a| a.patch),
                patchiness: aging.as_ref().map_or(0.0, |a| a.patchiness),
                fade_r: fade[0],
                fade_g: fade[1],
                fade_b: fade[2],
                stain_r: stain[0],
                stain_g: stain[1],
                stain_b: stain[2],
                moss_r: moss[0],
                moss_g: moss[1],
                moss_b: moss[2],
            });
            out.vertices.extend(vertices);
            out.indices.extend(encoded);
        }
        Ok(out)
    }

    /// Every face's triangles, about the terrain's centre: what stands on the
    /// field as a solid.
    pub(crate) fn solid(&self) -> Result<Vec<[glam::Vec3; 3]>, String> {
        let mut out = Vec::with_capacity(self.triangles());
        for f in &self.faces {
            let (v, i) = og_bundle::runtime::cliff_mesh(f, &self.vertices, &self.indices)?;
            let at = |k: u32| glam::Vec3::new(v[k as usize].x, v[k as usize].y, v[k as usize].z);
            out.extend(i.as_chunks::<3>().0.iter().map(|t| t.map(at)));
        }
        Ok(out)
    }

    /// The triangles of every face.
    pub(crate) fn triangles(&self) -> usize {
        self.faces.iter().map(|f| f.index_count as usize / 3).sum()
    }

    fn write(&self, blob: &mut BlobWriter) {
        blob.table(
            "cliffs",
            &self.faces,
            format::row_hash::<format::TerrainCliffRow>(),
        )
        .raw("cliff_vertices", self.vertices.clone(), 16)
        .raw("cliff_indices", self.indices.clone(), 16);
    }

    /// The bytes [`Cliffs::write`] adds to the blob.
    pub(crate) fn bytes(&self) -> usize {
        size_of_val(self.faces.as_slice())
            + size_of_val(self.vertices.as_slice())
            + size_of_val(self.indices.as_slice())
    }

    fn read(blob: &og_blob::Blob) -> Option<Cliffs> {
        Some(Cliffs {
            faces: blob
                .table("cliffs", format::row_hash::<format::TerrainCliffRow>())
                .ok()?
                .into_owned(),
            vertices: blob.raw("cliff_vertices").ok()?.to_vec(),
            indices: blob.raw("cliff_indices").ok()?.to_vec(),
        })
    }
}

/// A generated terrain's rivers and lakes as the terrain blob holds them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Water {
    pub rivers: Vec<format::TerrainRiverRow>,
    pub lakes: Vec<format::TerrainLakeRow>,
    pub vertices: Vec<format::TerrainLakeVertexRow>,
    pub indices: Vec<u32>,
}

impl Water {
    /// The water stage's rivers and lakes, moved from the lattice's frame
    /// (sample 0 at 0) to the terrain's, centred on its entity.
    fn of(w: &og_worldgen::terrain::Waters, size: [f32; 2]) -> Water {
        let mut out = Water::default();
        for (k, line) in w.rivers.iter().enumerate() {
            for p in &line.stations {
                let [x, level, z] = og_bundle::runtime::terrain_local(size, [p.x, p.level, p.z]);
                out.rivers.push(format::TerrainRiverRow {
                    river: k as u32,
                    x,
                    z,
                    level,
                    width: p.width,
                    depth: p.depth,
                    speed: p.speed,
                    white: p.white,
                    flow: p.flow,
                });
            }
        }
        for (k, l) in w.lakes.iter().enumerate() {
            let (positions, indices) = w.lake_mesh(k);
            out.lakes.push(format::TerrainLakeRow {
                level: l.level,
                area: l.area,
                depth: l.depth,
                vertex_start: out.vertices.len() as u32,
                vertex_count: positions.len() as u32,
                index_start: out.indices.len() as u32,
                index_count: indices.len() as u32,
            });
            out.vertices.extend(positions.into_iter().map(|p| {
                let [x, y, z] = og_bundle::runtime::terrain_local(size, p);
                format::TerrainLakeVertexRow { x, y, z }
            }));
            out.indices.extend(indices);
        }
        out
    }

    /// The river count.
    pub fn river_count(&self) -> u32 {
        self.rivers.last().map_or(0, |r| r.river + 1)
    }

    fn write(&self, blob: &mut BlobWriter) {
        blob.table(
            "rivers",
            &self.rivers,
            format::row_hash::<format::TerrainRiverRow>(),
        )
        .table(
            "lakes",
            &self.lakes,
            format::row_hash::<format::TerrainLakeRow>(),
        )
        .table(
            "lake_vertices",
            &self.vertices,
            format::row_hash::<format::TerrainLakeVertexRow>(),
        )
        .raw(
            "lake_indices",
            self.indices
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect::<Vec<u8>>(),
            16,
        );
    }

    fn read(blob: &og_blob::Blob) -> Option<Water> {
        Some(Water {
            rivers: blob
                .table("rivers", format::row_hash::<format::TerrainRiverRow>())
                .ok()?
                .into_owned(),
            lakes: blob
                .table("lakes", format::row_hash::<format::TerrainLakeRow>())
                .ok()?
                .into_owned(),
            vertices: blob
                .table(
                    "lake_vertices",
                    format::row_hash::<format::TerrainLakeVertexRow>(),
                )
                .ok()?
                .into_owned(),
            indices: blob
                .raw("lake_indices")
                .ok()?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect(),
        })
    }
}

impl Field {
    /// The surface cooked at `path` when its stamp is `hash`.
    fn read(path: &std::path::Path, hash: u64) -> Option<Field> {
        let bytes = std::fs::read(path).ok()?;
        let expect = og_blob::Expect {
            type_hash: SURFACE_TYPE_HASH,
            stamp: Some(hash),
        };
        let blob = og_blob::Blob::open(&bytes, "terrain surface", &expect).ok()?;
        let mut r = og_core::bytes::ByteReader::new(blob.raw("meta").ok()?, "terrain surface");
        let mut meta = || -> og_core::Result<_> {
            let (columns, rows) = (r.u32()?, r.u32()?);
            let size = [r.f32()?, r.f32()?];
            let exr = r.bool()?;
            let generated = if r.bool()? {
                let sea = if r.bool()? { Some(r.f32()?) } else { None };
                Some((sea, r.f32()?))
            } else {
                None
            };
            let control = if r.bool()? {
                Some((r.u32()?, r.u32()?, r.bool()?))
            } else {
                None
            };
            let water = r.bool()?;
            let tiled = r.bool()?;
            r.finish()?;
            Ok((columns, rows, size, exr, generated, control, water, tiled))
        };
        let (columns, rows, size, exr, generated, control, water, tiled) = meta().ok()?;
        let water = match water {
            true => Some(Water::read(&blob)?),
            false => None,
        };
        let heights: Vec<f32> = blob
            .raw("heights")
            .ok()?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|b| f32::from_le_bytes(*b))
            .collect();
        if heights.len() != columns as usize * rows as usize {
            return None;
        }
        Some(Field {
            columns,
            rows,
            heights,
            control: match control {
                Some((width, height, tracks)) => Some(og_render_data::TerrainControl {
                    width,
                    height,
                    rgba: blob.raw("control").ok()?.into(),
                    tracks,
                }),
                None => None,
            },
            holes: blob.raw_opt("holes").map(<[u8]>::to_vec),
            settled: match blob.raw_opt("settled") {
                Some(b) => Some(og_api::wire::decode(Some(b), "settled").ok()?),
                None => None,
            },
            faceless: (blob.raw_opt("faceless").unwrap_or_default())
                .as_chunks::<12>()
                .0
                .iter()
                .map(|b| {
                    [0, 4, 8].map(|k| u32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]))
                })
                .collect(),
            spots: (blob.raw_opt("spots").unwrap_or_default())
                .as_chunks::<24>()
                .0
                .iter()
                .map(|b| {
                    std::array::from_fn(|k| f32::from_le_bytes([0, 1, 2, 3].map(|i| b[4 * k + i])))
                })
                .collect(),
            tight: (blob.raw_opt("tight").unwrap_or_default())
                .as_chunks::<12>()
                .0
                .iter()
                .map(|b| {
                    [0, 4, 8].map(|k| f32::from_le_bytes([b[k], b[k + 1], b[k + 2], b[k + 3]]))
                })
                .collect(),
            size,
            exr,
            generated,
            water,
            cliffs: Cliffs::read(&blob)?,
            shore: samples(&blob, "shore"),
            scree: samples(&blob, "scree"),
            aprons: samples(&blob, "aprons"),
            tiled,
        })
    }

    /// Writes the surface to `path` stamped `hash`, replacing it whole.
    fn write(&self, path: &std::path::Path, hash: u64) -> std::io::Result<()> {
        let mut meta = Vec::new();
        let mut w = og_core::bytes::ByteWriter::new(&mut meta);
        w.u32(self.columns);
        w.u32(self.rows);
        w.f32(self.size[0]);
        w.f32(self.size[1]);
        w.bool(self.exr);
        w.bool(self.generated.is_some());
        if let Some((sea, rivers)) = self.generated {
            w.bool(sea.is_some());
            if let Some(sea) = sea {
                w.f32(sea);
            }
            w.f32(rivers);
        }
        w.bool(self.control.is_some());
        if let Some(c) = &self.control {
            w.u32(c.width);
            w.u32(c.height);
            w.bool(c.tracks);
        }
        w.bool(self.water.is_some());
        w.bool(self.tiled);
        let mut blob = BlobWriter::new(SURFACE_TYPE_HASH, hash);
        blob.raw("meta", meta, 16).raw(
            "heights",
            self.heights
                .iter()
                .flat_map(|h| h.to_le_bytes())
                .collect::<Vec<u8>>(),
            16,
        );
        if let Some(c) = &self.control {
            blob.raw("control", c.rgba.to_vec(), 16);
        }
        if let Some(h) = &self.holes {
            blob.raw("holes", h.clone(), 16);
        }
        if let Some(t) = &self.settled {
            blob.raw("settled", og_api::wire::encode_value(t), 16);
        }
        if !self.tight.is_empty() {
            let bytes = self.tight.iter().flatten().flat_map(|v| v.to_le_bytes());
            blob.raw("tight", bytes.collect::<Vec<u8>>(), 16);
        }
        if !self.faceless.is_empty() {
            let bytes = self.faceless.iter().flatten().flat_map(|v| v.to_le_bytes());
            blob.raw("faceless", bytes.collect::<Vec<u8>>(), 16);
        }
        if !self.spots.is_empty() {
            let bytes = self.spots.iter().flatten().flat_map(|v| v.to_le_bytes());
            blob.raw("spots", bytes.collect::<Vec<u8>>(), 16);
        }
        if let Some(w) = &self.water {
            w.write(&mut blob);
        }
        self.cliffs.write(&mut blob);
        for (name, f) in [
            ("shore", &self.shore),
            ("scree", &self.scree),
            ("aprons", &self.aprons),
        ] {
            if let Some(f) = f {
                let bytes: Vec<u8> = f.iter().flat_map(|v| v.to_le_bytes()).collect();
                blob.raw(name, bytes, 16);
            }
        }
        let dir = path.parent().expect("under SURFACE_DIR");
        std::fs::create_dir_all(dir)?;
        let tmp = path.with_extension(format!("{}.tmp", std::process::id()));
        std::fs::write(&tmp, blob.finish())?;
        std::fs::rename(&tmp, path)
    }
}

/// Reads (or makes) a terrain file's samples, districts' `streets` laid
/// into its ground as steps before its materials; `stage` as
/// [`Prepared::staged`].
pub(crate) fn field(
    doc: &TerrainDoc,
    inputs: &std::collections::BTreeMap<String, Vec<u8>>,
    fields: &super::field::Fields,
    streets: &[super::district::terrain::DistrictStreets],
    store: &mut dyn og_worldgen::graph::Store,
    stage: &mut dyn FnMut(&str, &[f32]),
) -> Result<Field, String> {
    // The control maps, one page each, all of the first's size.
    let control = || -> Result<Option<og_render_data::TerrainControl>, String> {
        let mut out: Option<(u32, u32, Vec<u8>)> = None;
        for c in &doc.control {
            let img = super::texture::decode(&inputs[c]).map_err(|e| format!("{c}: {e}"))?;
            match &mut out {
                None => out = Some((img.width, img.height, img.rgba)),
                Some((w, h, rgba)) => {
                    if (img.width, img.height) != (*w, *h) {
                        return Err(format!(
                            "{c} is {} × {}: every control map of a terrain is the first's size, {w} × {h}",
                            img.width, img.height
                        ));
                    }
                    rgba.extend_from_slice(&img.rgba);
                }
            }
        }
        Ok(
            out.map(|(width, height, rgba)| og_render_data::TerrainControl {
                width,
                height,
                rgba: rgba.into(),
                tracks: false,
            }),
        )
    };
    // Each cell a hole where the map is black or transparent at its centre.
    let holes = |columns: u32, rows: u32| -> Result<Option<Vec<u8>>, String> {
        if let Some(cut) = &doc.cut {
            return Ok(Some(cut.iter().map(|&v| u8::from(v != 0)).collect()));
        }
        let Some(h) = &doc.holes else {
            return Ok(None);
        };
        let img = super::texture::decode(&inputs[h]).map_err(|e| format!("{h}: {e}"))?;
        let (cx, cz) = (columns - 1, rows - 1);
        let mut out = vec![0u8; (cx * cz) as usize];
        for r in 0..cz {
            let y = ((r as f32 + 0.5) / cz as f32 * img.height as f32) as u32;
            for c in 0..cx {
                let x = ((c as f32 + 0.5) / cx as f32 * img.width as f32) as u32;
                let at = ((y.min(img.height - 1) * img.width + x.min(img.width - 1)) * 4) as usize;
                let p = &img.rgba[at..at + 4];
                let black = p[0].max(p[1]).max(p[2]) < 128;
                out[(r * cx + c) as usize] = u8::from(black || p[3] < 128);
            }
        }
        Ok(out.contains(&1).then_some(out))
    };
    let size_of = |columns: u32, rows: u32| {
        doc.size
            .unwrap_or([(columns - 1) as f32, (rows - 1) as f32])
    };
    let base = if let Some(field) = &doc.heightfield {
        Some(Heightmap {
            columns: field.columns,
            rows: field.rows,
            values: field.heights.clone(),
            exr: true,
        })
    } else if let Some(name) = &doc.heightmap {
        let mut map = decode_heightmap(name, &inputs[name])?;
        let [lo, hi] = doc.height;
        for h in &mut map.values {
            *h = lo + *h * (hi - lo);
        }
        Some(map)
    } else {
        None
    };
    if let Some(d) = &doc.generate {
        let heights = match base {
            Some(map) => {
                if [map.columns, map.rows] != [d.columns, d.rows] {
                    return Err(format!(
                        "the source is {} × {} samples: generate.columns × rows is {} × {}",
                        map.columns, map.rows, d.columns, d.rows
                    ));
                }
                Some(map.values)
            }
            None => None,
        };
        let preserve = match &doc.preserve {
            Some(rel) => {
                let data = &super::field::get(fields, rel)?.data;
                if data.dimensions != [d.columns, d.rows, 1] || data.channels != 1 {
                    return Err("preserve field must match terrain columns × rows × 1, one channel; no resampling".into());
                }
                Some(data.values.clone())
            }
            None => None,
        };
        let mut recipe = og_generation::terrain_recipe(d, heights, preserve)?;
        // District streets go in where a recipe's own corridors stand: before
        // the geology built on the ground they leave, and the materials.
        let at = recipe
            .steps
            .iter()
            .position(|s| {
                use og_worldgen::terrain::Step;
                matches!(
                    s,
                    Step::Cliffs(..)
                        | Step::Slopes(_)
                        | Step::Volumes(_)
                        | Step::Caves(_)
                        | Step::Materials(_)
                )
            })
            .unwrap_or(recipe.steps.len());
        recipe
            .steps
            .splice(at..at, streets.iter().map(|s| s.step()));
        let tiled = og_generation::terrain_tiled(d, recipe.clone())?;
        // An untiled recipe's edits start from the source's holes, and from
        // its control images when they are a page per four layers of the
        // samples; a tiled world cuts with its holes image.
        let images = control()?;
        if tiled.is_none() {
            recipe.holes = holes(d.columns, d.rows)?.map(Into::into);
            let paints = d.stages.iter().any(|s| match s {
                og_api::wire::TerrainStage::Edit(e) => {
                    (e.edits.iter()).any(|o| matches!(o, og_api::wire::TerrainEditOp::Paint(_)))
                }
                og_api::wire::TerrainStage::Dunes(u) => u.layer.is_some(),
                og_api::wire::TerrainStage::Beach(b) => b.layer.is_some(),
                _ => false,
            });
            match &images {
                Some(c) if [c.width, c.height] == [d.columns, d.rows] => {
                    recipe.control = Some(c.rgba.clone());
                }
                Some(c) if paints => {
                    return Err(format!(
                        "a stage paints over control images of {} × {}: they need the terrain's {} × {} samples",
                        c.width, c.height, d.columns, d.rows
                    ));
                }
                _ => {}
            }
            recipe.check()?;
        }
        // A tiled world: its macro level, then each tile in parallel.
        let is_tiled = tiled.is_some();
        let (mut made, columns, rows) = match tiled {
            Some(t) => (t.run(store, stage)?, t.columns(), t.rows()),
            None => (recipe.run(store, stage)?, d.columns, d.rows),
        };
        let settled = (!(made.roads.is_empty() && made.sites.is_empty() && made.plots.is_empty()))
            .then(|| og_generation::settlement(d, &made));
        let size = [d.size.x, d.size.y];
        if made.heights.iter().any(|h| !h.is_finite()) {
            return Err("terrain processing produced non-finite heights; reduce the input magnitude or stage parameters".into());
        }
        let sills = og_generation::sills(
            d,
            made.water.as_ref(),
            columns,
            &made.found,
            &mut made.heights,
            None,
        )?;
        made.cliffs.extend(sills);
        made.cliffs.extend(foundations(d, &made.plots)?);
        og_generation::age_cliffs(d, &mut made.cliffs)?;
        og_generation::tint_cliffs(d, &mut made.cliffs)?;
        // The materials' pages, then empty ones up to the layers', then the
        // roads' wheel tracks.
        let laid: Vec<_> = (streets.iter())
            .filter(|_| !is_tiled)
            .map(|s| s.streets.clone())
            .collect();
        let tracks = og_generation::tracks(d, &made, &laid, [columns, rows])?;
        let control = match made.control {
            Some(mut rgba) => {
                let page = (columns * rows * 4) as usize;
                let pages = doc.layers.len().div_ceil(4).max(rgba.len() / page);
                rgba.resize(page * pages, 0);
                rgba.extend(tracks.iter().flatten());
                Some(og_render_data::TerrainControl {
                    width: columns,
                    height: rows,
                    rgba: rgba.into(),
                    tracks: tracks.is_some(),
                })
            }
            None => images,
        };
        return Ok(Field {
            columns,
            rows,
            heights: made.heights,
            control,
            holes: match made.holes {
                Some(h) => Some(h).filter(|h| h.iter().any(|&v| v != 0)),
                None => holes(columns, rows)?,
            },
            size,
            exr: false,
            generated: Some((d.sea, made.river_length)),
            settled,
            faceless: made.faceless,
            spots: (made.spots.iter().enumerate())
                .flat_map(|(cave, spots)| {
                    spots.iter().map(move |s| {
                        let (x, z) = (s.at.x - 0.5 * size[0], s.at.z - 0.5 * size[1]);
                        [cave as f32, s.kind as u32 as f32, x, s.at.y, z, s.yaw]
                    })
                })
                .collect(),
            tight: made.roads.iter().flat_map(|r| r.tight.clone()).collect(),
            water: made.water.as_ref().map(|w| Water::of(w, size)),
            cliffs: Cliffs::of(d, &made.cliffs)?,
            shore: made.shore,
            scree: made.scree,
            aprons: made.aprons,
            tiled: is_tiled,
        });
    }
    let map = base.expect("an ungenerated terrain has a source");
    stage("source", &map.values);
    let size = size_of(map.columns, map.rows);
    let mut control = control()?;
    let mut heights = map.values;
    if !streets.is_empty() {
        // Its streets run as a recipe over its samples, their paint laid
        // over its control maps.
        let given = control.as_ref().map(|c| [c.width, c.height]);
        let paints = streets.iter().any(|s| {
            s.streets
                .streets
                .iter()
                .any(|st| st.section.parts.iter().any(|p| p.layer.is_some()))
        });
        if paints && given.is_some_and(|g| g != [map.columns, map.rows]) {
            return Err(format!(
                "a district paints its streets over control maps of {} × {}: they need the terrain's {} × {} samples",
                given.unwrap()[0],
                given.unwrap()[1],
                map.columns,
                map.rows
            ));
        }
        let recipe = og_worldgen::terrain::Recipe {
            columns: map.columns,
            rows: map.rows,
            size,
            seed: 0,
            sea: None,
            source: og_worldgen::terrain::Source::Heights(heights.into()),
            control: control.as_ref().map(|c| c.rgba.clone()),
            holes: None,
            steps: streets.iter().map(|s| s.step()).collect(),
        };
        let made = recipe.run(store, stage)?;
        heights = made.heights;
        if let Some(rgba) = made.control {
            let page = (map.columns * map.rows * 4) as usize;
            let pages = doc.layers.len().div_ceil(4).max(rgba.len() / page);
            let mut rgba = rgba;
            rgba.resize(page * pages, 0);
            control = Some(og_render_data::TerrainControl {
                width: map.columns,
                height: map.rows,
                rgba: rgba.into(),
                tracks: false,
            });
        }
    }
    Ok(Field {
        columns: map.columns,
        rows: map.rows,
        heights,
        control,
        holes: holes(map.columns, map.rows)?,
        size,
        exr: map.exr,
        generated: None,
        settled: None,
        tight: Vec::new(),
        faceless: Vec::new(),
        spots: Vec::new(),
        water: None,
        cliffs: Cliffs::default(),
        shore: None,
        scree: None,
        aprons: None,
        tiled: false,
    })
}

pub(crate) fn cook_terrain(
    s: &Source,
    known: &dyn Fn(&str) -> bool,
    provided: &crate::cook::provided::Provided,
    stamp: u64,
) -> Result<(Vec<u8>, Vec<String>), CookError> {
    let prepared = get(s, &s.rel).map_err(CookError)?;
    let doc = &prepared.doc;
    let source = prepared.surface().map_err(CookError)?.clone();
    let (columns, rows, size) = (source.columns, source.rows, source.size);
    let (sea, river_length) = source.generated.unwrap_or((None, 0.0));
    // A 16-bit heightmap's samples are already steps of the declared
    // `height`: its tiles keep those steps, so terrains declared over one
    // range with equal edge samples meet exactly. An EXR's or a generated
    // field's heights are not steps of anything: they take the field's own.
    let declared = (doc.heightmap.is_some() && doc.generate.is_none() && !source.exr).then(|| {
        (
            doc.height[0].min(doc.height[1]),
            doc.height[0].max(doc.height[1]),
        )
    });
    // A layer's texture is the project's own, or one a bundle of
    // project.ts's cook.uses provides with the right type (packed
    // there, not here: the game opens that bundle before og.terrain.load).
    let mut missing = Vec::new();
    let mut wrong = Vec::new();
    let textures = doc.layers.iter().flat_map(|(a, n, _)| [a, n]).flatten();
    for t in textures {
        if known(crate::runtime::asset_id(t)) {
            continue;
        }
        match (
            provided.ty(t),
            provided.wrong_type(t, format::Texture::NAME),
        ) {
            (None, _) => missing.push(t.clone()),
            (Some(_), Some(why)) => wrong.push(why),
            (Some(_), None) => {}
        }
    }
    if !missing.is_empty() {
        return Err(CookError(format!(
            "the terrain names texture(s) not in project content or a bundle of project.ts cook.uses: {}",
            missing.join(", ")
        )));
    }
    if !wrong.is_empty() {
        return Err(CookError(format!(
            "the terrain names asset(s) of the wrong type: {}",
            wrong.join("; ")
        )));
    }

    let control = source.control;
    let (control_w, control_h) = control.as_ref().map_or((0, 0), |c| (c.width, c.height));
    let hole_cells = source
        .holes
        .as_ref()
        .map_or(0, |h| h.iter().filter(|c| **c != 0).count() as u32);
    let field = og_render_data::TerrainData {
        size: glam::Vec2::new(size[0], size[1]),
        columns,
        rows,
        heights: source.heights.into(),
        control,
        holes: source.holes.map(Into::into),
        halo: None,
        start: [0, 0],
    };
    field.check().map_err(CookError)?;
    let layout = field.layout(doc.tile).map_err(CookError)?;
    let (lo_all, hi_all) = field.range();
    // A district's streets can cut a heightmap below its declared range.
    let (step_lo, step_hi) = declared
        .map(|(lo, hi)| (lo.min(lo_all), hi.max(hi_all)))
        .unwrap_or((lo_all, hi_all));
    let span = (step_hi - step_lo).max(f32::MIN_POSITIVE);
    let pyramid = field
        .control
        .as_ref()
        .and_then(|c| og_render_data::ControlPyramid::new(&layout, c));
    let holes = field.hole_counts();
    let heights = field.height_pyramid(&layout);
    // Every tile of every level: its heights quantised over the steps'
    // range (with holes, followed by its hole mask),
    // its control texels, each zlib'd on its own.
    let mut tiles = Vec::new();
    let mut packed = Vec::new();
    let mut control_packed = Vec::new();
    for index in 0..layout.tile_count() {
        let (level, x, z) = layout.locate(index).expect("in the layout");
        let tile = field.tile_heights(&layout, index, &heights);
        let (mut lo, mut hi) = (f32::MAX, f32::MIN);
        let mut q = Vec::with_capacity(tile.len() * 2);
        for v in &tile {
            lo = lo.min(*v);
            hi = hi.max(*v);
            let n = (((v - step_lo) / span) * 65535.0)
                .round()
                .clamp(0.0, 65535.0) as u16;
            q.extend_from_slice(&n.to_le_bytes());
        }
        // Then its horizon (og-render's `HeightPyramid::horizon`), in the
        // same stream: a host that inflates the heights inflates it too.
        for w in field.horizon(&layout, index, &heights) {
            q.extend_from_slice(&w.to_le_bytes());
        }
        // With holes, then its hole mask, a byte per sample's cell: the
        // mask the renderer and physics read as it is.
        if let Some(h) = &holes {
            q.extend_from_slice(&h.tile_mask(&layout, index));
        }
        let z_heights = og_blob::lz4::compress(&q);
        let (control_offset, control_bytes) = match &pyramid {
            Some(p) => {
                let zc = og_blob::lz4::compress(&p.tile(&layout, index));
                let at = control_packed.len() as u32;
                control_packed.extend_from_slice(&zc);
                (at, zc.len() as u32)
            }
            None => (0, 0),
        };
        tiles.push(format::TerrainTileRow {
            index,
            level,
            x,
            z,
            min: lo,
            max: hi,
            offset: packed.len() as u32,
            bytes: z_heights.len() as u32,
            control_offset,
            control_bytes,
        });
        packed.extend_from_slice(&z_heights);
    }
    let mut strings = String::new();
    let mut put = |s: &Option<String>| -> (u32, u32) {
        match s {
            None => (format::NONE, 0),
            Some(s) => {
                let at = strings.len() as u32;
                let id = crate::runtime::asset_id(s);
                strings.push_str(id);
                (at, id.len() as u32)
            }
        }
    };
    let layers: Vec<format::TerrainLayerRow> = doc
        .layers
        .iter()
        .map(|(a, n, l)| {
            let (albedo_at, albedo_len) = put(a);
            let (normal_at, normal_len) = put(n);
            format::TerrainLayerRow {
                albedo_at,
                albedo_len,
                normal_at,
                normal_len,
                r: l.color.x,
                g: l.color.y,
                b: l.color.z,
                roughness: l.roughness,
                tile: l.tile,
                triplanar: u32::from(l.triplanar),
                normal_strength: l.normal_strength,
                slope_min: l.slope[0],
                slope_max: l.slope[1],
                slope_fade: l.slope_fade,
                altitude_min: l.altitude[0],
                altitude_max: l.altitude[1],
                altitude_fade: l.altitude_fade,
                anti_tiling: l.anti_tiling,
                directed: u32::from(l.directed),
                height_contrast: l.height_contrast,
                cover: l.cover,
                macro_tint: l.macro_tint,
                macro_r: l.macro_color.x,
                macro_g: l.macro_color.y,
                macro_b: l.macro_color.z,
                macro_relief: l.macro_relief,
                displacement: l.displacement,
                cell_variation: l.cell_variation,
                bedding: l.bedding.unwrap_or(-1.0),
                surface_only: u32::from(l.surface_only),
                detail: l.detail,
                detail_strength: l.detail_strength,
                surface_tag: l.surface_tag,
                soft_depth: l.soft.depth,
                soft_firmness: l.soft.firmness,
                soft_rim: l.soft.rim,
                soft_recovery: l.soft.recovery,
                soft_print: l.soft.print,
                soft_clods: l.soft.clods,
                soft_slope: l.soft.slope,
                soft_dust: l.soft.dust,
                soft_powder: u32::from(l.soft.powder),
                pressed_dark: l.pressed.dark,
                pressed_gloss: l.pressed.gloss,
            }
        })
        .collect();
    let water = source.water.unwrap_or_default();
    let meta = format::TerrainMeta {
        size_x: size[0],
        size_z: size[1],
        columns,
        rows,
        tile: layout.tile,
        control: layout.control,
        levels: layout.levels,
        height_min: lo_all,
        height_max: hi_all,
        steps_min: step_lo,
        steps_max: step_hi,
        layers: layers.len() as u32,
        control_width: control_w,
        control_height: control_h,
        height_blend: doc.height_blend,
        lod_spacing: doc.lod_spacing,
        lod_ring: doc.lod_ring,
        cast_shadows: u32::from(doc.cast_shadows),
        collision: u32::from(doc.collision),
        generated: u32::from(source.generated.is_some()),
        sea: u32::from(sea.is_some()),
        sea_level: sea.unwrap_or(0.0),
        river_length,
        holes: hole_cells,
        control_pages: layout.pages,
        tracks: u32::from(layout.tracks),
        track_bright: doc.tracks.bright,
        track_smooth: doc.tracks.smooth,
        track_depth: doc.tracks.depth,
        track_loose: doc.tracks.loose,
        track_ragged: doc.tracks.ragged,
        track_wet: doc.tracks.wet,
        rivers: water.river_count(),
        lakes: water.lakes.len() as u32,
    };
    let mut w = BlobWriter::new(format::Terrain::type_hash(), stamp);
    w.table("meta", &[meta], format::row_hash::<format::TerrainMeta>())
        .table(
            "tiles",
            &tiles,
            format::row_hash::<format::TerrainTileRow>(),
        )
        .table(
            "layers",
            &layers,
            format::row_hash::<format::TerrainLayerRow>(),
        )
        .raw("strings", strings.into_bytes(), 16)
        .raw("heights", packed, 16)
        .raw("control", control_packed, 16);
    water.write(&mut w);
    source.cliffs.write(&mut w);
    let mut notes = vec![format!(
        "terrain: {columns} × {rows} samples over {} × {} m, heights {lo_all:.2} to {hi_all:.2} m, {} tiles of {} quads in {} levels, {} layer(s){}",
        size[0],
        size[1],
        tiles.len(),
        layout.tile,
        layout.levels,
        layers.len(),
        if control_w > 0 {
            format!(
                ", control map {control_w} × {control_h} ({} page(s))",
                layout.pages
            )
        } else {
            String::new()
        }
    )];
    let rock = source.cliffs.bytes();
    if rock > CLIFFS_HEAVY {
        notes.push(format!(
            "warning: cliffs: {} rock faces, {} triangles, {} MB as cooked, which every player downloads and holds; {FEWER_CLIFFS}",
            source.cliffs.faces.len(),
            source.cliffs.triangles(),
            rock / 1_000_000,
        ));
    }
    if hole_cells > 0 {
        notes.push(format!("{hole_cells} cell(s) cut out as holes"));
    }
    if source.exr {
        notes.push("heights from an EXR's first channel".into());
    }
    if let Some(t) = doc.generate.as_ref().and_then(|g| g.detail.as_ref()) {
        notes.push(format!(
            "tiled: {} × {} tiles of {} samples over a {} × {} macro map",
            t.tiles_x,
            t.tiles_z,
            t.samples,
            doc.generate.as_ref().map_or(0, |g| g.columns),
            doc.generate.as_ref().map_or(0, |g| g.rows),
        ));
    }
    if let Some(g) = &doc.generate {
        notes.push(format!(
            "generated: seed {}, {} stage(s), {}{} river(s) over {} m, {} lake(s)",
            g.seed,
            g.stages.len(),
            sea.map_or(String::new(), |s| format!("sea at {s} m, ")),
            water.river_count(),
            river_length.round(),
            water.lakes.len()
        ));
    }
    if let Some(t) = &source.settled {
        notes.push(format!(
            "settled: {} site(s), {} road(s), {} plot(s)",
            t.sites.len(),
            t.roads.len(),
            t.plots.len()
        ));
    }
    let stages = doc
        .generate
        .iter()
        .flat_map(|g| g.stages.iter().enumerate());
    let cliffs: Vec<_> = stages
        .filter_map(|(at, s)| match s {
            og_api::wire::TerrainStage::Cliffs(c) => Some((at, c)),
            _ => None,
        })
        .collect();
    for &[stage, steep, own] in &source.faceless {
        let (at, c) = cliffs[stage as usize];
        notes.push(format!(
            "warning: cliffs: stages[{at}] made none: {steep} of the terrain's samples are {}° or steeper, {own} of them in its mask and not on an earlier stage's cliffs, and no stretch of those drops {} m (lower slope or height, move the mask, or drop the stage)",
            c.slope, c.height,
        ));
    }
    if !source.tight.is_empty() {
        let bends: Vec<String> = (source.tight.iter())
            .map(|[x, z, radius]| format!("{radius:.1} m at ({x:.1}, {z:.1})"))
            .collect();
        notes.push(format!(
            "warning: roads: {} bend(s) are tighter than cost.radius, for want of room or because a ford or bridge there stays: {} (move a point or site near one, lower cost.radius or raise cost.grade)",
            bends.len(),
            bends.join(", "),
        ));
    }
    Ok((w.finish(), notes))
}

pub(crate) static TERRAIN: KindDef = KindDef {
    name: "terrain",
    extensions: &[],
    by_content: true,
    streams: true,
    plan: plan_terrain,
};

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&TERRAIN];

fn plan_terrain<'a>(
    cx: &Cx<'a>,
    _: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let Cx {
        known, provided, ..
    } = *cx;
    let deps = terrain_dependencies(s, &|id| known.contains(id), provided);
    let st = stamp(&[Area::Terrain], &[b"terrain", &hash, deps.as_bytes()]);
    outs.push((
        s.rel.clone(),
        format::Terrain::NAME,
        st,
        Box::new(TerrainJob(s, provided)),
    ));
    // Its settlement, when its generation lays one: read from the same
    // surface, so it is stale exactly when the surface is.
    if let Ok(terrain) = get(s, &s.rel)
        && terrain.doc.generate.as_ref().is_some_and(semantics::lays)
    {
        outs.push((
            format::world_semantics_id(&s.rel),
            format::WorldSemantics::NAME,
            stamp(
                &[Area::Terrain],
                &[b"semantics", &terrain.hash.to_le_bytes()],
            ),
            Box::new(semantics::SemanticsJob(s)),
        ));
    }
}

/// A terrain's own blob, with what the used bundles provide.
struct TerrainJob<'a>(&'a Source, &'a crate::cook::provided::Provided);

impl Job for TerrainJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        cook_terrain(self.0, &|id| ex.known.contains(id), self.1, p.stamp)
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}

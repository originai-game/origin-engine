//! Typed terrain declarations share a checked surface with navigation/scatter.
//! Existing native kernels own noise, erosion, rivers, controls and edits.
//! The writer keeps independently compressed tile/LOD heights, horizons,
//! controls and holes.

use super::{
    CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, assets_root, stamp,
};
use crate::format::{self, Area, BlobKind};
use glam::{DVec2, DVec3};
use og_blob::BlobWriter;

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
    /// ([`super::terrain_stages::STAGE_DIR`]).
    stages: std::path::PathBuf,
}

/// Each terrain's last surface, `<dir>/<id>.ogb`, stamped with its
/// [`Prepared::hash`]: scatter, navigation and the terrain writer read it
/// back instead of regenerating the terrain (a 1025² eroded island took
/// 43 s for every scatter edit). Exact f32 samples, so a warm cook projects
/// onto the same heights as a cold one.
pub(crate) const SURFACE_DIR: &str = ".og/cook/terrain";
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
                let mut store = super::terrain_stages::DiskStore::new(self.stages.clone());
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
        let mut store = super::terrain_stages::DiskStore::new(self.stages.clone());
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
        stages: root.join(super::terrain_stages::STAGE_DIR).join(&s.rel),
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
    let img = image::load_from_memory(bytes).map_err(|e| format!("{name}: {e}"))?;
    let (columns, rows) = (img.width(), img.height());
    if columns < 2 || rows < 2 {
        return Err(format!(
            "{name} is {columns} × {rows}: a heightmap needs at least 2 × 2"
        ));
    }
    let values: Vec<f32> = if exr {
        img.to_rgb32f().into_raw().chunks(3).map(|p| p[0]).collect()
    } else {
        img.to_luma16()
            .into_raw()
            .into_iter()
            .map(|v| v as f32 / 65535.0)
            .collect()
    };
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
    pub cast_shadows: bool,
    pub collision: bool,
    pub lod_spacing: f32,
    pub lod_ring: u32,
    pub layers: Vec<(Option<String>, Option<String>, og_render_data::TerrainLayer)>,
}

pub(crate) fn declaration(
    input: crate::cook::source_schemas::procedural::terrain::TerrainInput,
) -> Result<TerrainDoc, String> {
    use crate::cook::source_schemas::procedural::terrain::TerrainSource;
    let generate = input.generate.map(|d| d.0);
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
            detail_strength
        );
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

/// The bedrock under a generated terrain's rivers' steps and falls, for
/// its water stage's `rock` layer: one line of keystones across each drop
/// of the course (in the lattice's frame, as the cliffs' faces).
///
/// A step-pool channel's steps are its keystones: boulders and bedrock
/// ribs wedged across the channel that the water spills over, some standing
/// proud of it (Chin 1989; Church & Zimmermann 2007). Each riser of the
/// course that drops [`SILL_DROP`] or more at a slope of [`SILL_SLOPE`] or
/// steeper gets a line of fractured blocks with their downstream faces at
/// its lip, their tops jittered about the bed from half the water's depth
/// under it to almost its depth over it, embedded past the bed of the pool
/// below. A fall's lip (`og_worldgen::terrain::is_fall`: half a metre or
/// more, steeper than 45°) gets a ledge the jet leaves, its top a tenth of
/// the depth under the bed, its face down to under its pool. The blocks run past the banks into
/// the ground either side, so no seam shows where the rock meets them.
fn sills(
    d: &og_api::wire::TerrainDesc,
    waters: Option<&og_worldgen::terrain::Waters>,
) -> Result<Vec<og_worldgen::cliffs::CliffMesh>, String> {
    use og_core::glam::{DVec3, Quat, Vec2, Vec3};
    let layer = d.stages.iter().find_map(|s| match s {
        og_api::wire::TerrainStage::Water(w) => w.rock,
        _ => None,
    });
    let (Some(layer), Some(waters)) = (layer, waters) else {
        return Ok(Vec::new());
    };
    if layer as usize >= og_render_data::MAX_TERRAIN_LAYERS {
        return Err(format!("water: rock is a layer, 0 to 15; got {layer}"));
    }
    let unit = |h: u64| og_core::hash::unit24_of64(og_core::hash::mix64(h));
    let mut out = Vec::new();
    for (r, line) in waters.rivers.iter().enumerate() {
        for (i, w) in line.stations.windows(2).enumerate() {
            let (a, b) = (&w[0], &w[1]);
            let drop = a.level - b.level;
            let t = Vec2::new(b.x - a.x, b.z - a.z);
            let run = t.length();
            let fall = og_worldgen::terrain::is_fall(drop, run);
            if !fall && (drop < SILL_DROP || drop < SILL_SLOPE * run) {
                continue;
            }
            let t = t.normalize_or(Vec2::X);
            let across = Vec2::new(-t.y, t.x);
            let bed = a.level - a.depth;
            let bottom = b.level - b.depth - 0.3;
            let reach = 0.5 * a.width + if fall { 1.2 } else { 0.6 };
            let key = |k: u64, n: u64| {
                (r as u64) << 40 ^ (i as u64) << 16 ^ k << 4 ^ n ^ u64::from(d.seed) << 48
            };
            // Blocks a little wider than the drop is tall, half a metre at
            // the least and two and a half at the most.
            let span = (1.2 * drop + 0.5).clamp(0.6, 2.5);
            let n = ((2.0 * reach / span).ceil() as usize).max(1);
            let span = 2.0 * reach / n as f32;
            for k in 0..n as u64 {
                let j = |m: u64| unit(key(k, m));
                let top = if fall {
                    bed - 0.1 * a.depth
                } else {
                    bed + a.depth * (-0.5 + 1.4 * j(1))
                };
                let tall = (top - bottom).max(0.2);
                let long = (0.8 * tall).clamp(0.5, 2.5) * (0.8 + 0.4 * j(2));
                let wide = span * (1.05 + 0.25 * j(3));
                let off = (k as f32 + 0.5) * span - reach + (j(4) - 0.5) * 0.2 * span;
                let rock = og_shape::generators::rock::Rock {
                    size: DVec3::new(f64::from(wide), f64::from(tall) * 1.15, f64::from(long)),
                    seed: (key(k, 5) ^ key(k, 5) >> 32) as u32,
                    facets: 12,
                    anisotropy: 0.55,
                    dip: f64::from(j(6) - 0.5) * 0.25,
                    strike: f64::from(j(7)) * std::f64::consts::TAU,
                    ledges: 1,
                    chips: 6,
                    detail: 2,
                    ..Default::default()
                };
                let mesh = og_shape::generators::rock::rock(&rock)?;
                // Its local x across the channel and z down it, its
                // downstream face at the lip, its base under the pool's bed.
                let turn = Quat::from_rotation_y(-(t.y.atan2(t.x)) + std::f32::consts::FRAC_PI_2);
                let at = Vec2::new(a.x, a.z) + across * off - t * (0.5 * long - 0.05);
                let shift = Vec3::new(at.x, bottom, at.y);
                out.push(og_worldgen::cliffs::CliffMesh {
                    positions: mesh
                        .positions
                        .iter()
                        .map(|p| (turn * Vec3::from(*p) + shift).to_array())
                        .collect(),
                    normals: mesh
                        .normals
                        .iter()
                        .map(|n| (turn * Vec3::from(*n)).to_array())
                        .collect(),
                    uvs: mesh.uvs.clone(),
                    indices: mesh.indices.clone(),
                    layer: Some(layer),
                    bed: 0.4,
                });
            }
        }
    }
    Ok(out)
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

/// The least drop, and the least slope, of a course's riser that gets
/// keystones: a tenth of a metre at 1 in 4 (a step-pool's riser runs
/// 1.5 times its height, `og_worldgen`'s `step_pools`).
const SILL_DROP: f32 = 0.1;
const SILL_SLOPE: f32 = 0.25;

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

/// A generated terrain's cliff faces as the terrain blob holds them.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Cliffs {
    pub faces: Vec<format::TerrainCliffRow>,
    pub vertices: Vec<format::TerrainCliffVertexRow>,
    pub indices: Vec<u32>,
}

impl Cliffs {
    /// The cliffs stages' faces, moved from the lattice's frame (sample 0
    /// at 0) to the terrain's, centred on its entity.
    fn of(faces: &[og_worldgen::cliffs::CliffMesh], size: [f32; 2]) -> Cliffs {
        let [ox, oz] = [size[0] * 0.5, size[1] * 0.5];
        let mut out = Cliffs::default();
        for m in faces {
            out.faces.push(format::TerrainCliffRow {
                vertex_start: out.vertices.len() as u32,
                vertex_count: m.positions.len() as u32,
                index_start: out.indices.len() as u32,
                index_count: m.indices.len() as u32,
                layer: m.layer.unwrap_or(u32::MAX),
                bed: m.bed,
            });
            out.vertices.extend((0..m.positions.len()).map(|k| {
                let ([x, y, z], [nx, ny, nz], [u, v]) = (m.positions[k], m.normals[k], m.uvs[k]);
                format::TerrainCliffVertexRow {
                    x: x - ox,
                    y,
                    z: z - oz,
                    nx,
                    ny,
                    nz,
                    u,
                    v,
                }
            }));
            out.indices.extend_from_slice(&m.indices);
        }
        out
    }

    fn write(&self, blob: &mut BlobWriter) {
        blob.table(
            "cliffs",
            &self.faces,
            format::row_hash::<format::TerrainCliffRow>(),
        )
        .table(
            "cliff_vertices",
            &self.vertices,
            format::row_hash::<format::TerrainCliffVertexRow>(),
        )
        .raw(
            "cliff_indices",
            self.indices
                .iter()
                .flat_map(|i| i.to_le_bytes())
                .collect::<Vec<u8>>(),
            16,
        );
    }

    fn read(blob: &og_blob::Blob) -> Option<Cliffs> {
        Some(Cliffs {
            faces: blob
                .table("cliffs", format::row_hash::<format::TerrainCliffRow>())
                .ok()?
                .into_owned(),
            vertices: blob
                .table(
                    "cliff_vertices",
                    format::row_hash::<format::TerrainCliffVertexRow>(),
                )
                .ok()?
                .into_owned(),
            indices: blob
                .raw("cliff_indices")
                .ok()?
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| u32::from_le_bytes(*b))
                .collect(),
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
        let [ox, oz] = [size[0] * 0.5, size[1] * 0.5];
        let mut out = Water::default();
        for (k, line) in w.rivers.iter().enumerate() {
            for p in &line.stations {
                out.rivers.push(format::TerrainRiverRow {
                    river: k as u32,
                    x: p.x - ox,
                    z: p.z - oz,
                    level: p.level,
                    width: p.width,
                    depth: p.depth,
                    speed: p.speed,
                    white: p.white,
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
            out.vertices
                .extend(positions.iter().map(|p| format::TerrainLakeVertexRow {
                    x: p[0] - ox,
                    y: p[1],
                    z: p[2] - oz,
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
                Some((r.u32()?, r.u32()?))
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
                Some((width, height)) => Some(og_render_data::TerrainControl {
                    width,
                    height,
                    rgba: blob.raw("control").ok()?.into(),
                }),
                None => None,
            },
            holes: blob.raw_opt("holes").map(<[u8]>::to_vec),
            settled: match blob.raw_opt("settled") {
                Some(b) => Some(og_api::wire::decode(Some(b), "settled").ok()?),
                None => None,
            },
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
        // Splice district streets before materials so both untiled and tiled
        // terrains natively compose with districts (eliminating Tiled+District
        // rejection).
        let at = recipe
            .steps
            .iter()
            .position(|s| matches!(s, og_worldgen::terrain::Step::Materials(_)))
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
            let paints = d.stages.iter().any(|s| {
                matches!(s, og_api::wire::TerrainStage::Edit(e)
                    if e.edits.iter().any(|o| matches!(o, og_api::wire::TerrainEditOp::Paint(_))))
            });
            match &images {
                Some(c) if [c.width, c.height] == [d.columns, d.rows] => {
                    recipe.control = Some(c.rgba.clone());
                }
                Some(c) if paints => {
                    return Err(format!(
                        "an edit paints over control images of {} × {}: they need the terrain's {} × {} samples",
                        c.width, c.height, d.columns, d.rows
                    ));
                }
                _ => {}
            }
            recipe.check()?;
        }
        // A tiled world: its macro level, then each tile in parallel.
        let is_tiled = tiled.is_some();
        let (made, columns, rows) = match tiled {
            Some(t) => (t.run(store, stage)?, t.columns(), t.rows()),
            None => (recipe.run(store, stage)?, d.columns, d.rows),
        };
        let settled = (!(made.roads.is_empty() && made.sites.is_empty() && made.plots.is_empty()))
            .then(|| og_generation::settlement(d, &made));
        let size = [d.size.x, d.size.y];
        if made.heights.iter().any(|h| !h.is_finite()) {
            return Err("terrain processing produced non-finite heights; reduce the input magnitude or stage parameters".into());
        }
        // The materials' pages, then empty ones up to the layers'.
        let control = match made.control {
            Some(mut rgba) => {
                let page = (columns * rows * 4) as usize;
                let pages = doc.layers.len().div_ceil(4).max(rgba.len() / page);
                rgba.resize(page * pages, 0);
                Some(og_render_data::TerrainControl {
                    width: columns,
                    height: rows,
                    rgba: rgba.into(),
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
            water: made.water.as_ref().map(|w| Water::of(w, size)),
            cliffs: Cliffs::of(
                &[
                    made.cliffs.as_slice(),
                    &sills(d, made.water.as_ref())?,
                    &foundations(d, &made.plots)?,
                ]
                .concat(),
                size,
            ),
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
                height_contrast: l.height_contrast,
                cover: l.cover,
                macro_tint: l.macro_tint,
                macro_r: l.macro_color.x,
                macro_g: l.macro_color.y,
                macro_b: l.macro_color.z,
                macro_relief: l.macro_relief,
                displacement: l.displacement,
                cell_variation: l.cell_variation,
                surface_only: u32::from(l.surface_only),
                detail: l.detail,
                detail_strength: l.detail_strength,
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
}

/// A terrain's one output, with what the used bundles provide.
struct TerrainJob<'a>(&'a Source, &'a crate::cook::provided::Provided);

impl Job for TerrainJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        cook_terrain(self.0, &|id| ex.known.contains(id), self.1, p.stamp)
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}

/// Encodes one cell-native `og.TerrainChunk` blob with heights, optional holes,
/// and splat control in separate LZ4 sections.
#[allow(clippy::too_many_arguments)]
pub fn cook_terrain_chunk_blob(
    cx: i32,
    cz: i32,
    size: [f32; 2],
    origin: [f32; 2],
    columns: u32,
    rows: u32,
    heights: &[f32],
    holes: Option<&[u8]>,
    control: Option<(u32, u32, u32, &[u8])>,
    cook_stamp: u64,
) -> Vec<u8> {
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for &h in heights {
        lo = lo.min(h);
        hi = hi.max(h);
    }
    if !lo.is_finite() || !hi.is_finite() {
        lo = 0.0;
        hi = 0.0;
    }
    let span = (hi - lo).max(1e-6);
    let mut h_u16 = Vec::with_capacity(heights.len() * 2);
    for &h in heights {
        let q = (((h - lo) / span).clamp(0.0, 1.0) * 65535.0).round() as u16;
        h_u16.extend_from_slice(&q.to_le_bytes());
    }
    let (cw, ch, cp, ctrl_lz4) = match control {
        Some((w, h, p, rgba)) => (w, h, p, Some(og_blob::lz4::compress(rgba))),
        None => (0, 0, 0, None),
    };
    let meta = format::TerrainChunkMeta {
        cx,
        cz,
        size_x: size[0],
        size_z: size[1],
        origin_x: origin[0],
        origin_z: origin[1],
        columns,
        rows,
        height_min: lo,
        height_max: hi,
        control_width: cw,
        control_height: ch,
        control_pages: cp,
        has_holes: u32::from(holes.is_some()),
        flags: 0,
    };
    let mut w = BlobWriter::new(format::TerrainChunk::type_hash(), cook_stamp);
    w.table(
        "meta",
        &[meta],
        og_bundle::format::row_hash::<format::TerrainChunkMeta>(),
    )
    .raw("heights", og_blob::lz4::compress(&h_u16), 4);
    if let Some(mask) = holes {
        w.raw("holes", og_blob::lz4::compress(mask), 4);
    }
    if let Some(c) = ctrl_lz4 {
        w.raw("control", c, 4);
    }
    w.finish()
}

/// Converts `og-worldgen`'s generated settlement/road/plot/volume/biome outputs
/// into a persisted `og.WorldSemantics` binary blob (`<terrain_id>#semantics`).
///
/// Seam X-13: `og-cook` bridges `og-worldgen` -> `og-bundle` while `og-bundle`
/// itself has zero dependency on `og-worldgen`.
pub fn cook_world_semantics_blob(
    seed: u64,
    size: [f32; 2],
    sea_level: Option<f32>,
    generated: &og_worldgen::terrain::Generated,
    biome_names: &[String],
    biome_grid: Option<(u32, u32, Vec<u16>)>,
    cook_stamp: u64,
) -> Vec<u8> {
    use og_bundle::format::{
        CookedWorldSemantics, WorldPlotRow, WorldPortalRow, WorldRoadRow, WorldRoadStationRow,
        WorldSemanticsMeta, WorldSiteRow, WorldVolumeRow, crossing_kind, plot_flag, portal_owner,
        road_flag, site_kind,
    };

    let mut pool = og_blob::StringPool::new();
    let half_x = size[0] * 0.5;
    let half_z = size[1] * 0.5;
    let mut min_y = f32::MAX;
    let mut max_y = f32::MIN;
    for &h in &generated.heights {
        min_y = min_y.min(h);
        max_y = max_y.max(h);
    }
    if !min_y.is_finite() || !max_y.is_finite() {
        min_y = 0.0;
        max_y = 0.0;
    }

    let mut sites = Vec::with_capacity(generated.sites.len());
    for (idx, &[x, z, score]) in generated.sites.iter().enumerate() {
        let name = format!("site_{idx}");
        let name_ref = pool.push(&name);
        sites.push(WorldSiteRow {
            id: idx as u32,
            name_offset: name_ref.offset,
            name_len: name_ref.len,
            kind: site_kind::SETTLEMENT,
            x,
            y: min_y,
            z,
            radius: 32.0,
            score,
        });
    }

    let mut roads = Vec::with_capacity(generated.roads.len());
    let mut road_stations = Vec::new();
    let mut portals = Vec::new();
    let mut next_portal_id = 0u32;

    for (r_idx, road) in generated.roads.iter().enumerate() {
        let first = road_stations.len() as u32;
        let has_bridge = !road.bridges.is_empty();
        let has_ford = !road.fords.is_empty();
        let mut flags = road_flag::PAVED;
        if has_bridge {
            flags |= road_flag::HAS_BRIDGE;
        }
        if has_ford {
            flags |= road_flag::HAS_FORD;
        }
        let width = road
            .section
            .bands()
            .last()
            .map(|b| b.0 * 2.0)
            .unwrap_or(6.0);
        for st in &road.stations {
            let d = st[3];
            let crossing = if road.bridges.iter().any(|b| d >= b[0] && d <= b[1]) {
                crossing_kind::BRIDGE
            } else if road.fords.iter().any(|f| d >= f[0] && d <= f[1]) {
                crossing_kind::FORD
            } else {
                crossing_kind::GROUND
            };
            road_stations.push(WorldRoadStationRow {
                x: st[0],
                y: st[1],
                z: st[2],
                distance: d,
                crossing,
            });
        }
        roads.push(WorldRoadRow {
            id: r_idx as u32,
            from_site: u32::MAX,
            to_site: u32::MAX,
            station_first: first,
            station_count: road.stations.len() as u32,
            width,
            flags,
        });
    }

    let mut plots = Vec::with_capacity(generated.plots.len());
    for (p_idx, plot) in generated.plots.iter().enumerate() {
        let empty = pool.push("");
        let fp = plot.footprint;
        plots.push(WorldPlotRow {
            id: p_idx as u32,
            site_id: plot.site,
            road_id: plot.road,
            building_entity_offset: empty.offset,
            building_entity_len: empty.len,
            x0: fp[0][0],
            z0: fp[0][1],
            x1: fp[1][0],
            z1: fp[1][1],
            x2: fp[2][0],
            z2: fp[2][1],
            x3: fp[3][0],
            z3: fp[3][1],
            height: plot.height,
            low: plot.low,
            high: plot.high,
            slope_deg: plot.slope,
            flags: plot_flag::LEVELLED,
        });
        // Emit plot frontage portal facing the road edge (0 -> 1).
        let mx = 0.5 * (fp[0][0] + fp[1][0]);
        let mz = 0.5 * (fp[0][1] + fp[1][1]);
        let ex = fp[1][0] - fp[0][0];
        let ez = fp[1][1] - fp[0][1];
        let len = (ex * ex + ez * ez).sqrt().max(1e-6);
        portals.push(WorldPortalRow {
            id: next_portal_id,
            owner_kind: portal_owner::PLOT_BUILDING,
            owner_id: p_idx as u32,
            x: mx,
            y: plot.height,
            z: mz,
            dir_x: ez / len,
            dir_y: 0.0,
            dir_z: -ex / len,
            width: 2.0,
            height: 2.6,
            flags: 0,
        });
        next_portal_id += 1;
    }

    let mut volumes = Vec::with_capacity(generated.volume_envelopes.len());
    for (v_idx, env) in generated.volume_envelopes.iter().enumerate() {
        let name = format!("volume_{v_idx}");
        let name_ref = pool.push(&name);
        volumes.push(WorldVolumeRow {
            id: v_idx as u32,
            name_offset: name_ref.offset,
            name_len: name_ref.len,
            kind: env.kind,
            min_x: env.min[0] as f32,
            min_y: env.min[1] as f32,
            min_z: env.min[2] as f32,
            max_x: env.max[0] as f32,
            max_y: env.max[1] as f32,
            max_z: env.max[2] as f32,
            flags: 0,
        });
        portals.push(WorldPortalRow {
            id: next_portal_id,
            owner_kind: portal_owner::CAVE_VOLUME,
            owner_id: v_idx as u32,
            x: 0.5 * (env.min[0] + env.max[0]) as f32,
            y: env.min[1] as f32,
            z: env.min[2] as f32,
            dir_x: 0.0,
            dir_y: 0.0,
            dir_z: -1.0,
            width: ((env.max[0] - env.min[0]) as f32).clamp(2.0, 12.0),
            height: ((env.max[1] - env.min[1]) as f32).clamp(2.5, 8.0),
            flags: 0,
        });
        next_portal_id += 1;
    }

    let (biome_cols, biome_rows, biomes) = biome_grid.unwrap_or((0, 0, Vec::new()));
    let (seed_lo, seed_hi) = og_bundle::format::manifest::split_u64(seed);
    let sem = CookedWorldSemantics {
        meta: WorldSemanticsMeta {
            seed_lo,
            seed_hi,
            world_size_x: size[0],
            world_size_z: size[1],
            min_x: -half_x,
            min_y,
            min_z: -half_z,
            max_x: half_x,
            max_y,
            max_z: half_z,
            cell_size: size[0].max(size[1]),
            cells_x: 1,
            cells_z: 1,
            site_count: sites.len() as u32,
            road_count: roads.len() as u32,
            road_station_count: road_stations.len() as u32,
            plot_count: plots.len() as u32,
            portal_count: portals.len() as u32,
            volume_count: volumes.len() as u32,
            biome_cols,
            biome_rows,
            sea_level: sea_level.unwrap_or(0.0),
            has_sea: u32::from(sea_level.is_some()),
        },
        sites,
        roads,
        road_stations,
        plots,
        portals,
        volumes,
        biomes,
        biome_names: biome_names.to_vec(),
        strings: pool.into_bytes(),
    };
    sem.to_blob(cook_stamp)
}

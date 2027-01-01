//! A material library's maps from images an image model drew (`og brief materials`
//! and `og-materials`). Authoring time only: the
//! engine writes the requests and processes what comes back; generating
//! the images is the platform's (Briefs and platform boundary).
//!
//! A library's material that states a `brief` (what its maps show) and
//! names its `map` is one request. The image the platform draws for it
//! lands beside the map as `<map>.source.png`; `make` turns it into the
//! map itself, periodic across (and up, unless it is a `facade` module,
//! which repeats along a street but stands on the ground), and, with a
//! `relief`, into the `normalMap` too; with `flatten`, the drawn light's
//! trends wider than it are divided out first. Nothing here judges an image: the
//! report gives the seam before and after against the step between
//! neighbours inside, the size and the texels per metre.

use crate::cook::conform_core::materials::maps;
use og_core::form::Form;

pub(crate) mod pattern;
pub(crate) mod plaster;
#[cfg(test)]
mod tests;

use super::systems::district::parse::Material;

/// Normalize checked author fields once, without an author text adapter. A
/// library that covers no `iron` gets the engine's own: every door leaf is
/// hung on some. What the library makes of its own is made in the look's `form`.
pub(crate) fn declaration(
    mut input: super::source_schemas::world::materials::MaterialsInput,
    form: Form,
) -> Result<Vec<Material>, String> {
    let iron = |l: &String| l == "iron";
    if !input.materials.iter().any(|m| m.labels.iter().any(iron)) {
        let own = serde_json::json!({
            "name": "#iron",
            "labels": ["iron"],
            "surface": {"color": [0.035, 0.034, 0.033], "roughness": 0.55, "metalness": 0.7},
        });
        (input.materials).push(serde_json::from_value(own).map_err(|e| e.to_string())?);
    }
    let mut names = std::collections::BTreeSet::new();
    input
        .materials
        .into_iter()
        .map(|mut m| {
            if !names.insert(m.name.clone()) {
                return Err(format!("material '{}' is written twice", m.name));
            }
            let relief = m.relief.unwrap_or(0.0);
            let facade = m.facade.unwrap_or(false);
            if m.flatten.is_some() && facade {
                return Err(format!(
                    "material '{}': a facade keeps its light from base to top, so it cannot flatten",
                    m.name
                ));
            }
            if (facade
                || relief != 0.0
                || m.flatten.is_some()
                || m.roughness_range.is_some()
                || m.occlusion.is_some())
                && m.brief.is_none()
                && m.generate.is_none()
            {
                return Err(format!(
                    "material '{}': map processing requires brief or generate",
                    m.name
                ));
            }
            for path in [
                &m.surface.map,
                &m.surface.normal_map,
                &m.surface.metalness_map,
                &m.surface.ao_map,
            ]
            .into_iter()
            .flatten()
            .chain(m.generate.iter().map(|g| &g.source))
            {
                super::source_path::relative(path).map_err(|e| format!("{path}: {e}"))?;
            }
            let pattern = pattern::wear(&mut m)?;
            let render = m.brief.is_none()
                && m.generate.is_none()
                && plaster::covers(&m.labels, &m.surface);
            if !render && m.wear.is_some() {
                return Err(format!(
                    "material '{}': wear ages plaster, an opaque `wall` that names no map; give this one grime, scuffs and stains",
                    m.name
                ));
            }
            if render {
                plaster::wear(&mut m, form);
            }
            if let Some(c) = &mut m.surface.color {
                *c = painted(*c, &m.labels, form);
            }
            Ok(Material {
                window_rooms: 0,
                name: m.name,
                form,
                pattern,
                labels: m.labels,
                weight: m.weight.unwrap_or(1.0),
                tile: m.tile.unwrap_or([1.0; 2]),
                metric_height: [m.surface.grime, m.surface.scuffs]
                    .iter()
                    .any(|v| v.is_some_and(|v| v > 0.0)),
                value: m.vary.as_ref().and_then(|v| v.value).unwrap_or(0.0),
                warmth: m.vary.and_then(|v| v.warmth).unwrap_or(0.0),
                brief: m.brief,
                generate: m.generate.map(|g| g.source),
                facade,
                relief,
                flatten: m.flatten,
                roughness_range: m.roughness_range,
                occlusion: m.occlusion.map(|o| [o.strength, o.radius.into()]),
                fields: m.surface,
            })
        })
        .collect()
}

/// What stands round a wall's openings, along its edges and under its roof.
const TRIM: [&str; 12] = [
    "frame", "eave", "fascia", "gable", "sill", "lintel", "canopy", "plinth", "band", "cornice",
    "quoin", "steps",
];

/// The linear `color` as a style's `form` paints it: fuller, a wall's drawn
/// to a middle tone and its trim's away from it, so that each house reads as
/// a coloured wall in a light or a dark surround.
fn painted(color: [f64; 3], labels: &[String], form: Form) -> [f64; 3] {
    /// A painter's middle tone, and the tones its lights and darks go to.
    const MIDDLE: f64 = 0.3;
    const LIGHT: f64 = 0.8;
    const DARK: f64 = 0.02;
    /// How much farther from grey a full style's colours are.
    const FULLER: f64 = 0.6;
    let light = |c: [f64; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let is = |all: &[&str]| labels.iter().any(|l| all.contains(&l.as_str()));
    let own = light(color);
    if form.is_life() || own <= 0.0 {
        return color;
    }
    let to = match own {
        _ if is(&["wall"]) => MIDDLE,
        _ if !is(&TRIM) => own,
        l if l > MIDDLE => LIGHT.max(l),
        l => DARK.min(l),
    };
    let tone = own + (to - own) * form.simplicity;
    let fuller = 1.0 + FULLER * form.simplicity;
    color.map(|v| (tone * (1.0 + (v / own - 1.0) * fuller)).clamp(0.0, 1.0))
}

/// One image a library asks for.
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Request {
    pub material: String,
    /// Also make these maps as virtual cook inputs.
    pub generate: bool,
    /// The art brief kind: `material` (a seamless surface) or `facade` (a
    /// module that repeats along a street).
    pub kind: &'static str,
    pub subject: String,
    /// The metres the image covers, across and up.
    pub tile: [f64; 2],
    /// Where the drawn image goes, and the maps made from it (asset ids).
    pub source: String,
    pub map: String,
    pub normal_map: Option<String>,
    pub relief: f64,
    /// Metres beyond which brightness trends are divided out.
    pub flatten: Option<f64>,
    pub roughness_map: Option<String>,
    pub roughness_range: Option<[f64; 2]>,
    pub ao_map: Option<String>,
    pub occlusion: Option<[f64; 2]>,
}

/// The requests of a checked library definition.
pub fn requests(
    input: super::source_schemas::world::materials::MaterialsInput,
) -> Result<Vec<Request>, String> {
    let mut out = Vec::new();
    for m in declaration(input, Form::LIFE)? {
        if m.brief.is_none() && m.generate.is_none() {
            continue;
        }
        let subject = m.brief.unwrap_or_default();
        let map = m.fields.map.clone().ok_or_else(|| {
            format!(
                "material `{}` states a brief but names no `map` for it to make",
                m.name
            )
        })?;
        let normal_map = m.fields.normal_map.clone();
        if m.relief != 0.0 && normal_map.is_none() {
            return Err(format!(
                "material `{}` states a relief but names no `normalMap` for it",
                m.name
            ));
        }
        let Some(stem) = map.strip_suffix(".png") else {
            return Err(format!(
                "material `{}`: the map `{map}` it makes is a .png",
                m.name
            ));
        };
        let roughness_map = m.fields.metalness_map.clone();
        let ao_map = m.fields.ao_map.clone();
        if m.roughness_range.is_some() && roughness_map.is_none() {
            return Err(format!(
                "material `{}`: roughnessRange needs a metalnessMap destination",
                m.name
            ));
        }
        if m.occlusion.is_some() && (ao_map.is_none() || m.relief == 0.0) {
            return Err(format!(
                "material `{}`: occlusion needs an aoMap destination and nonzero relief",
                m.name
            ));
        }
        out.push(Request {
            material: m.name,
            generate: m.generate.is_some(),
            kind: if m.facade { "facade" } else { "material" },
            subject,
            tile: m.tile,
            source: m.generate.unwrap_or_else(|| format!("{stem}.source.png")),
            map,
            normal_map: if m.relief != 0.0 { normal_map } else { None },
            relief: m.relief,
            flatten: m.flatten,
            roughness_map: if m.roughness_range.is_some() {
                roughness_map
            } else {
                None
            },
            roughness_range: m.roughness_range,
            ao_map: if m.occlusion.is_some() { ao_map } else { None },
            occlusion: m.occlusion,
        });
    }
    // All destinations stay under assets/ and are distinct, including
    // sources: one request must never overwrite another request's input.
    let mut paths = std::collections::BTreeSet::new();
    for r in &out {
        for id in std::iter::once(&r.source).chain(r.destinations()) {
            if id.contains(['\\', ':'])
                || (id != &r.source && !id.ends_with(".png"))
                || id.split('/').any(|part| matches!(part, "" | "." | ".."))
            {
                return Err(format!(
                    "material `{}`: `{id}` must be a .png under assets/",
                    r.material
                ));
            }
            if !paths.insert(id) {
                return Err(format!("material `{}`: `{id}` is used twice", r.material));
            }
        }
    }
    Ok(out)
}

impl Request {
    pub fn destinations(&self) -> impl Iterator<Item = &String> {
        std::iter::once(&self.map)
            .chain(&self.normal_map)
            .chain(&self.roughness_map)
            .chain(&self.ao_map)
    }
}

/// A content address for authoring inputs or output integrity.
pub fn hash(bytes: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, bytes)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A versioned key for the source bytes and every processing option.
pub fn cache_key(r: &Request, source: &[u8]) -> String {
    let mut bytes = b"og-materials\0".to_vec();
    bytes.extend(serde_json::to_vec(r).expect("finite request fields"));
    bytes.extend(source);
    hash(&bytes)
}

/// What `make` did with one image.
#[derive(Clone, Debug, PartialEq)]
pub struct Made {
    /// The maps' size: the image's sides, each down to a power of two.
    pub width: u32,
    pub height: u32,
    /// The mean step, 0 to 1, between the edges the map wraps over.
    pub seam_before: f64,
    pub seam_after: f64,
    /// The mean step between neighbours inside the map: a seam near it
    /// does not show.
    pub interior: f64,
    /// Texels per metre, across and up.
    pub density: [f64; 2],
    /// The files written, by asset id, with their bytes (PNG).
    pub files: Vec<(String, Vec<u8>)>,
}

/// The maps of `r` from the image drawn for it (PNG, JPEG or WebP).
pub fn make(r: &Request, source: &[u8]) -> Result<Made, String> {
    let img = super::decode_image(source).map_err(|e| format!("{}: {e}", r.source))?;
    if img.width < 8 || img.height < 8 {
        return Err(format!(
            "{} is {} x {}: a map is made from an image 8 texels or more on each side",
            r.source, img.width, img.height
        ));
    }
    // Generators answer near the size asked, not at it: each side is
    // resampled down to its power of two, as the cook's mips want.
    let down = |n: u32| 1u32 << (31 - n.leading_zeros());
    let (w, h) = (down(img.width), down(img.height));
    let rgba = if (w, h) == (img.width, img.height) {
        img.rgba
    } else {
        let full = image::RgbaImage::from_raw(img.width, img.height, img.rgba)
            .ok_or_else(|| format!("{}: a short image", r.source))?;
        image::imageops::resize(&full, w, h, image::imageops::FilterType::Lanczos3).into_raw()
    };
    let (w, h) = (w as usize, h as usize);
    let wrap_y = r.kind != "facade";
    let mut rgb = maps::Rgb::from_rgba8(w, h, &rgba);
    let seam_before = rgb.seam(wrap_y);
    rgb.periodic(wrap_y);
    // An edge whose jump is the same all along it (a board's gap on one,
    // its face on the other) makes the periodic part a ramp from one side
    // to the other; flatten levels it and any light the image was drawn in.
    if let Some(m) = r.flatten {
        rgb.flatten([m / r.tile[0] * w as f64, m / r.tile[1] * h as f64]);
    }
    let seam_after = rgb.seam(wrap_y);
    let interior = rgb.interior(wrap_y);
    let mut files = vec![(r.map.clone(), png(w, h, &rgb.to_rgb8())?)];
    let lum = rgb.luminance();
    if let Some(n) = &r.normal_map {
        let normal = maps::normal_map(&lum, w, h, r.tile, r.relief, wrap_y);
        files.push((n.clone(), png(w, h, &normal)?));
    }
    if let (Some(id), Some([black, white])) = (&r.roughness_map, r.roughness_range) {
        let packed: Vec<u8> = lum
            .iter()
            .flat_map(|l| {
                [
                    255,
                    ((black + (white - black) * l) * 255.0).round() as u8,
                    255,
                ]
            })
            .collect();
        files.push((id.clone(), png(w, h, &packed)?));
    }
    if let (Some(id), Some(options)) = (&r.ao_map, r.occlusion) {
        let ao = maps::occlusion_map(&lum, w, h, r.relief, options, wrap_y);
        files.push((id.clone(), png(w, h, &ao)?));
    }
    Ok(Made {
        width: w as u32,
        height: h as u32,
        seam_before,
        seam_after,
        interior,
        density: [w as f64 / r.tile[0], h as f64 / r.tile[1]],
        files,
    })
}

fn png(w: usize, h: usize, rgb: &[u8]) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    image::ImageEncoder::write_image(
        image::codecs::png::PngEncoder::new(&mut out),
        rgb,
        w as u32,
        h as u32,
        image::ExtendedColorType::Rgb8,
    )
    .map_err(|e| e.to_string())?;
    Ok(out)
}

/// Evaluate libraries before model imports, whose maps may be generated here.
pub(crate) fn prepare(
    root: &std::path::Path,
    project: &super::source_project::Project,
    index: &super::source_index::Index,
    sources: &mut Vec<super::Source>,
    prepared: &mut std::collections::BTreeMap<String, super::source_content::Content>,
) -> Result<(), super::CookError> {
    use super::{CookError, pipeline::author, source_content, systems::district};
    let mut evaluator = source_content::Evaluator::default();
    for entry in index.entries.values().filter(|e| e.factory == "materials") {
        let mut content = evaluator
            .evaluate(root, project, entry, &Default::default(), None)
            .map_err(|e| CookError(e.to_string()))?;
        let source = author::declaration(
            root,
            entry,
            &district::MATERIALS,
            content.data().as_bytes().to_vec(),
        );
        let input: super::source_schemas::world::materials::MaterialsInput =
            source.input().map_err(CookError)?;
        let maps: Vec<_> = input
            .materials
            .iter()
            .flat_map(|m| {
                [
                    &m.surface.map,
                    &m.surface.normal_map,
                    &m.surface.metalness_map,
                    &m.surface.ao_map,
                ]
            })
            .flatten()
            .cloned()
            .collect();
        let generated: std::collections::BTreeSet<_> = requests(input)
            .map_err(|e| CookError(format!("{}: {e}", entry.file)))?
            .into_iter()
            .filter(|r| r.generate)
            .flat_map(|r| r.destinations().cloned().collect::<Vec<_>>())
            .collect();
        let module = &project.modules[&entry.module].root;
        content.inputs(
            maps.into_iter()
                .filter(|p| !generated.contains(p))
                .map(|p| super::normalise_rel(&format!("{module}/assets/{p}"))),
        );
        sources.push(source);
        prepared.insert(entry.id.clone(), content);
    }
    expand(sources);
    for source in sources.iter().filter(|s| s.kind == &district::MATERIALS) {
        if let Some(error) = &source.error {
            return Err(CookError(format!("{}: {error}", source.path.display())));
        }
        let content = prepared
            .get_mut(&source.rel)
            .expect("prepared material library");
        let module = &project.modules[&content.entry().module].root;
        content.inputs(
            source
                .settings
                .files
                .keys()
                .map(|path| super::normalise_rel(&format!("{module}/assets/{path}"))),
        );
    }
    Ok(())
}

/// Map generation is a cook input node, never a write into the author's assets.
pub(crate) fn expand(sources: &mut Vec<super::Source>) {
    use super::{assets_root, cache, systems::district};
    let mut occupied: std::collections::BTreeSet<_> =
        sources.iter().map(|s| s.path.clone()).collect();
    let mut extra = Vec::new();
    for s in sources
        .iter_mut()
        .filter(|s| s.kind == &district::MATERIALS && s.error.is_none())
    {
        let module = assets_root(s);
        let root = module.join("assets");
        let made = (|| {
            let requests = requests(s.input()?)?;
            let mut files = Vec::new();
            for r in requests.into_iter().filter(|r| r.generate) {
                let path = super::source_path::checked(&module, &format!("assets/{}", r.source))
                    .map_err(|e| format!("{}: {e}", r.source))?;
                let source = std::fs::read(path).map_err(|e| format!("{}: {e}", r.source))?;
                s.settings
                    .files
                    .insert(r.source.clone(), source.as_slice().into());
                let options = serde_json::to_vec(&r).map_err(|e| e.to_string())?;
                let key = cache::key(
                    &[crate::format::Area::Texture],
                    "material-maps-1",
                    &[&options, &source],
                );
                let store = cache::default_path().map(cache::Store::new);
                let cached = store
                    .as_ref()
                    .and_then(|s| s.action(&key))
                    .and_then(|(bytes, _)| {
                        serde_json::from_slice::<Vec<(String, Vec<u8>)>>(&bytes).ok()
                    });
                let maps = match cached {
                    Some(maps) => maps,
                    None => {
                        let maps = make(&r, &source)?.files;
                        if let Some(store) = &store {
                            let bytes = serde_json::to_vec(&maps).map_err(|e| e.to_string())?;
                            let _ = store.put_action(&key, &bytes, &[]);
                        }
                        maps
                    }
                };
                use super::source_schemas::world::import::TextureUsage;
                for (id, bytes) in maps {
                    let usage = if r.normal_map.as_deref() == Some(id.as_str()) {
                        TextureUsage::Normal
                    } else if r.roughness_map.as_deref() == Some(id.as_str()) {
                        TextureUsage::Linear
                    } else if r.ao_map.as_deref() == Some(id.as_str()) {
                        TextureUsage::Single
                    } else {
                        TextureUsage::Color
                    };
                    files.push((id, bytes, usage));
                }
            }
            for (id, _, _) in &files {
                if occupied.contains(&root.join(id)) || root.join(id).exists() {
                    return Err(format!(
                        "generated material map '{id}' collides with an authored source or another output"
                    ));
                }
            }
            Ok::<_, String>(files)
        })();
        match made {
            Err(error) => s.error = Some(error),
            Ok(files) => {
                for (i, (file, bytes, usage)) in files.into_iter().enumerate() {
                    occupied.insert(root.join(&file));
                    let rel = format!("{}#map-{i}", s.rel);
                    extra.push(texture_source(&root, file, rel, bytes, usage));
                }
            }
        }
    }
    sources.extend(extra);
}

/// A colour or data texture the cook makes of `bytes`, as an import of
/// `assets/<file>` would be.
fn texture_source(
    root: &std::path::Path,
    file: String,
    rel: String,
    bytes: Vec<u8>,
    usage: super::source_schemas::world::import::TextureUsage,
) -> super::Source {
    use super::source_schemas::world::import::{ImportInput, Texture};
    use super::{Source, texture};
    let input = ImportInput::Texture(Texture {
        source: format!("assets/{file}"),
        usage: Some(usage),
        stream: None,
        normal: None,
        sway: None,
        conform: None,
        provenance: None,
    });
    Source {
        path: root.join(&file),
        rel,
        kind: &texture::TEXTURE,
        settings: super::imports::Settings {
            input: Some(std::sync::Arc::new(input)),
            files: std::collections::BTreeMap::from([(
                format!("assets/{file}"),
                bytes.as_slice().into(),
            )]),
            ..Default::default()
        },
        bytes,
        hash: 0,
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

/// project.ts `publish.loading.image` as the texture the loading screen's
/// component draws: the same file the page and the window show before it.
pub(crate) fn loading_image(
    root: &std::path::Path,
    project: &super::source_schemas::project::ProjectInput,
    sources: &mut Vec<super::Source>,
) -> Result<(), super::CookError> {
    use super::source_schemas::{project::LoadingInput, world::import::TextureUsage};
    let Some(LoadingInput::Look(look)) = project.publish.as_ref().and_then(|p| p.loading.as_ref())
    else {
        return Ok(());
    };
    let Some(image) = &look.image else {
        return Ok(());
    };
    let bad =
        |e: String| super::CookError(format!("project.ts publish.loading.image: {image}: {e}"));
    let path = super::source_path::checked(root, image).map_err(|e| bad(e.to_string()))?;
    let bytes = std::fs::read(path).map_err(|e| bad(e.to_string()))?;
    let file = image.strip_prefix("assets/").unwrap_or(image).to_string();
    let rel = super::LOADING_IMAGE.to_string();
    sources.push(texture_source(
        &root.join("assets"),
        file,
        rel,
        bytes,
        TextureUsage::Color,
    ));
    Ok(())
}

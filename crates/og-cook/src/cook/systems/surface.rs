//! A material's maps (`file.surface`), from `og.procgen.surface`'s generator or from the image
//! files of a scan ([`Images`]): the colour as the declaration's own texture, `#normal` and `#orm` beside it; and as the images of a
//! `file.model`'s material ([`pack`]).
use super::*;
use og_api::wire::{self, SurfaceDesc, SurfaceMaps};
use og_author::source_schemas::procedural::{NormalGreen, SurfaceImages, SurfaceInput};
use og_core::form::Form;
use std::path::Path;
use std::sync::{Arc, OnceLock};

pub(crate) static SURFACE: KindDef = KindDef {
    name: "surface",
    extensions: &[],
    by_content: true,
    streams: false,
    plan,
};
pub(crate) static KINDS: &[&KindDef] = &[&SURFACE];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Map {
    Color,
    Normal,
    Orm,
}

impl Map {
    pub(crate) const ALL: [Self; 3] = [Self::Color, Self::Normal, Self::Orm];

    fn suffix(self) -> &'static str {
        match self {
            Self::Color => "",
            Self::Normal => "normal",
            Self::Orm => "orm",
        }
    }

    /// Its output's name under the declaration `id`.
    fn output(self, id: &str) -> String {
        match self.suffix() {
            "" => id.into(),
            suffix => format!("{id}#{suffix}"),
        }
    }

    fn image(self, maps: &SurfaceMaps) -> texture::Image {
        texture::Image {
            width: maps.side,
            height: maps.side,
            rgba: match self {
                Self::Color => &maps.albedo,
                Self::Normal => &maps.normal,
                Self::Orm => &maps.orm,
            }
            .clone(),
        }
    }
}

/// What makes the maps: a change to it makes them again.
fn generator() -> u64 {
    stamp(
        &[],
        &[
            include_bytes!("surface.rs"),
            include_bytes!("../../../../og-generation/src/surface.rs"),
            include_bytes!("../../../../og-generation/src/surface/drawn.rs"),
            include_bytes!("../../../../og-generation/src/surface/solid.rs"),
            include_bytes!("../../../../og-core/src/noise.rs"),
        ],
    )
}

/// What a `file.surface` makes its maps of.
#[derive(Clone)]
pub(crate) enum Recipe {
    Made(Box<SurfaceDesc>),
    Images(Arc<Images>),
}

impl Recipe {
    /// `input`'s, its image files read under `root`, the owning module's directory.
    pub(crate) fn read(input: SurfaceInput, root: &Path) -> Result<Self, String> {
        Ok(match input {
            SurfaceInput::Made(desc) => Self::Made(Box::new(desc.into_inner())),
            SurfaceInput::Images(images) => Self::Images(Arc::new(Images::read(images, root)?)),
        })
    }
}

/// A surface's image files.
pub(crate) struct Images {
    /// The metres one repeat covers.
    pub(crate) size: Option<glam::Vec2>,
    green_down: bool,
    /// Colour, normal, roughness, metalness, occlusion, height.
    files: [Option<Vec<u8>>; 6],
}

/// The side of a map no image was given for.
const PLAIN: u32 = 4;

impl Images {
    /// The images of each map, as they are packed: colour, height; normal;
    /// occlusion, roughness, metalness.
    fn parts(map: Map) -> &'static [usize] {
        match map {
            Map::Color => &[0, 5],
            Map::Normal => &[1],
            Map::Orm => &[4, 2, 3],
        }
    }

    fn read(input: SurfaceImages, root: &Path) -> Result<Self, String> {
        let maps = input.maps;
        let named = [
            Some(maps.color),
            maps.normal,
            maps.roughness,
            maps.metalness,
            maps.occlusion,
            maps.height,
        ];
        if let Some(color) = &named[0]
            && color.to_ascii_lowercase().ends_with(".exr")
        {
            return Err(format!(
                "maps.color '{color}': an .exr holds linear light, not sRGB colour; save it as a PNG or JPEG"
            ));
        }
        let mut files = [const { None }; 6];
        let mut first: Option<(&str, u32, u32)> = None;
        for (slot, path) in named.iter().enumerate() {
            let Some(path) = path else { continue };
            let bytes = crate::cook::source_path::checked(root, path)
                .and_then(std::fs::read)
                .map_err(|e| format!("map '{path}': {e}"))?;
            let (w, h) = texture::size(&bytes)
                .ok_or_else(|| format!("map '{path}' is not an image the cook reads"))?;
            let &mut (of, w0, h0) = first.get_or_insert((path, w, h));
            // One shape, but for the texel a smaller size is rounded by.
            let [a, b] = [u64::from(w) * u64::from(h0), u64::from(w0) * u64::from(h)];
            if a.abs_diff(b) > u64::from(w.max(h).max(w0).max(h0)) {
                return Err(format!(
                    "map '{path}' is {w} by {h} and '{of}' {w0} by {h0}: the maps of a surface have one shape"
                ));
            }
            files[slot] = Some(bytes);
        }
        Ok(Self {
            size: input.size.map(|s| glam::Vec2::new(s.x, s.y)),
            green_down: input.normal_green == Some(NormalGreen::Down),
            files,
        })
    }

    /// What `map` is composed from.
    fn of(&self, map: Map) -> Composed<'_> {
        Composed {
            map,
            green_down: self.green_down,
            parts: (Self::parts(map).iter())
                .map(|&i| self.files[i].as_deref())
                .collect(),
        }
    }
}

/// One map and the encoded images it is composed from.
struct Composed<'a> {
    map: Map,
    green_down: bool,
    parts: Vec<Option<&'a [u8]>>,
}

impl<'a> Composed<'a> {
    fn write(&self, out: &mut Vec<u8>) {
        out.push(u8::from(self.green_down));
        for part in &self.parts {
            let part = part.unwrap_or_default();
            out.extend_from_slice(&(part.len() as u64).to_le_bytes());
            out.extend_from_slice(part);
        }
    }

    fn parse(map: Map, bytes: &'a [u8]) -> Option<Self> {
        let (&green_down, mut rest) = bytes.split_first()?;
        let mut parts = Vec::new();
        for _ in Images::parts(map) {
            let (len, after) = rest.split_first_chunk::<8>()?;
            let (part, after) = after.split_at_checked(u64::from_le_bytes(*len) as usize)?;
            rest = after;
            parts.push((!part.is_empty()).then_some(part));
        }
        Some(Self {
            map,
            green_down: green_down != 0,
            parts,
        })
    }

    /// The map's size: its colour's, or its largest image's.
    fn size(&self) -> (u32, u32) {
        let mut sizes = self.parts.iter().flatten().filter_map(|b| texture::size(b));
        let size = match self.map {
            Map::Color => sizes.next(),
            _ => sizes.max_by_key(|s| s.0),
        };
        size.unwrap_or((PLAIN, PLAIN))
    }

    fn image(&self) -> Result<texture::Image, String> {
        let (width, height) = self.size();
        let texels = width as usize * height as usize;
        // Channel `c` of image `part`, at the map's size.
        let channel = |part: usize, c: usize| -> Result<Option<Vec<u8>>, String> {
            let Some(bytes) = self.parts[part] else {
                return Ok(None);
            };
            let image = texture::decode(bytes)?;
            let plane = image.rgba.iter().skip(c).step_by(4).copied().collect();
            if (image.width, image.height) == (width, height) {
                return Ok(Some(plane));
            }
            let plane = image::GrayImage::from_raw(image.width, image.height, plane)
                .expect("a texel a pixel");
            let filter = image::imageops::FilterType::Triangle;
            Ok(Some(
                image::imageops::resize(&plane, width, height, filter).into_raw(),
            ))
        };
        let mut rgba = match (self.map, self.parts[0]) {
            (Map::Color | Map::Normal, Some(bytes)) => texture::decode(bytes)?.rgba,
            (Map::Normal, None) => [128, 128, 255, 255].repeat(texels),
            _ => [255, 255, 0, 255].repeat(texels),
        };
        let mut set = |c: usize, plane: Option<Vec<u8>>| {
            for (p, v) in rgba
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(plane.into_iter().flatten())
            {
                p[c] = v;
            }
        };
        match self.map {
            Map::Color => {
                let height = channel(1, 0)?;
                set(3, Some(height.unwrap_or_else(|| vec![255; texels])));
            }
            Map::Normal => {
                set(3, Some(vec![255; texels]));
                if self.green_down {
                    for p in rgba.as_chunks_mut::<4>().0 {
                        p[1] = 255 - p[1];
                    }
                }
            }
            Map::Orm => {
                for c in 0..3 {
                    set(c, channel(c, c)?);
                }
            }
        }
        Ok(texture::Image {
            width,
            height,
            rgba,
        })
    }
}

/// A map as a model's image: this mark, the generator, the map, its size, the declaration it is
/// of, if any, and what it is made of: parameters and the look's shape language, or images. Nothing
/// is made until [`texture::decode`] reads it, so an unchanged model's cook makes no maps.
pub(crate) const PACK: &[u8; 8] = b"og-surf\0";

pub(crate) fn pack(id: Option<&str>, recipe: &Recipe, form: Form, map: Map) -> Vec<u8> {
    // The declaration's own maps are the ground's too, and never drawn.
    let drawn = matches!(recipe, Recipe::Made(desc) if og_generation::drawn(desc.pattern, form));
    let (id, simplicity) = match drawn {
        true => (None, form.simplicity),
        false => (id, 0.0),
    };
    let mut out = PACK.to_vec();
    out.extend_from_slice(&generator().to_le_bytes());
    out.push(map as u8);
    let (width, height) = match recipe {
        Recipe::Made(desc) => (desc.side, desc.side),
        Recipe::Images(images) => images.of(map).size(),
    };
    out.extend_from_slice(&width.to_le_bytes());
    out.extend_from_slice(&height.to_le_bytes());
    let id = id.unwrap_or_default();
    out.extend_from_slice(&(id.len() as u32).to_le_bytes());
    out.extend_from_slice(id.as_bytes());
    match recipe {
        Recipe::Made(desc) => {
            out.push(0);
            out.extend_from_slice(&simplicity.to_le_bytes());
            out.extend(wire::encode_value(&**desc));
        }
        Recipe::Images(images) => {
            out.push(1);
            images.of(map).write(&mut out);
        }
    }
    out
}

struct Packed<'a> {
    map: Map,
    size: (u32, u32),
    /// The declaration's id; empty: none.
    id: &'a str,
    images: bool,
    body: &'a [u8],
}

fn packed(bytes: &[u8]) -> Option<Packed<'_>> {
    let (_, rest) = bytes.strip_prefix(PACK)?.split_first_chunk::<8>()?;
    let (&map, rest) = rest.split_first()?;
    let (width, rest) = rest.split_first_chunk::<4>()?;
    let (height, rest) = rest.split_first_chunk::<4>()?;
    let (len, rest) = rest.split_first_chunk::<4>()?;
    let (id, rest) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
    let (&images, body) = rest.split_first()?;
    Some(Packed {
        map: *Map::ALL.get(usize::from(map))?,
        size: (u32::from_le_bytes(*width), u32::from_le_bytes(*height)),
        id: std::str::from_utf8(id).ok()?,
        images: images != 0,
        body,
    })
}

pub(crate) fn pack_size(bytes: &[u8]) -> Option<(u32, u32)> {
    packed(bytes).map(|p| p.size)
}

/// The declaration's own output a [`PACK`]'s colour or normal is, for an
/// opaque material to draw from in place of a copy: its colour's alpha is
/// height. A model's roughness is never it, as it holds the normal's spread.
pub(crate) fn declared(bytes: &[u8]) -> Option<String> {
    let p = packed(bytes)?;
    (p.map != Map::Orm && !p.id.is_empty()).then(|| p.map.output(p.id))
}

/// Decodes a [`PACK`]. A model's colour is opaque: the height in its alpha
/// is a terrain's.
pub(crate) fn decode_pack(bytes: &[u8]) -> Result<texture::Image, String> {
    let p = packed(bytes).ok_or("a truncated surface pack")?;
    let mut image = if p.images {
        let composed = Composed::parse(p.map, p.body).ok_or("a truncated surface pack")?;
        composed.image()?
    } else {
        let (simplicity, desc) =
            (p.body.split_first_chunk::<8>()).ok_or("a truncated surface pack")?;
        let form = Form {
            simplicity: f64::from_le_bytes(*simplicity),
            ..Form::LIFE
        };
        let desc = wire::decode(Some(desc), "desc")?;
        p.map.image(&og_generation::surface(&desc, form)?)
    };
    for p in image.rgba.as_chunks_mut::<4>().0 {
        p[3] = 255;
    }
    Ok(image)
}

pub(crate) fn derived() -> BTreeMap<String, String> {
    [Map::Normal, Map::Orm]
        .map(|m| (m.suffix().into(), "texture".into()))
        .into()
}

/// One declaration's recipe, and the maps made of parameters, once for its three outputs.
struct Surface {
    recipe: Recipe,
    made: OnceLock<Result<SurfaceMaps, String>>,
}

impl Surface {
    fn image(&self, map: Map) -> Result<texture::Image, String> {
        match &self.recipe {
            Recipe::Made(desc) => {
                let made = self
                    .made
                    .get_or_init(|| og_generation::surface(desc, Form::LIFE));
                Ok(map.image(made.as_ref().map_err(Clone::clone)?))
            }
            Recipe::Images(images) => images.of(map).image(),
        }
    }
}

fn plan<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let read = (s.input::<SurfaceInput>())
        .and_then(|input| Recipe::read(input, &crate::cook::assets_root(s)));
    let surface = match read {
        Ok(recipe) => Arc::new(Surface {
            recipe,
            made: OnceLock::new(),
        }),
        Err(e) => {
            state.early_errors.push((s.rel.clone(), "surface", e));
            return;
        }
    };
    for map in Map::ALL {
        let name = map.output(&s.rel);
        let mut images = Vec::new();
        if let Recipe::Images(i) = &surface.recipe {
            i.of(map).write(&mut images);
        }
        let st = stamp(
            &[Area::Texture],
            &[
                &hash,
                name.as_bytes(),
                cx.tex_desc.as_bytes(),
                &generator().to_le_bytes(),
                &images,
            ],
        );
        outs.push((
            name,
            format::Texture::NAME,
            st,
            Box::new(MapJob {
                source: s,
                surface: surface.clone(),
                map,
            }),
        ));
    }
}

struct MapJob<'a> {
    source: &'a Source,
    surface: Arc<Surface>,
    map: Map,
}

impl Job for MapJob<'_> {
    fn cook(&self, p: &Planned, ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let image = (self.surface.image(self.map))
            .map_err(|e| CookError(format!("{}: {e}", self.source.rel)))?;
        let mut options = ex.options.texture.clone();
        let (kind, what) = match self.map {
            Map::Color => {
                options.height_alpha = true;
                (format::kind::COLOR, "colour and height")
            }
            Map::Normal => (format::kind::NORMAL, "normal"),
            Map::Orm => (format::kind::LINEAR, "occlusion, roughness and metalness"),
        };
        let bytes = texture::cook(&image, kind, &options, p.stamp)?;
        let (width, height) = (image.width, image.height);
        Ok((bytes, vec![format!("{what}, {width} by {height} px")]))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(&self.source.bytes, true)
    }
}

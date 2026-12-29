//! A material's maps from `og.procgen.surface`'s generator (`file.surface`): the colour as the
//! declaration's own texture, `#normal` and `#orm` beside it; and as the images of a
//! `file.model`'s material ([`pack`]).
use super::*;
use og_api::wire::{self, SurfaceDesc, SurfaceMaps};
use og_author::source_schemas::procedural::SurfaceInput;
use og_core::form::Form;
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

/// A map as a model's image: this mark, the generator, the map, its
/// parameters, the look's shape language and the declaration they are of, if
/// any. Nothing is made until [`texture::decode`] reads it, so an
/// unchanged model's cook makes no maps.
pub(crate) const PACK: &[u8; 8] = b"og-surf\0";

pub(crate) fn pack(id: Option<&str>, desc: &SurfaceDesc, form: Form, map: Map) -> Vec<u8> {
    // The declaration's own maps are the ground's too, and never drawn.
    let drawn = og_generation::drawn(desc.pattern, form);
    let (id, simplicity) = match drawn {
        true => (None, form.simplicity),
        false => (id, 0.0),
    };
    let mut out = PACK.to_vec();
    out.extend_from_slice(&generator().to_le_bytes());
    out.push(map as u8);
    out.extend_from_slice(&desc.side.to_le_bytes());
    let id = id.unwrap_or_default();
    out.extend_from_slice(&(id.len() as u32).to_le_bytes());
    out.extend_from_slice(id.as_bytes());
    out.extend_from_slice(&simplicity.to_le_bytes());
    out.extend(wire::encode_value(desc));
    out
}

/// A [`PACK`]'s map, side, declaration (empty: none), the form it is drawn in
/// and parameters.
fn packed(bytes: &[u8]) -> Option<(Map, u32, &str, Form, &[u8])> {
    let (_, rest) = bytes.strip_prefix(PACK)?.split_first_chunk::<8>()?;
    let (&map, rest) = rest.split_first()?;
    let (side, rest) = rest.split_first_chunk::<4>()?;
    let (len, rest) = rest.split_first_chunk::<4>()?;
    let (id, rest) = rest.split_at_checked(u32::from_le_bytes(*len) as usize)?;
    let (simplicity, desc) = rest.split_first_chunk::<8>()?;
    let form = Form {
        simplicity: f64::from_le_bytes(*simplicity),
        ..Form::LIFE
    };
    let map = *Map::ALL.get(usize::from(map))?;
    Some((
        map,
        u32::from_le_bytes(*side),
        std::str::from_utf8(id).ok()?,
        form,
        desc,
    ))
}

pub(crate) fn pack_size(bytes: &[u8]) -> Option<(u32, u32)> {
    packed(bytes).map(|(_, side, ..)| (side, side))
}

/// The declaration's own output a [`PACK`]'s colour or normal is, for an
/// opaque material to draw from in place of a copy: its colour's alpha is
/// height. A model's roughness is never it, as it holds the normal's spread.
pub(crate) fn declared(bytes: &[u8]) -> Option<String> {
    let (map, _, id, ..) = packed(bytes)?;
    (map != Map::Orm && !id.is_empty()).then(|| map.output(id))
}

/// Decodes a [`PACK`]. A model's colour is opaque: the height in its alpha
/// is a terrain's.
pub(crate) fn decode_pack(bytes: &[u8]) -> Result<texture::Image, String> {
    let (map, _, _, form, desc) = packed(bytes).ok_or("a truncated surface pack")?;
    let desc = wire::decode(Some(desc), "desc")?;
    let mut image = map.image(&og_generation::surface(&desc, form)?);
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

/// The maps of one declaration, made once for its three outputs.
struct Surface {
    desc: SurfaceDesc,
    maps: OnceLock<Result<SurfaceMaps, String>>,
}

impl Surface {
    fn maps(&self) -> Result<&SurfaceMaps, String> {
        self.maps
            .get_or_init(|| og_generation::surface(&self.desc, Form::LIFE))
            .as_ref()
            .map_err(Clone::clone)
    }
}

fn plan<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let surface = match s.input::<SurfaceInput>() {
        Ok(SurfaceInput(desc)) => Arc::new(Surface {
            desc: desc.into_inner(),
            maps: OnceLock::new(),
        }),
        Err(e) => {
            state.early_errors.push((s.rel.clone(), "surface", e));
            return;
        }
    };
    for map in Map::ALL {
        let name = map.output(&s.rel);
        let st = stamp(
            &[Area::Texture],
            &[
                &hash,
                name.as_bytes(),
                cx.tex_desc.as_bytes(),
                &generator().to_le_bytes(),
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
        let maps =
            (self.surface.maps()).map_err(|e| CookError(format!("{}: {e}", self.source.rel)))?;
        let mut options = ex.options.texture.clone();
        let (kind, what) = match self.map {
            Map::Color => {
                options.height_alpha = true;
                (format::kind::COLOR, "colour and height")
            }
            Map::Normal => (format::kind::NORMAL, "normal"),
            Map::Orm => (format::kind::LINEAR, "occlusion, roughness and metalness"),
        };
        let bytes = texture::cook(&self.map.image(maps), kind, &options, p.stamp)?;
        let side = maps.side;
        Ok((bytes, vec![format!("{what}, {side} by {side} px")]))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(&self.source.bytes, true)
    }
}

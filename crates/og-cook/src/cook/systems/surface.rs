//! A material's maps from `og.procgen.surface`'s generator (`file.surface`): the colour as the
//! declaration's own texture, `#normal` and `#orm` beside it.
use super::*;
use og_api::wire::{SurfaceDesc, SurfaceMaps};
use og_author::source_schemas::procedural::SurfaceInput;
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
enum Map {
    Color,
    Normal,
    Orm,
}

impl Map {
    const ALL: [Self; 3] = [Self::Color, Self::Normal, Self::Orm];

    fn suffix(self) -> &'static str {
        match self {
            Self::Color => "",
            Self::Normal => "normal",
            Self::Orm => "orm",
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
            .get_or_init(|| og_generation::surface(&self.desc))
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
        let name = match map.suffix() {
            "" => s.rel.clone(),
            suffix => format!("{}#{suffix}", s.rel),
        };
        let st = stamp(
            &[Area::Texture],
            &[
                &hash,
                name.as_bytes(),
                cx.tex_desc.as_bytes(),
                include_bytes!("surface.rs"),
                include_bytes!("../../../../og-generation/src/surface.rs"),
                include_bytes!("../../../../og-generation/src/surface/solid.rs"),
                include_bytes!("../../../../og-core/src/noise.rs"),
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

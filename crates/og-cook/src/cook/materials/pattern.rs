//! A library material whose maps are made from a pattern rather than drawn:
//! `file.surface`'s, named by the material that wears them.
use og_api::wire::SurfaceDesc;

use crate::cook::source_schemas::world::materials::LibraryMaterial;
use crate::cook::surface::{self, Map};
use crate::cook::systems::district::parse::Material;

const URI: &str = "og-pattern/";

fn uri(name: &str, map: Map) -> String {
    format!("{URI}{map:?}/{name}")
}

/// Dresses `m` in the maps of its pattern, which it returns.
pub(super) fn wear(m: &mut LibraryMaterial) -> Result<Option<SurfaceDesc>, String> {
    let Some(desc) = m.pattern.take() else {
        return Ok(None);
    };
    let desc = desc.into_inner();
    let s = &mut m.surface;
    let refuse = |why: &str| Err(format!("material '{}': {why}", m.name));
    if [&s.map, &s.normal_map, &s.metalness_map, &s.ao_map]
        .iter()
        .any(|map| map.is_some())
        || m.brief.is_some()
        || m.generate.is_some()
    {
        return refuse("`pattern` brings every map; leave out the maps, brief and generate");
    }
    if m.tile.is_some() {
        return refuse("a pattern's `size` is its tile; leave out `tile`");
    }
    if desc.cut.is_some() {
        return refuse("a library's pattern repeats; leave out its `cut`");
    }
    let orm = uri(&m.name, Map::Orm);
    s.map = Some(uri(&m.name, Map::Color));
    s.normal_map = Some(uri(&m.name, Map::Normal));
    s.metalness_map = Some(orm.clone());
    s.ao_map = Some(orm);
    s.metalness.get_or_insert(1.0);
    m.tile = Some(desc.size.as_dvec2().to_array());
    Ok(Some(desc))
}

/// The image `path` names, if it is one of `m`'s pattern.
pub(crate) fn image(path: &str, m: &Material) -> Option<Vec<u8>> {
    let desc = m.pattern.as_ref()?;
    let map = Map::ALL
        .into_iter()
        .find(|map| uri(&m.name, *map) == path)?;
    Some(surface::pack(
        None,
        &surface::Recipe::Made(Box::new(desc.clone())),
        m.form,
        map,
    ))
}

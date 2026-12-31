//! A `file.surface` as a model's material, and the stone a rock is of when
//! its part names no material.
use super::*;
use crate::cook::source_schemas::world::{geometry::Geometry, materials::Material, model as input};
use crate::cook::surface::{self, Map, Recipe};
use og_api::wire::{self, SurfaceDesc, SurfacePattern};
use og_shape::boolean::fracture::box_uv;

/// Where a surface's maps lie among a model's images: `og-surface/<map>/<id>`.
pub(super) const URI: &str = "og-surface/";
/// The stone's id: a declaration's has a module before it.
const STONE: &str = "stone";
/// What the ids of the surfaces props wear begin with.
pub(super) const STUFF: &str = "stuff/";

/// The surfaces a model's materials name, by id, with the stone's when a
/// part takes it.
#[derive(Clone, Default)]
pub(crate) struct Surfaces(BTreeMap<String, Recipe>);

impl Surfaces {
    /// The ids `model`'s materials name.
    pub(crate) fn named(model: &input::GeometryModel) -> impl Iterator<Item = &str> {
        model.items.iter().filter_map(|i| match &i.input {
            input::ItemInput::Material(m) => m.surface.as_ref().map(|s| s.id.as_str()),
            _ => None,
        })
    }

    pub(crate) fn insert(&mut self, id: &str, recipe: Recipe) {
        self.0.insert(id.into(), recipe);
    }

    /// With those the model wears that no declaration names: the stone, and
    /// what its props are made of.
    pub(super) fn with_own(mut self, model: &input::GeometryModel) -> Result<Self, String> {
        let bare = |i: &input::Item| matches!(&i.input, input::ItemInput::Part(p) if p.material.is_none() && is_rock(&p.geometry));
        if model.items.iter().any(bare) {
            self.insert(STONE, Recipe::Made(Box::new(stone())));
        }
        for i in &model.items {
            if let input::ItemInput::Prop(p) = &i.input {
                let made = super::prop_model::surfaces(&i.name, p)?.into_iter();
                (self.0).extend(made.map(|(id, d)| (id, Recipe::Made(Box::new(d)))));
            }
        }
        Ok(self)
    }

    pub(super) fn images(
        &self,
        form: og_core::form::Form,
    ) -> impl Iterator<Item = (String, Vec<u8>)> {
        (self.0.iter()).flat_map(move |(id, d)| {
            let own = id == STONE || id.starts_with(STUFF);
            let declared = (!own).then_some(id.as_str());
            Map::ALL.map(|m| (uri(id, m), surface::pack(declared, d, form, m)))
        })
    }

    /// The material `d` with its surface's maps, and the surface; one whose
    /// own maps have a `tile` lies as a surface of that size.
    pub(super) fn wear(
        &self,
        name: &str,
        d: &Material,
    ) -> Result<Option<(Material, SurfaceDesc)>, String> {
        let mapped = [&d.map, &d.normal_map, &d.metalness_map, &d.ao_map]
            .iter()
            .any(|m| m.is_some());
        let Some(id) = d.surface.as_ref().map(|s| s.id.as_str()) else {
            let Some([x, y]) = d.tile else {
                return Ok(None);
            };
            if !mapped {
                return Err(format!(
                    "material '{name}': `tile` is the size of its maps, and it has none"
                ));
            }
            if !(x > 0.0 && y > 0.0 && x.is_finite() && y.is_finite()) {
                return Err(format!("material '{name}': `tile` is above 0, in metres"));
            }
            let laid = repeating(glam::DVec2::new(x, y).as_vec2());
            let own = Material {
                tile: None,
                ..d.clone()
            };
            return Ok(Some((own, laid)));
        };
        if d.tile.is_some() {
            return Err(format!(
                "material '{name}': a `surface` has its own `size`; leave out `tile`"
            ));
        }
        if mapped {
            return Err(format!(
                "material '{name}': `surface` brings every map; leave out map, normalMap, metalnessMap and aoMap"
            ));
        }
        let laid = match self.of(id)? {
            Recipe::Made(desc) => (**desc).clone(),
            Recipe::Images(images) => repeating(images.size.ok_or_else(|| {
                format!(
                    "material '{name}': its surface '{id}' has no `size`; give it there, the metres one repeat of its maps covers"
                )
            })?),
        };
        Ok(Some((dress(d, id), laid)))
    }

    /// `d` with the maps of the surface `id`.
    pub(super) fn dressed(&self, d: &Material, id: &str) -> Result<Material, String> {
        self.of(id).map(|_| dress(d, id))
    }

    pub(super) fn stone(&self) -> Result<(Material, SurfaceDesc), String> {
        self.of(STONE)
            .map(|_| (dress(&Material::default(), STONE), stone()))
    }

    fn of(&self, id: &str) -> Result<&Recipe, String> {
        self.0
            .get(id)
            .ok_or_else(|| format!("surface '{id}' was not read"))
    }
}

/// What lays maps of no recipe, one repeat every `size` metres.
fn repeating(size: glam::Vec2) -> SurfaceDesc {
    SurfaceDesc {
        size,
        ..Default::default()
    }
}

fn uri(id: &str, map: Map) -> String {
    format!("{URI}{map:?}/{id}")
}

fn dress(d: &Material, id: &str) -> Material {
    let orm = uri(id, Map::Orm);
    Material {
        surface: None,
        map: Some(uri(id, Map::Color)),
        normal_map: Some(uri(id, Map::Normal)),
        metalness_map: Some(orm.clone()),
        ao_map: Some(orm),
        metalness: d.metalness.or(Some(1.0)),
        ..d.clone()
    }
}

/// Weathered grey stone, two metres to the repeat: more than most stones are
/// across, so one shows no repeat.
fn stone() -> SurfaceDesc {
    SurfaceDesc {
        pattern: SurfacePattern::Stone,
        seed: 12,
        side: 1024,
        size: glam::Vec2::splat(2.0),
        relief: 0.03,
        color: wire::Color {
            r: 0.2,
            g: 0.19,
            b: 0.17,
        },
        weathering: 0.6,
        ..Default::default()
    }
}

/// Whether it is rock all through: its uvs are in metres, a facet at a time.
pub(super) fn is_rock(g: &Geometry) -> bool {
    all_of(g, |g| matches!(g, Geometry::RockGeometry(_)))
}

/// Whether its uvs are in metres already.
pub(super) fn in_metres(g: &Geometry) -> bool {
    all_of(g, |g| {
        matches!(g, Geometry::RockGeometry(_) | Geometry::SdfGeometry(_))
    })
}

fn all_of(g: &Geometry, is: fn(&Geometry) -> bool) -> bool {
    match g {
        Geometry::CsgGeometry(d) => all_of(&d.1.a.geometry, is),
        Geometry::MergeGeometries(d) => d.1.parts.iter().all(|p| all_of(&p.geometry, is)),
        g => is(g),
    }
}

/// `mesh` with a repeat of `d` every `size` metres.
pub(super) fn lay(mesh: Mesh, in_metres: bool, d: &SurfaceDesc) -> Mesh {
    if d.cut.is_some() {
        return mesh;
    }
    let mut out = if in_metres { mesh } else { project(&mesh) };
    for uv in &mut out.uvs {
        *uv = [uv[0] / d.size.x, uv[1] / d.size.y];
    }
    out
}

/// `mesh` with each triangle's uvs in metres along the axis it looks to most.
fn project(mesh: &Mesh) -> Mesh {
    let mut out = Mesh::default();
    let mut at = BTreeMap::new();
    for t in mesh.indices.as_chunks::<3>().0 {
        let p = t.map(|i| DVec3::from(glam::Vec3::from(mesh.positions[i as usize])));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        let a = n.abs();
        // As box_uv picks it.
        let axis = match (a.x >= a.y && a.x >= a.z, a.y >= a.z) {
            (true, _) => 0,
            (_, true) => 1,
            _ => 2,
        };
        for (&i, p) in t.iter().zip(p) {
            let next = out.positions.len() as u32;
            let new = *at.entry((i, axis)).or_insert(next);
            if new == next {
                let i = i as usize;
                out.positions.push(mesh.positions[i]);
                out.normals.extend(mesh.normals.get(i));
                out.colors.extend(mesh.colors.get(i));
                out.uvs.push(box_uv(p, n, 1.0));
            }
            out.indices.push(new);
        }
    }
    out
}

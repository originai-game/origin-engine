//! Checked model declarations enter the existing glTF writer directly.
use super::plant_model::Slot;
use super::skinned::Rest;
use super::*;
use crate::cook::formats::anim::pose_shapes::{self, PoseShapes};
use crate::cook::formats::geometry;
use crate::cook::formats::model::coats::{self, Coats};
use crate::cook::formats::sdf::Under;
use crate::cook::source_schemas::world::{geometry::Geometry, model as input};

/// Reads a model's image by its path.
pub(crate) type Read<'a> = dyn Fn(&str) -> Result<Vec<u8>, String> + 'a;

/// The model at `detail` of its triangles, a shape's own maps left out
/// without `read`, which reads the images under them.
pub(crate) fn build(
    input: &input::GeometryModel,
    individual: u32,
    (detail, read): (f64, Option<&Read<'_>>),
    form: og_core::form::Form,
    canopy: og_shape::generators::Canopy,
    models: &geometry::Models<'_>,
    surfaces: &super::worn::Surfaces,
) -> Result<Built, String> {
    let mut materials = Vec::new();
    // The surface each material wears, and the stone's material.
    let mut worn = BTreeMap::new();
    let mut stone = None;
    // The materials that parts paint over.
    let mut laid = std::collections::BTreeSet::new();
    let mut images = Vec::new();
    let mut material_index = BTreeMap::new();
    let mut nodes = Vec::new();
    let mut children: Vec<Vec<usize>> = Vec::new();
    let mut pivots = BTreeMap::new();
    let mut roots = Vec::new();
    let mut bin = Bin::default();
    let mut meshes = Vec::new();
    let mut written = BTreeMap::new();
    let mut drawn = 0;
    let mut planted = false;
    let mut skins = Vec::new();
    let mut lights = Vec::new();
    let mut poses = PoseShapes::default();
    let mut hair = (Coats::default(), Vec::<f32>::new());
    // The textures the plant paints, set once the authored images are
    // counted.
    let mut embedded = Vec::new();
    let add_node = |n: serde_json::Value,
                    parent: Option<usize>,
                    nodes: &mut Vec<serde_json::Value>,
                    children: &mut Vec<Vec<usize>>,
                    roots: &mut Vec<usize>| {
        nodes.push(n);
        children.push(Vec::new());
        let i = nodes.len() - 1;
        match parent {
            Some(p) => children[p].push(i),
            None => roots.push(i),
        }
        i
    };
    let add_skeleton = |rest: &[Rest],
                        nodes: &mut Vec<serde_json::Value>,
                        children: &mut Vec<Vec<usize>>,
                        roots: &mut Vec<usize>| {
        let first = nodes.len();
        for i in 0..rest.len() {
            let (n, parent) = super::skinned::joint(rest, i);
            add_node(n, parent.map(|p| first + p), nodes, children, roots);
        }
    };
    for item in &input.items {
        let name = &item.name;
        if name.is_empty() {
            return Err("a model item needs a name".into());
        }
        match &item.input {
            input::ItemInput::Material(m) => {
                if material_index.contains_key(name) {
                    return Err(format!("material '{name}' is defined twice"));
                }
                let made = match surfaces.wear(name, m)? {
                    Some((dressed, surface)) => {
                        worn.insert(materials.len(), surface);
                        super::surface::material(name, &dressed, &mut images, 0)?
                    }
                    None => super::surface::material(name, m, &mut images, 0)?,
                };
                materials.push(made);
                material_index.insert(name.clone(), materials.len() - 1);
            }
            input::ItemInput::Pivot(p) => {
                if pivots.contains_key(name) {
                    return Err(format!("pivot '{name}' is defined twice"));
                }
                let parent =
                    p.parent
                        .as_ref()
                        .map(|p| {
                            pivots.get(p).copied().ok_or_else(|| {
                                format!("'{p}' is not a pivot defined above '{name}'")
                            })
                        })
                        .transpose()?;
                let p = geometry::placement(p.transform.as_ref())?;
                if p.scale.min_element() <= 0.0 {
                    return Err(format!(
                        "pivot '{name}' needs positive scale (mirror a part, not a pivot)"
                    ));
                }
                let i = add_node(
                    node(name, &p),
                    parent,
                    &mut nodes,
                    &mut children,
                    &mut roots,
                );
                pivots.insert(name.clone(), i);
            }
            input::ItemInput::Part(p) => {
                let material = p
                    .material
                    .as_ref()
                    .map(|m| {
                        material_index.get(m).copied().ok_or_else(|| {
                            format!("'{m}' is not a material defined above part '{name}'")
                        })
                    })
                    .transpose()?;
                let rock = super::worn::is_rock(&p.geometry);
                let material = match (material, stone) {
                    (Some(m), _) => m,
                    (None, _) if !rock => usize::MAX,
                    (None, Some(m)) => m,
                    (None, None) => {
                        let (m, surface) = surfaces.stone()?;
                        materials.push(super::surface::material("stone", &m, &mut images, 0)?);
                        worn.insert(materials.len() - 1, surface);
                        *stone.insert(materials.len() - 1)
                    }
                };
                let pivot = p
                    .pivot
                    .as_ref()
                    .map(|p| {
                        pivots.get(p).copied().ok_or_else(|| {
                            format!("'{p}' is not a pivot defined above part '{name}'")
                        })
                    })
                    .transpose()?;
                let places = match &p.placements {
                    None => vec![(Placement::default(), Mirror::default())],
                    Some(places) => places
                        .iter()
                        .map(|p| {
                            Ok((
                                geometry::placement(p.transform.as_ref())?,
                                geometry::mirror(p.mirror.as_ref()),
                            ))
                        })
                        .collect::<Result<Vec<_>, String>>()?,
                };
                if places.is_empty() {
                    return Err(format!("part '{name}' needs a placement"));
                }
                let at = |e| format!("part '{name}': {e}");
                let (mut mesh, material) = match &p.geometry {
                    Geometry::SdfGeometry(d) if d.texels.is_some_and(|t| t > 0) => {
                        let beneath = (d.beneath.as_ref())
                            .map(|m| {
                                material_index.get(m).copied().ok_or_else(|| {
                                    format!("part '{name}': `beneath` is '{m}', which is not a material defined above it")
                                })
                            })
                            .transpose()?;
                        let under = |read, material| {
                            let [u, v] = d.uv_repeat.unwrap_or([1.0; 2]);
                            let size = match worn.get(&material) {
                                Some(s) if s.cut.is_none() => s.size,
                                _ => glam::Vec2::ONE,
                            };
                            let repeat = glam::Vec2::new(u, v) / size;
                            Under::of(materials.get(material), &images, repeat, read)
                        };
                        let under = read
                            .map(|read| {
                                let mut all = vec![under(read, material)?];
                                if let Some(b) = beneath {
                                    let color = |m| super::surface::color(materials.get(m));
                                    if color(material) != glam::Vec3::ONE {
                                        return Err("with `beneath`, its material's `color` would tint both: leave it white and colour it in `paint`".into());
                                    }
                                    all.push(Under { tint: color(b), ..under(read, b)? });
                                }
                                Ok(all)
                            })
                            .transpose()
                            .map_err(at)?;
                        let made = crate::cook::formats::sdf::make(d, detail, under.as_deref())
                            .map_err(at)?;
                        let own = match &made.maps {
                            Some(maps) => super::surface::paint(
                                name,
                                maps,
                                material,
                                &mut materials,
                                &mut embedded,
                                &mut bin,
                            )?,
                            None => material,
                        };
                        laid.extend([material].into_iter().chain(beneath));
                        (made.mesh, own)
                    }
                    g => (
                        geometry::build_at(g, models, (detail, form)).map_err(at)?,
                        material,
                    ),
                };
                if let Some(surface) = worn.get(&material) {
                    let metres = super::worn::in_metres(&p.geometry);
                    mesh = super::worn::lay(mesh, metres, surface);
                }
                drawn += mesh.triangle_count() * places.len();
                for (k, (p, m)) in places.iter().enumerate() {
                    let mirrors = m.x || m.y || m.z || p.scale.min_element() < 0.0;
                    let (geo, local) = if mirrors {
                        let baked = og_shape::generators::merge(&[og_shape::generators::Part {
                            mesh: &mesh,
                            placement: *p,
                            mirror: *m,
                        }])?;
                        (std::borrow::Cow::Owned(baked), Placement::default())
                    } else {
                        if p.scale.min_element() == 0.0 {
                            return Err(format!("part '{name}' has a singular placement"));
                        }
                        (std::borrow::Cow::Borrowed(&mesh), *p)
                    };
                    let key = (geo.bits(), material);
                    let mi = *written.entry(key).or_insert_with(|| {
                        meshes.push(write_mesh(&mut bin, name, &geo, material));
                        meshes.len() - 1
                    });
                    let label = if places.len() == 1 {
                        name.clone()
                    } else {
                        format!("{name}[{k}]")
                    };
                    let mut n = node(&label, &local);
                    n["mesh"] = mi.into();
                    add_node(n, pivot, &mut nodes, &mut children, &mut roots);
                }
            }
            input::ItemInput::Plant(p) => {
                if planted {
                    return Err("a model grows one plant (its wind is the model's)".into());
                }
                planted = true;
                let (n, d) = super::plant_model::cook(
                    name,
                    (p, individual),
                    models,
                    &material_index,
                    detail,
                    (canopy, form),
                    super::plant_model::Out {
                        bin: &mut bin,
                        materials: &mut materials,
                        meshes: &mut meshes,
                        nodes: &mut nodes,
                        children: &mut children,
                        embedded: &mut embedded,
                    },
                )?;
                drawn += d;
                add_node(n, None, &mut nodes, &mut children, &mut roots);
            }
            input::ItemInput::Prop(p) => {
                let placed = super::prop_model::write(
                    name,
                    p,
                    (detail, form),
                    &material_index,
                    &worn,
                    surfaces,
                    super::prop_model::Out {
                        bin: &mut bin,
                        materials: &mut materials,
                        images: &mut images,
                        meshes: &mut meshes,
                        lights: &mut lights,
                    },
                )?;
                drawn += placed.drawn;
                let mut root = None;
                let mut levels = placed.levels.into_iter();
                for mut n in std::iter::once(placed.root).chain(placed.children) {
                    let mut ids = Vec::new();
                    for mesh in levels.next().unwrap_or_default() {
                        nodes.push(serde_json::json!({ "mesh": mesh }));
                        children.push(Vec::new());
                        ids.push(nodes.len() - 1);
                    }
                    if !ids.is_empty() {
                        n["extensions"][super::MSFT_LOD] = serde_json::json!({ "ids": ids });
                    }
                    let at = add_node(n, root, &mut nodes, &mut children, &mut roots);
                    root = root.or(Some(at));
                }
            }
            input::ItemInput::Creature(c) => {
                let grown = super::creature_model::grow(name, c)?;
                let rest: Vec<Rest> = grown
                    .skeleton
                    .iter()
                    .map(|j| (j.name.as_str(), j.parent, j.head))
                    .collect();
                let first = nodes.len();
                add_skeleton(&rest, &mut nodes, &mut children, &mut roots);
                skins.push(super::skinned::skin(name, &rest, first, &mut bin));
                meshes.push(super::creature_model::mesh(
                    name,
                    &grown,
                    &c.1,
                    &material_index,
                    &mut materials,
                    &mut embedded,
                    &mut bin,
                )?);
                drawn += grown
                    .parts
                    .iter()
                    .map(|p| p.mesh.triangle_count())
                    .sum::<usize>();
                let mut n = node(name, &Placement::default());
                n["mesh"] = (meshes.len() - 1).into();
                n["skin"] = (skins.len() - 1).into();
                add_node(n, None, &mut nodes, &mut children, &mut roots);
            }
            input::ItemInput::Human(h) => {
                let grown = super::human_model::grow(name, h)?;
                let rest: Vec<Rest> = grown
                    .bones
                    .iter()
                    .map(|b| (b.name.as_str(), b.parent, b.head))
                    .collect();
                let first = nodes.len();
                add_skeleton(&rest, &mut nodes, &mut children, &mut roots);
                skins.push(super::skinned::skin(name, &rest, first, &mut bin));
                let mut look = super::human_model::look(name, h, &grown, &material_index)?;
                super::human_model::paint(
                    name,
                    &grown,
                    h,
                    &mut look,
                    &mut materials,
                    &mut embedded,
                    &mut bin,
                )?;
                super::human_model::usual(
                    name,
                    h,
                    &material_index,
                    &mut look,
                    &mut materials,
                    &mut embedded,
                    &mut bin,
                )?;
                super::human_model::thin(name, &mut look, &mut materials);
                super::human_model::coats(
                    name,
                    h,
                    &grown,
                    first,
                    &look,
                    &mut materials,
                    &mut hair,
                )?;
                let mut worn = Vec::with_capacity(h.wear.len());
                for (d, w) in h.wear.iter().zip(&grown.worn) {
                    let known = &material_index;
                    worn.push(super::human_wear::look(
                        name,
                        d,
                        w,
                        known,
                        &mut materials,
                        &mut embedded,
                        &mut bin,
                    )?);
                }
                super::human_model::pose_table(&grown, first, meshes.len(), &mut poses);
                let parts = super::human_model::meshes(name, &grown, &look, &worn, &mut bin)?;
                for (i, mut mesh) in parts.into_iter().enumerate() {
                    use crate::cook::source_schemas::world::model::wear::GarmentInput;
                    // Head, body and hands precede wear in the generated model.
                    let item = i.checked_sub(3).and_then(|k| h.wear.get(k));
                    mesh["extras"]["ogWear"] = match item.map(|g| &g.input) {
                        Some(GarmentInput::Top(_)) => "top",
                        Some(GarmentInput::Bottom(_)) => "bottom",
                        Some(GarmentInput::Shoes(_)) | None => "rigid",
                    }
                    .into();
                    if let Some(g) = item {
                        mesh["extras"]["ogFabric"] = super::human_wear::fabric(g).into();
                    }
                    let mut n = serde_json::json!({ "name": mesh["name"] });
                    n["mesh"] = meshes.len().into();
                    n["skin"] = (skins.len() - 1).into();
                    meshes.push(mesh);
                    add_node(n, None, &mut nodes, &mut children, &mut roots);
                }
                let worn = grown.worn.iter().flat_map(|w| &w.parts);
                drawn += grown
                    .parts
                    .iter()
                    .chain(worn)
                    .map(|p| p.mesh.triangle_count())
                    .sum::<usize>();
            }
        }
    }
    if meshes.is_empty() {
        return Err(
            "a model needs at least one part, a prop, a plant, a creature or a human".into(),
        );
    }
    for m in &mut meshes {
        for p in m["primitives"].as_array_mut().into_iter().flatten() {
            if p["material"] == serde_json::json!(usize::MAX) {
                p.as_object_mut().expect("object").remove("material");
            }
        }
    }
    for (i, c) in children.iter().enumerate() {
        if !c.is_empty() {
            nodes[i]["children"] = serde_json::json!(c);
        }
    }
    let mut json = serde_json::json!({"asset":{"version":"2.0","generator":"og-cook file.model"},"scene":0,"scenes":[{"nodes":roots}],"nodes":nodes,"meshes":meshes});
    if !skins.is_empty() {
        json["skins"] = skins.into();
    }
    if !lights.is_empty() {
        json["extensions"][LIGHTS] = serde_json::json!({ "lights": lights });
    }
    if !materials.is_empty() {
        json["materials"] = materials.into();
    }
    if !images.is_empty() || !embedded.is_empty() {
        let (mut imgs, mut texs) = textures(&images);
        let mut seen = BTreeMap::new();
        for e in &embedded {
            let next = imgs.as_array().map_or(0, Vec::len);
            let at = *seen.entry(e.view).or_insert(next);
            if at == next {
                imgs.as_array_mut()
                    .expect("array")
                    .push(serde_json::json!({ "bufferView": e.view, "mimeType": "image/png" }));
                texs.as_array_mut()
                    .expect("array")
                    .push(serde_json::json!({ "source": at, "sampler": 0 }));
            }
            let m = &mut json["materials"][e.material];
            let texture = serde_json::json!({ "index": at });
            match e.slot {
                Slot::Colour => m["pbrMetallicRoughness"]["baseColorTexture"] = texture,
                Slot::Normal => m["normalTexture"] = texture,
                Slot::Leaf => m["pbrMetallicRoughness"]["metallicRoughnessTexture"] = texture,
                Slot::Finish => {
                    m["pbrMetallicRoughness"]["metallicRoughnessTexture"] = texture.clone();
                    m["occlusionTexture"] = texture;
                }
            }
        }
        json["images"] = imgs;
        json["textures"] = texs;
        json["samplers"] = serde_json::json!([{"wrapS":10497,"wrapT":10497}]);
    }
    if !poses.joints.is_empty() {
        json["extensions"][pose_shapes::EXTENSION] =
            serde_json::to_value(&poses).map_err(|e| e.to_string())?;
    }
    if let (mut table, data) = hair
        && !table.coats.is_empty()
    {
        table.data = bin.add(
            bytemuck::cast_slice(&data),
            None,
            serde_json::json!({ "componentType": 5126, "count": data.len(), "type": "SCALAR" }),
        );
        json["extensions"][coats::EXTENSION] =
            serde_json::to_value(&table).map_err(|e| e.to_string())?;
    }
    // A material whose every part paints its own maps over it draws nothing
    // itself, so its maps are not cooked.
    let drawn_with = |m: usize| {
        (json["meshes"].as_array().into_iter().flatten())
            .flat_map(|mesh| mesh["primitives"].as_array().into_iter().flatten())
            .any(|p| p["material"] == m)
    };
    for m in laid
        .into_iter()
        .filter(|m| !drawn_with(*m))
        .collect::<Vec<_>>()
    {
        super::surface::strip(&mut json["materials"][m]);
    }
    let used = extensions_used(&json);
    if !used.is_empty() {
        json["extensionsUsed"] = used.into();
    }
    Ok(Built { json, bin, drawn })
}

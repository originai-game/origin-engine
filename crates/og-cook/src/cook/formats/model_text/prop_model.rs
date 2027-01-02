//! A `file.model` prop as glTF: og-shape makes what `og.procgen.prop`
//! describes, and this writes a node for what stands still and one at the
//! hinge of each thing that opens, a primitive a slot, each in the textures of
//! its stuff unless a material is named for it, and the lights it gives. Each
//! mesh has coarser levels (`MSFT_lod`), made again with fewer segments and
//! without what is too fine: reducing a mesh of many loose members stops at
//! the members.
use super::worn::Surfaces;
use super::*;
use crate::cook::formats::geometry;
use crate::cook::source_schemas::{desc::Desc, world::materials::Material, world::model as input};
use og_api::wire::{PropDesc, SurfaceDesc};
use og_core::form::Form;
use og_generation::stuff_look;
use og_shape::generators::prop::{self as shape, Made, stuff};
use std::collections::btree_map::Entry;

type Item = Desc<PropDesc, input::PropLook>;

/// What a slot wears: its material, and metres to a repeat of its textures.
struct Dress {
    material: usize,
    repeat: Option<glam::Vec2>,
    /// How much its colour was raised for the vertex colours to stay under 1;
    /// none for a material of the game's own.
    raised: Option<f32>,
}

/// Its coarser levels: segments over the full level's, members left out by
/// their share of it, and how far it strays from the full one, in metres and
/// shares of its size.
const LEVELS: [(f64, f64, f64, f64); 2] = [(0.4, 0.0, 0.003, 0.003), (0.15, 0.05, 0.004, 0.02)];

/// What a prop is written into, shared with the model's other items.
pub(super) struct Out<'a> {
    pub bin: &'a mut Bin,
    pub materials: &'a mut Vec<serde_json::Value>,
    pub images: &'a mut Vec<String>,
    pub meshes: &'a mut Vec<serde_json::Value>,
    pub lights: &'a mut Vec<serde_json::Value>,
}

pub(super) fn make(name: &str, p: &Item, detail: f64, form: Form) -> Result<Made, String> {
    let mut d = og_generation::prop_desc(p.0.clone());
    d.form = form;
    d.detail = (d.detail * detail).max(0.1);
    shape::prop(&d).map_err(|e| format!("prop '{name}': {e}"))
}

/// The surfaces its stuffs wear, by the ids their materials name.
pub(super) fn surfaces(name: &str, p: &Item) -> Result<Vec<(String, SurfaceDesc)>, String> {
    let old = p.0.wear >= 0.5;
    Ok(make(name, p, 1.0, Form::LIFE)?
        .finishes
        .iter()
        .filter(|f| !p.1.materials.contains_key(f.slot))
        .filter_map(|f| Some((id(f.stuff, old), stuff_look(f.stuff).surface(old)?.0)))
        .collect())
}

fn id(s: stuff::Stuff, old: bool) -> String {
    let age = if old { "old" } else { "new" };
    format!("{}{s:?}-{age}", super::worn::STUFF)
}

/// The prop's node, its children (what moves and what shines), and the meshes
/// of the coarser levels of the root and of each child.
pub(super) struct Placed {
    pub root: serde_json::Value,
    pub children: Vec<serde_json::Value>,
    pub drawn: usize,
    pub levels: Vec<Vec<usize>>,
}

pub(super) fn write(
    name: &str,
    p: &Item,
    (detail, form): (f64, Form),
    named: &BTreeMap<String, usize>,
    worn: &BTreeMap<usize, SurfaceDesc>,
    surfaces: &Surfaces,
    out: Out<'_>,
) -> Result<Placed, String> {
    let look = &p.1;
    let mut made = make(name, p, detail, form)?;
    // Whether nothing of it moves, in its coarser levels too.
    let mut coarse_still = false;
    // The piece asked for: all of it, what stands still, or one move.
    let piece = match look.piece.as_deref() {
        None => None,
        Some("still") => Some(None),
        Some(want) => Some(Some(
            made.moves
                .iter()
                .position(|m| m.name == want)
                .ok_or_else(|| {
                    let has: Vec<&str> = made.moves.iter().map(|m| m.name.as_str()).collect();
                    format!(
                        "prop '{name}' has no piece '{want}'; it has {}",
                        ["still"]
                            .into_iter()
                            .chain(has)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })?,
        )),
    };
    if let Some(slot) = look
        .materials
        .keys()
        .find(|s| !made.finishes.iter().any(|f| f.slot == *s))
    {
        let has: Vec<&str> = made.finishes.iter().map(|f| f.slot).collect();
        return Err(format!(
            "prop '{name}' has no slot '{slot}'; it has {}",
            has.join(", ")
        ));
    }
    // A move without parts of its own wears those of another.
    let moves = made.moves.clone();
    let parts_of = |i: usize| moves[i].like.unwrap_or(i);
    if let Some(of) = piece {
        made.parts.retain(|p| p.on == of.map(parts_of));
    }
    // The slot each is worn as, and what its colours are times there.
    let joins = if look.joined.unwrap_or(false) {
        made.parts.iter_mut().for_each(|p| p.on = None);
        coarse_still = true;
        joined(&mut made, look, form)
    } else {
        BTreeMap::new()
    };
    let worn_as = |slot| joins.get(slot).copied().unwrap_or((slot, glam::Vec3::ONE));
    let boarded = |m: &mut Made| {
        (m.parts.iter_mut())
            .filter(|p| p.slot == stuff::FACE && worn_as(p.slot).0 != p.slot)
            .for_each(|p| board(&mut p.mesh));
    };
    boarded(&mut made);
    let mut dresses = BTreeMap::new();
    for f in &made.finishes {
        let parts = || made.parts.iter().filter(|p| worn_as(p.slot).0 == f.slot);
        if parts().next().is_none() {
            continue;
        }
        let dress = match look.materials.get(f.slot) {
            Some(m) => {
                let material = *named.get(m).ok_or_else(|| {
                    format!("'{m}' is not a material defined above prop '{name}'")
                })?;
                Dress {
                    material,
                    repeat: worn.get(&material).map(|d| d.size),
                    raised: None,
                }
            }
            None => {
                let raised = parts()
                    .flat_map(|p| p.mesh.colors.iter().map(move |c| (c, worn_as(p.slot).1)))
                    .flat_map(|(c, by)| [c[0] * by.x, c[1] * by.y, c[2] * by.z])
                    .fold(1.0_f32, f32::max);
                own(
                    name,
                    p,
                    (f, form),
                    raised,
                    surfaces,
                    out.materials,
                    out.images,
                )?
            }
        };
        dresses.insert(f.slot, dress);
    }
    let steps = if coarse_still {
        &LEVELS[1..]
    } else {
        &LEVELS[..]
    };
    let mut coarser = Vec::with_capacity(steps.len());
    for &(segments, least, ..) in steps {
        let mut d = og_generation::prop_desc(p.0.clone());
        d.detail = (d.detail * detail * segments).max(0.1);
        d.least = least;
        d.form = form;
        let mut level = shape::prop(&d).map_err(|e| format!("prop '{name}': {e}"))?;
        if coarse_still {
            level.parts.iter_mut().for_each(|p| p.on = None);
        }
        boarded(&mut level);
        coarser.push(level);
    }
    let span = made.size.max_element();
    // Level 0 is the full one.
    let mut mesh = |on: Option<usize>, label: &str, pivot: DVec3, level: usize| -> Option<usize> {
        let mut primitives = Vec::new();
        let mut slots = Vec::new();
        for part in made.parts.iter().filter(|p| p.on == on) {
            let slot = worn_as(part.slot).0;
            if !slots.contains(&slot) {
                slots.push(slot);
            }
        }
        for slot in slots {
            let dress = &dresses[slot];
            let parts = || (made.parts.iter()).filter(|p| p.on == on && worn_as(p.slot).0 == slot);
            let mut m = og_shape::generators::Mesh::default();
            // What hangs from a line swings about it in the wind.
            let mut wind: Vec<[f32; 8]> = Vec::new();
            let mut seen = Vec::new();
            for part in parts() {
                if seen.contains(&part.slot) {
                    continue;
                }
                seen.push(part.slot);
                let by = worn_as(part.slot).1.extend(1.0).to_array();
                let of = match level.checked_sub(1) {
                    None => &made.parts,
                    Some(l) => &coarser[l].parts,
                };
                for p in of.iter().filter(|p| p.on == on && p.slot == part.slot) {
                    add(&mut m, &p.mesh, by);
                    if let Some(l) = made.line {
                        let still = if part.slot == l.slot { -0.05 } else { -1.0 };
                        wind.extend(p.mesh.positions.iter().map(|p| {
                            let y = l.at(p[0].into()) as f32;
                            [p[0], y, 0.0, still, 0.0, 0.0, 0.0, 0.0]
                        }));
                    }
                }
            }
            if m.indices.is_empty() {
                let Some(full) = parts().next() else {
                    continue;
                };
                m = speck(&full.mesh);
                if let Some(l) = made.line {
                    let of = |p: &[f32; 3]| {
                        [
                            p[0],
                            l.at(p[0].into()) as f32,
                            0.0,
                            -1.0,
                            0.0,
                            0.0,
                            0.0,
                            0.0,
                        ]
                    };
                    wind = m.positions.iter().map(of).collect();
                }
            }
            for p in &mut m.positions {
                *p = (DVec3::from(glam::Vec3::from(*p)) - pivot)
                    .as_vec3()
                    .to_array();
            }
            if let Some(d) = dress.repeat {
                for uv in &mut m.uvs {
                    *uv = [uv[0] / d.x, uv[1] / d.y];
                }
            }
            for c in &mut m.colors {
                for v in &mut c[..3] {
                    *v = (*v / dress.raised.unwrap_or(1.0)).min(1.0);
                }
            }
            let wind = made.line.map(|_| (&wind[..], false));
            let mut primitive = write_primitive(out.bin, &m, dress.material, wind);
            if let Some(l) = level.checked_sub(1) {
                let (.., metres, share) = steps[l];
                primitive["extras"]["ogLevelError"] = (metres + share * span).into();
            }
            primitives.push(primitive);
        }
        (!primitives.is_empty()).then(|| {
            out.meshes
                .push(serde_json::json!({ "name": label, "primitives": primitives }));
            out.meshes.len() - 1
        })
    };
    let mut root = node(name, &geometry::placement(look.transform.as_ref())?);
    let mut children = Vec::new();
    let mut levels = Vec::new();
    if let Some(m) = mesh(None, name, DVec3::ZERO, 0) {
        root["mesh"] = m.into();
    }
    let label = |name: &str, l: usize| format!("{name} lod {l}");
    levels.push(
        (1..=steps.len())
            .filter_map(|l| mesh(None, &label(name, l), DVec3::ZERO, l))
            .collect(),
    );
    let mut own_meshes: BTreeMap<usize, (usize, Vec<usize>)> = BTreeMap::new();
    for (i, v) in moves.iter().enumerate() {
        if piece.is_some_and(|of| of != Some(i)) {
            continue;
        }
        let own = format!("{name}/{}", v.name);
        let of = parts_of(i);
        if let Entry::Vacant(e) = own_meshes.entry(of) {
            let pivot = moves[of].pivot;
            if let Some(m) = mesh(Some(of), &own, pivot, 0) {
                let coarse = (1..=steps.len())
                    .filter_map(|l| mesh(Some(of), &label(&own, l), pivot, l))
                    .collect();
                e.insert((m, coarse));
            }
        }
        if let Some((m, coarse)) = own_meshes.get(&of) {
            // Alone it stands with its hinge at the model's origin.
            let position = if piece.is_some() {
                DVec3::ZERO
            } else {
                v.pivot
            };
            let mut n = node(
                &own,
                &Placement {
                    position,
                    ..Default::default()
                },
            );
            n["mesh"] = (*m).into();
            children.push(n);
            levels.push(coarse.clone());
        }
    }
    if look.lights.unwrap_or(true) && piece.flatten().is_none() && !made.lamps.is_empty() {
        for (i, l) in lights(&made).iter().enumerate() {
            let mut n = node(
                &format!(
                    "{name}/light{}",
                    if i == 0 {
                        String::new()
                    } else {
                        format!("-{}", i + 1)
                    }
                ),
                &Placement {
                    position: l.position,
                    quaternion: l.aim.map_or(DQuat::IDENTITY, |a| {
                        DQuat::from_rotation_arc(DVec3::NEG_Z, a)
                    }),
                    ..Default::default()
                },
            );
            n["extensions"][LIGHTS] = serde_json::json!({ "light": out.lights.len() });
            let mut light = serde_json::json!({
                "type": if l.aim.is_some() { "spot" } else { "point" },
                "color": l.color.to_array(),
                "intensity": l.intensity,
                "range": l.range,
            });
            if l.aim.is_some() {
                light["spot"] =
                    serde_json::json!({ "innerConeAngle": 0.75, "outerConeAngle": 1.2 });
            }
            out.lights.push(light);
            children.push(n);
        }
    }
    let drawn = made.parts.iter().map(|p| p.mesh.triangle_count()).sum();
    Ok(Placed {
        root,
        children,
        drawn,
        levels,
    })
}

/// Appends `part`, its colours times `by`.
fn add(m: &mut og_shape::generators::Mesh, part: &og_shape::generators::Mesh, by: [f32; 4]) {
    let first = m.positions.len() as u32;
    m.positions.extend(&part.positions);
    m.normals.extend(&part.normals);
    m.uvs.extend(&part.uvs);
    let tinted = |c: &[f32; 4]| std::array::from_fn(|k| c[k] * by[k]);
    m.colors.extend(part.colors.iter().map(tinted));
    m.indices.extend(part.indices.iter().map(|i| first + i));
}

/// For each slot of `made` without a material of the game's own, the slot it
/// is worn as when they are joined, and what its colours are times there: all
/// that is solid as the widest of what takes any colour, else as the widest. A
/// lamp's clear glass is left out: worn as its glow, it would shine all over.
/// What grows is foliage in a style's `form` ([`own`]), and stays apart.
fn joined(
    made: &mut Made,
    look: &input::PropLook,
    form: Form,
) -> BTreeMap<shape::stuff::Slot, (shape::stuff::Slot, glam::Vec3)> {
    let shines = |f: &stuff::Finish| stuff_look(f.stuff).glow > 0.0;
    let clear = |f: &stuff::Finish| stuff_look(f.stuff).opacity < 1.0;
    if made.finishes.iter().any(shines) {
        let glass = |f: &&stuff::Finish| clear(f) && !look.materials.contains_key(f.slot);
        let glass: Vec<_> = (made.finishes.iter().filter(glass))
            .map(|f| f.slot)
            .collect();
        made.parts.retain(|p| !glass.contains(&p.slot));
    }
    let made = &*made;
    let own = |f: &stuff::Finish| stuff_look(f.stuff).color * f.color;
    let area = |slot| -> f32 {
        let parts = made.parts.iter().filter(|p| p.slot == slot);
        let faces = parts.flat_map(|p| {
            let at = |i: u32| glam::Vec3::from(p.mesh.positions[i as usize]);
            let faces = p.mesh.indices.as_chunks::<3>().0.iter();
            faces.map(move |&[a, b, c]| (at(b) - at(a)).cross(at(c) - at(a)).length())
        });
        faces.sum()
    };
    let used = |f: &&stuff::Finish| {
        !look.materials.contains_key(f.slot) && made.parts.iter().any(|p| p.slot == f.slot)
    };
    let grows = |f: &stuff::Finish| f.stuff == stuff::Stuff::Foliage && !form.is_life();
    let all = || made.finishes.iter().filter(used).filter(|f| !grows(f));
    let glow = all().find(|f| shines(f));
    let takes_any = |f: &stuff::Finish| stuff_look(f.stuff).color == DVec3::ONE;
    let body = all().filter(|f| !shines(f) && !clear(f)).max_by(|a, b| {
        (takes_any(a).cmp(&takes_any(b))).then(area(a.slot).total_cmp(&area(b.slot)))
    });
    all()
        .filter(|f| !clear(f))
        .filter_map(|f| {
            let to = if shines(f) { glow? } else { body? };
            let by = own(f) / own(to).max(DVec3::splat(1e-3));
            Some((f.slot, (to.slot, by.as_vec3())))
        })
        .collect()
}

/// Lays the uvs of a picture's face, 0 to 1 over it, in metres with the grain
/// along it, as a board's: it is worn in the textures of what is round it.
fn board(face: &mut og_shape::generators::Mesh) {
    let corners = face.positions.as_chunks::<4>().0.iter();
    for (p, uvs) in corners.zip(face.uvs.as_chunks_mut::<4>().0) {
        let [a, b, _, d] = p.map(glam::Vec3::from);
        let (wide, tall) = (a.distance(b), a.distance(d));
        for uv in uvs {
            *uv = [uv[1] * tall, uv[0] * wide];
        }
    }
}

/// One triangle of a mesh, for a level that leaves all of it out: a level has
/// the primitives of the full one.
fn speck(full: &og_shape::generators::Mesh) -> og_shape::generators::Mesh {
    let corners = || full.indices[..3].iter().map(|&i| i as usize);
    og_shape::generators::Mesh {
        positions: corners().map(|i| full.positions[i]).collect(),
        normals: corners().map(|i| full.normals[i]).collect(),
        uvs: corners().map(|i| full.uvs[i]).collect(),
        colors: corners().map(|i| full.colors[i]).collect(),
        indices: vec![0, 1, 2],
        ..Default::default()
    }
}

/// A light a prop gives, as og.PointLight and a glTF punctual light take it.
pub(crate) struct Light {
    pub position: DVec3,
    pub aim: Option<DVec3>,
    pub color: DVec3,
    pub intensity: f64,
    pub range: f64,
}

/// Its lights, those of many flames as one in their middle: a chandelier
/// lights a room, no flame of it a corner.
pub(crate) fn lights(made: &Made) -> Vec<Light> {
    let n = made.lamps.len();
    let of = |l: &shape::Lamp, position: DVec3, candela: f64| Light {
        position,
        aim: l.aim,
        color: l.color,
        intensity: candela * og_generation::CANDELA,
        range: 1.5 + 1.2 * candela.sqrt(),
    };
    if n < 3 {
        return (made.lamps.iter())
            .map(|l| of(l, l.position, l.candela))
            .collect();
    }
    let first = shape::Lamp {
        aim: None,
        ..made.lamps[0].clone()
    };
    let middle = made.lamps.iter().map(|l| l.position).sum::<DVec3>() / n as f64;
    vec![of(
        &first,
        middle,
        made.lamps.iter().map(|l| l.candela).sum(),
    )]
}

/// The material of a slot in its stuff. In a style's `form` what grows is
/// foliage, lit and lined as one clump, as a crown is.
fn own(
    name: &str,
    p: &Item,
    (f, form): (&stuff::Finish, Form),
    raised: f32,
    surfaces: &Surfaces,
    materials: &mut Vec<serde_json::Value>,
    images: &mut Vec<String>,
) -> Result<Dress, String> {
    let l = stuff_look(f.stuff);
    let wear = p.0.wear;
    let old = wear >= 0.5;
    let d = l.surface(old);
    let k = f64::from(raised);
    let color = match &d {
        Some((_, lift)) => f.color * k / *lift,
        None => l.color * f.color * k,
    }
    .min(DVec3::ONE);
    let mut m = Material {
        color: Some(color.to_array()),
        opacity: Some(l.opacity),
        clearcoat: Some(l.clearcoat * (1.0 - 0.6 * wear)),
        car_paint: (l.car_paint > 0.0).then_some(l.car_paint),
        emissive: (l.glow > 0.0).then(|| (l.color * f.color).to_array()),
        emissive_intensity: (l.glow > 0.0).then_some(l.glow),
        ..Default::default()
    };
    let repeat = match d {
        Some((d, _)) => {
            m = surfaces.dressed(&m, &id(f.stuff, old))?;
            m.translucency = (f.stuff == stuff::Stuff::Foliage && !form.is_life())
                .then_some(super::plant_model::MASS_PASSES);
            Some(d.size)
        }
        None => {
            m.roughness = Some((l.roughness + 0.25 * wear * (1.0 - l.roughness)).min(1.0));
            m.metalness = Some(l.metalness);
            None
        }
    };
    materials.push(super::surface::material(
        &format!("{name}/{}", f.slot),
        &m,
        images,
        0,
    )?);
    Ok(Dress {
        material: materials.len() - 1,
        repeat,
        raised: Some(raised),
    })
}

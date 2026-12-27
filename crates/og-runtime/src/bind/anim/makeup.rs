//! `og.anim.crowdMakeup`: resolves what a crowd is made of against the loaded
//! models, once, for `crate::present::fx::makeup` to deal and draw.
use super::*;
use crate::host::wire::{CrowdMakeupDesc, CrowdPiece};
use crate::present::fx::makeup::{Body, Dressed, MOST_NAMES, Makeup, Piece, Slot, UNNAMED};
use crate::world::assets::{Payload, handle, index_of};
use glam::{Mat4, Vec3};

/// The most bodies one makeup has: a piece's `bodies` is a bit each.
const MOST_BODIES: usize = 64;

/// The names of model `asset`'s materials, by part.
fn part_materials(eng: &Engine, asset: u64, what: &str) -> Result<(String, Vec<String>), String> {
    let assets = eng.assets.borrow();
    let entry = index_of(asset as f64).and_then(|i| assets.entries.get(i));
    let Some(entry) = entry else {
        return Err(format!(
            "{what}.model {asset} is not loaded; give og.load.gltf's handle"
        ));
    };
    let Payload::Gltf {
        materials,
        material_names,
        ..
    } = &entry.payload
    else {
        return Err(format!("{what}.model {} is not a loaded glTF", entry.path));
    };
    let rs = eng.render.borrow();
    let parts = rs.models.get(&asset).map_or(&[][..], |p| p.as_slice());
    let name = |m: &og_render::MaterialHandle| {
        let own = rs.materials.position(m).map(handle)?;
        let i = materials.iter().position(|h| *h == own)?;
        material_names.get(i).cloned()
    };
    let names = parts.iter().map(|p| name(&p.1).unwrap_or_default());
    Ok((entry.path.clone(), names.collect()))
}

/// The joint of `skeleton`'s first skin that node `bone` is or hangs from,
/// and `place` in the bone's frame as a place in that joint's bind space.
fn fix(skeleton: &SkeletonAsset, bone: &str, place: Mat4) -> Option<(u32, Mat4)> {
    let skin = skeleton.skins.first()?;
    let rest: Vec<_> = skeleton.nodes.iter().map(|n| n.rest).collect();
    let at = skeleton.model_space(&rest);
    let node = skeleton.node(bone)?;
    let mut over = node;
    let joint = loop {
        if let Some(j) = skin.joints.iter().position(|&j| j == over) {
            break j;
        }
        over = skeleton.nodes.get(over as usize)?.parent;
    };
    let from_joint = at[over as usize].to_mat4().inverse() * at[node as usize].to_mat4();
    // As og.BoneAttachment: the bone's frame without its scale.
    let metres = Mat4::from_scale(at[node as usize].scale.recip());
    let bind = skin.inverse_bind.get(joint)?.inverse();
    Some((joint as u32, bind * from_joint * metres * place))
}

/// Whether two skins bind their joints alike. Files exported one by one
/// round theirs apart: within a thousandth of the body's size is the same
/// (2 mm on a man, a twentieth of a degree).
fn same_bind(a: &[Mat4], b: &[Mat4]) -> bool {
    const NEAR: f32 = 1e-3;
    let size = |m: &Mat4| m.w_axis.truncate().length();
    let far = b.iter().map(size).fold(0.0, f32::max) * NEAR;
    a.len() == b.len()
        && a.iter().zip(b).all(|(a, b)| {
            let axis = b.x_axis.truncate().length() * NEAR;
            a.w_axis.distance(b.w_axis) <= far
                && [
                    (a.x_axis, b.x_axis),
                    (a.y_axis, b.y_axis),
                    (a.z_axis, b.z_axis),
                ]
                .iter()
                .all(|(a, b)| a.distance(*b) <= axis)
        })
}

/// The lowest and the highest joint of `skeleton`'s first skin at rest.
fn stands(skeleton: &SkeletonAsset) -> [f32; 2] {
    let rest: Vec<_> = skeleton.nodes.iter().map(|n| n.rest).collect();
    let at = skeleton.model_space(&rest);
    let joints = skeleton.skins.first().map_or(&[][..], |s| &s.joints);
    let heights = joints.iter().map(|&j| at[j as usize].translation.y);
    let [low, high] = heights.fold([f32::MAX, f32::MIN], |[a, b], y| [a.min(y), b.max(y)]);
    if low > high { [0.0; 2] } else { [low, high] }
}

fn range(v: glam::Vec2, name: &str, [least, most]: [f32; 2]) -> Result<[f32; 2], String> {
    if !(least <= v.x && v.x <= v.y && v.y <= most) {
        return Err(format!(
            "desc.{name} is {{ x: {}, y: {} }}; give the least and the most, {least} to {most}",
            v.x, v.y
        ));
    }
    Ok([v.x, v.y])
}

fn weight(w: Option<f32>, what: &str) -> Result<f32, String> {
    let w = w.unwrap_or(1.0);
    match w.is_finite() && w >= 0.0 {
        true => Ok(w),
        false => Err(format!("{what} is {w}; give 0 or more")),
    }
}

fn resolve(eng: &Engine, desc: &CrowdMakeupDesc) -> Result<Makeup, String> {
    if desc.bodies.is_empty() || desc.bodies.len() > MOST_BODIES {
        return Err(format!(
            "desc.bodies holds {}; give 1 to {MOST_BODIES}",
            desc.bodies.len()
        ));
    }
    // The materials named: those with colours first, then those only hidden.
    let mut names: Vec<&str> = Vec::new();
    for c in &desc.colours {
        if names.contains(&c.material.as_str()) {
            return Err(format!("desc.colours names '{}' twice", c.material));
        }
        if c.colours.is_empty() {
            return Err(format!("desc.colours gives '{}' no colour", c.material));
        }
        names.push(&c.material);
    }
    let hides = |p: &'_ CrowdPiece| p.hides.clone().unwrap_or_default();
    let hidden: Vec<String> = desc
        .slots
        .iter()
        .flat_map(|s| s.pieces.iter().flat_map(hides))
        .collect();
    for n in &hidden {
        if !names.contains(&n.as_str()) {
            names.push(n);
        }
    }
    if names.len() > MOST_NAMES {
        return Err(format!(
            "desc names {} materials; {MOST_NAMES} at most",
            names.len()
        ));
    }
    let mut met = vec![false; names.len()];
    let mut dressed = |asset: u64, what: &str| -> Result<(String, Dressed), String> {
        let (path, materials) = part_materials(eng, asset, what)?;
        let of = |m: &String| {
            names
                .iter()
                .position(|n| n == m)
                .map_or(UNNAMED, |i| i as u8)
        };
        let own: Vec<u8> = materials.iter().map(of).collect();
        for &n in own.iter().filter(|n| **n != UNNAMED) {
            met[n as usize] = true;
        }
        Ok((path, Dressed { asset, names: own }))
    };
    let skeleton_of = |h: u64| eng.state.borrow().anim_assets.skeletons.get(&h).cloned();
    let mut bodies = Vec::new();
    let mut rigs = Vec::new();
    for (i, b) in desc.bodies.iter().enumerate() {
        let what = format!("desc.bodies[{i}]");
        let (path, model) = dressed(b.model, &what)?;
        let rig = load_animation(eng, &path).map_err(|e| format!("{what}: {e}"))?;
        let skeleton = skeleton_of(rig.skeleton).filter(|s| !s.skins.is_empty());
        let skeleton = skeleton.ok_or_else(|| format!("{what}: {path} has no skin"))?;
        let stands = stands(&skeleton);
        rigs.push((path.clone(), skeleton));
        bodies.push(Body {
            model,
            weight: weight(b.weight, &format!("{what}.weight"))?,
            skeleton: rig.skeleton,
            stands,
            clips: rig.clips.iter().map(|c| (c.name.clone(), c.clip)).collect(),
        });
    }
    if bodies.iter().all(|b| b.weight == 0.0) {
        return Err("desc.bodies all have a weight of 0".into());
    }
    let mut slots = Vec::new();
    for s in &desc.slots {
        let mut pieces = Vec::new();
        for (i, p) in s.pieces.iter().enumerate() {
            let what = format!("slot '{}' pieces[{i}]", s.name);
            let (path, model) = dressed(p.model, &what)?;
            let mut fits = u64::MAX >> (MOST_BODIES - bodies.len());
            if let Some(own) = &p.bodies {
                if let Some(b) = own.iter().find(|b| **b as usize >= bodies.len()) {
                    return Err(format!("{what}.bodies names body {b} of {}", bodies.len()));
                }
                fits = own.iter().fold(0, |bits, b| bits | 1 << b);
            }
            let on = (0..bodies.len()).filter(|b| fits >> b & 1 == 1);
            let scale = p.scale.unwrap_or(1.0);
            if !(scale.is_finite() && scale > 0.0) {
                return Err(format!("{what}.scale is {scale}; give more than 0"));
            }
            let mut fixed = Vec::new();
            match p.bone.as_deref().filter(|b| !b.is_empty()) {
                Some(bone) => {
                    let place = Mat4::from_scale_rotation_translation(
                        Vec3::splat(scale),
                        p.quaternion.unwrap_or(glam::Quat::IDENTITY).normalize(),
                        p.position.unwrap_or(Vec3::ZERO),
                    );
                    fixed.resize(bodies.len(), None);
                    for b in on {
                        let (body, rig) = &rigs[b];
                        fixed[b] = Some(fix(rig, bone, place).ok_or_else(|| {
                            format!("{what}: {body} has no bone '{bone}' on its skin's joints")
                        })?);
                    }
                }
                None => {
                    let rig = load_animation(eng, &path).map_err(|e| {
                        format!("{what}: {e}; name the `bone` a rigid piece is fixed to")
                    })?;
                    let own = skeleton_of(rig.skeleton);
                    let own = own.as_ref().and_then(|s| Some((s, s.skins.first()?)));
                    for b in on {
                        let (body, rig) = &rigs[b];
                        let theirs = &rig.skins[0];
                        let same = own.is_some_and(|(s, skin)| {
                            let named = |s: &SkeletonAsset, j: &[u32]| -> Vec<String> {
                                j.iter()
                                    .map(|&n| s.nodes[n as usize].name.clone())
                                    .collect()
                            };
                            same_bind(&skin.inverse_bind, &theirs.inverse_bind)
                                && named(s, &skin.joints) == named(rig, &theirs.joints)
                        });
                        if !same {
                            return Err(format!(
                                "{what}: {path} is not skinned to {body}'s skeleton; export it with the same joints and bind pose, list the `bodies` it fits, or fix it to a `bone`"
                            ));
                        }
                    }
                }
            }
            let bit = |n: &String| names.iter().position(|m| m == n).map_or(0, |k| 1u64 << k);
            pieces.push(Piece {
                model,
                weight: weight(p.weight, &format!("{what}.weight"))?,
                fixed,
                scale,
                fits,
                hides: hides(p).iter().fold(0, |bits, n| bits | bit(n)),
            });
        }
        let none = weight(s.none.or(Some(0.0)), &format!("slot '{}' none", s.name))?;
        slots.push(Slot { none, pieces });
    }
    if let Some(k) = met.iter().position(|m| !m) {
        return Err(format!(
            "no model of the makeup has a material named '{}' (og.load.gltfInfo lists materialNames)",
            names[k]
        ));
    }
    let colours = desc
        .colours
        .iter()
        .map(|c| c.colours.iter().map(|c| Vec3::new(c.r, c.g, c.b)).collect());
    Ok(Makeup {
        bodies,
        slots,
        colours: colours.collect(),
        height: range(desc.height, "height", [0.1, 10.0])?,
        girth: range(desc.girth, "girth", [0.1, 10.0])?,
        mud: range(desc.mud, "mud", [0.0, 1.0])?,
        dust: range(desc.dust, "dust", [0.0, 1.0])?,
    })
}

/// `og.anim.crowdMakeup`.
pub fn og_anim_crowd_makeup(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    let eng = engine(world)?;
    let given = desc.unwrap_or_default();
    if let Some(&h) = eng.state.borrow().anim_assets.makeups.get(given) {
        return Ok(h);
    }
    let made = resolve(&eng, &wire::decode(desc, "desc")?)?;
    let h = {
        let assets = &mut eng.state.borrow_mut().anim_assets;
        let h = assets.mint();
        assets.makeups.insert(given.to_vec(), h);
        h
    };
    eng.render.borrow_mut().fx.makeups.insert(h, Arc::new(made));
    let mut assets = eng.assets.borrow_mut();
    assets.made("CrowdMakeup", h, "og.anim.crowdMakeup", &[given]);
    Ok(h)
}

#[cfg(test)]
mod tests {
    use super::same_bind;
    use glam::{Mat4, Vec3};

    /// Ways this could fail: an armour exported by itself is refused for its
    /// rounding, or one bound in another pose, size or order is taken.
    #[test]
    fn a_piece_bound_alike_is_taken_whatever_its_rounding() {
        let bind = |turn: f32, by: f32, size: f32| -> Vec<Mat4> {
            let joint = |k: usize| {
                let at = Vec3::new(0.1 * k as f32, 0.6 * k as f32 + by, 0.02);
                Mat4::from_rotation_translation(
                    og_core::math::quat_from_axis_angle(Vec3::X, 0.3 * k as f32 + turn),
                    at,
                )
            };
            let scale = Mat4::from_scale(Vec3::splat(size));
            (0..4).map(|k| (scale * joint(k)).inverse()).collect()
        };
        for size in [1.0, 0.01] {
            let body = bind(0.0, 0.0, size);
            assert!(same_bind(&bind(1e-5, 1e-4, size), &body));
            assert!(!same_bind(&bind(0.0175, 0.0, size), &body), "a degree");
            assert!(!same_bind(&bind(0.0, 0.01, size), &body), "a centimetre");
            assert!(
                !same_bind(&bind(0.0, 0.0, size * 1.01), &body),
                "a hundredth"
            );
            assert!(!same_bind(&body[..3], &body), "a joint short");
            let swapped = [body[1], body[0], body[2], body[3]];
            assert!(!same_bind(&swapped, &body), "another order");
        }
    }
}

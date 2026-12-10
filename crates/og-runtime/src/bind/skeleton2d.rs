//! og.load.rig2d, og.anim.rig2dInfo, og.anim.skeleton2dBoxes and the
//! drawing of og.Skeleton2D.
//!
//! og-anim's `og.skeleton2d` (installed with the feel modules, after the
//! game's systems) plays the clips and solves the IK targets; the rigs live
//! per engine in [`crate::present::feel::FeelAssets`] under handles minted there, and
//! a hot reload registers them again. Extraction poses each skeleton from
//! the same inputs the system read (its rig, clip, time and flipX, its
//! og.Transform, its og.IkTarget2D rows) and draws the triangles as one
//! og-render sprite mesh in the sprite order at its layer, so og.Lighting2D
//! lights it as it lights a sprite there.

use crate::engine::{Engine, engine};
use crate::host::wire::{Rig2DClipInfo, Rig2DInfo, Skeleton2DBox};
use crate::present::extract::{Hierarchy, RenderState};
use crate::present::feel::{feel_of, set_filter};
use glam::{Mat4, Vec2, Vec3, Vec4};
use og_anim::cooked::BundleAnim;
use og_anim::{IkTarget2D, Rig2dAsset, Skeleton2D, Transform};
use og_core::IdMap;
use og_ecs::{Entity, QueryDesc, World};

/// What og.load.rig2d and og.anim.rig2dInfo answer for a rig.
fn info(handle: u64, rig: &Rig2dAsset, texture: usize) -> Rig2DInfo {
    Rig2DInfo {
        rig: handle,
        texture: crate::world::assets::handle(texture),
        unit: rig.unit,
        bones: rig.bones.iter().map(|b| b.name.clone()).collect(),
        slots: rig.slots.iter().map(|s| s.name.clone()).collect(),
        constraints: rig.iks.iter().map(|k| k.name.clone()).collect(),
        skins: std::iter::once("default".to_string())
            .chain(rig.skins.iter().map(|k| k.name.clone()))
            .collect(),
        clips: rig
            .clips
            .iter()
            .enumerate()
            .map(|(i, c)| Rig2DClipInfo {
                clip: i as u32,
                name: c.name.clone(),
                duration: c.duration,
                r#loop: c.looping,
                events: c.events.iter().map(|e| e.1.clone()).collect(),
            })
            .collect(),
    }
}

fn load_rig2d(eng: &Engine, path: &str) -> Result<Rig2DInfo, String> {
    let id = og_bundle::runtime::asset_id(path).to_string();
    let key = format!("rig2d:{id}");
    if let Some(v) = eng.state.borrow().feel_assets.loaded_rigs.get(&key) {
        return Ok(v.clone());
    }
    let (rig, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id)?;
        let rig = bundle
            .rig2d(&id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        (rig, owner)
    };
    let texture = crate::world::assets::load_texture(eng, &rig.texture)
        .map_err(|e| format!("{id}: texture {}: {e}", rig.texture))?;
    set_filter(eng, texture, rig.filter == og_anim::SheetFilter::Nearest);
    let feel = feel_of(eng)?;
    let mut st = eng.state.borrow_mut();
    let handle = st.feel_assets.mint();
    feel.skeletons
        .add_rig(handle, rig.clone())
        .map_err(|e| format!("{id}: {}", e.reason()))?;
    feel.rig_textures
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(handle, texture);
    // Kept as written: a second load of the path answers the same.
    let answer = info(handle, &rig, texture);
    st.feel_assets.rigs.insert(handle, (rig, texture));
    st.feel_assets.loaded_rigs.insert(key, answer.clone());
    drop(st);
    if let Some(b) = owner {
        eng.assets.borrow_mut().rig2d_bundles.insert(handle, b);
    }
    Ok(answer)
}

pub fn og_load_rig2d(world: u32, path: String) -> Result<Rig2DInfo, String> {
    engine(world).and_then(|eng| load_rig2d(&eng, &path))
}

pub fn og_anim_rig2d_info(world: u32, rig: f64) -> Result<crate::host::wire::Rig2DInfo, String> {
    engine(world).and_then(|eng| {
        let st = eng.state.borrow();
        let h = rig as u64;
        match st.feel_assets.rigs.get(&h) {
            Some((r, t)) if rig >= 0.0 && rig.fract() == 0.0 => Ok(info(h, r, *t)),
            _ => Err(format!(
                "{rig} is not a rig og.load.rig2d answered on this world"
            )),
        }
    })
}

/// og.anim.skeleton2dBoxes: what og.skeleton2d kept for the entity at its
/// last run (it needs no world, so a system may ask).
pub fn og_anim_skeleton2d_boxes(
    world: u32,
    entity: f64,
) -> Result<Vec<crate::host::wire::Skeleton2DBox>, String> {
    engine(world).and_then(|eng| {
        if entity.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&entity) {
            return Err(format!("{entity} is not an entity"));
        }
        let boxes = feel_of(&eng)?
            .skeletons
            .boxes(entity as u64)
            .ok_or_else(|| {
                format!(
                    "entity {entity} has not been posed by og.skeleton2d (no og.Skeleton2D with a loaded rig, or before its first tick)"
                )
            })?;
        Ok(boxes
            .into_iter()
            .map(|b| Skeleton2DBox {
                slot: b.slot,
                name: b.name,
                points: b.points,
            })
            .collect::<Vec<_>>())
    })
}

fn entities_with<T: og_core::Reflect>(world: &World) -> Vec<Entity> {
    let Ok(id) = world.id_by_name(T::NAME) else {
        return Vec::new();
    };
    let Ok(schema) = world.schema(id) else {
        return Vec::new();
    };
    let q = QueryDesc {
        read: vec![schema.name.clone()],
        ..QueryDesc::default()
    };
    match world.query(&q) {
        Ok(all) => all.flat_map(|a| a.entities().to_vec()).collect(),
        Err(_) => Vec::new(),
    }
}

/// Each og.Skeleton2D with a loaded rig, as one sprite mesh at its layer.
pub(crate) fn extract(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    let Some((feel, _)) = rs.feel.feel.clone() else {
        return;
    };
    let skeletons = entities_with::<Skeleton2D>(world);
    if skeletons.is_empty() {
        return;
    }
    let mut targets: IdMap<u64, Vec<(u32, Vec2, f32)>> = IdMap::new();
    for e in entities_with::<IkTarget2D>(world) {
        if let Ok(t) = world.get::<IkTarget2D>(e) {
            targets
                .entry(t.skeleton)
                .or_default()
                .push((t.constraint, t.target, t.weight));
        }
    }
    let textures = feel.rig_textures.lock().unwrap_or_else(|e| e.into_inner());
    let light_masks = crate::present::fx::light_masks(world, &rs.draw.fx);
    for e in skeletons {
        let Ok(s) = world.get::<Skeleton2D>(e) else {
            continue;
        };
        let Some(rig) = feel.skeletons.rig(s.rig) else {
            continue;
        };
        let bits = e.to_bits();
        let place = world.get::<Transform>(e).unwrap_or_default();
        let frame = og_anim::skeleton_frame(&rig, &place, s.flip_x);
        let goals = targets.get(&bits).map_or(&[][..], |v| v.as_slice());
        let pose = og_anim::skeleton_pose(&rig, &s, &frame, goals);
        let (corners, indices, skin) = rig.skinned_triangles(&pose);
        if indices.is_empty() {
            continue;
        }
        // triangles() answers rig units (pixels over `unit`): the frame
        // without its 1 / unit, then the parent's world matrix.
        let to_parent = frame.mul(&og_anim::Affine2::trs(0.0, 0.0, 0.0, rig.unit, rig.unit));
        let parent = h.parent_world(bits);
        let z = place.position.z;
        let vertices = corners
            .iter()
            .map(|c| {
                let p = to_parent.apply_to(c.position);
                let w = parent * Vec4::new(p[0], p[1], z, 1.0);
                og_render::SpriteMeshVertex {
                    position: Vec3::new(w.x, w.y, w.z),
                    uv: Vec2::from(c.uv),
                    color: c.color,
                    offset: c.offset,
                }
            })
            .collect();
        let at = rs.scene.sprite.sprite_meshes.len() as u32;
        rs.ids.sprite_meshes.push((at, bits));
        rs.scene.sprite.sprite_meshes.push(og_render::SpriteMesh {
            texture: textures
                .get(&s.rig)
                .and_then(|&i| rs.textures.get(i).copied()),
            vertices,
            indices,
            layer: s.layer,
            key: 0.0,
            blend: og_render::SpriteBlend::Alpha,
            light_mask: light_masks.get(&bits).copied().unwrap_or(1),
            skin: Some(og_render::SpriteSkin {
                bones: skin
                    .bones
                    .iter()
                    .map(|bone| {
                        // `frame` maps rig pixels to the entity's world units.
                        let m = frame.mul(bone);
                        parent
                            * Mat4::from_cols(
                                Vec4::new(m.a, m.b, 0.0, 0.0),
                                Vec4::new(m.c, m.d, 0.0, 0.0),
                                Vec4::Z,
                                Vec4::new(m.tx, m.ty, z, 1.0),
                            )
                    })
                    .collect(),
                influences: skin
                    .influences
                    .iter()
                    .map(|i| og_render::SpriteInfluence {
                        position: Vec2::new(i.x, i.y),
                        weight: i.weight,
                        bone: i.bone as u32,
                    })
                    .collect(),
                ranges: skin.ranges,
            }),
        });
    }
}

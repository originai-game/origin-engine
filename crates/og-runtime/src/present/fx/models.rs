//! Posed and crowd models: their skinned meshes, skeletons and baked clips.

use super::individuals::{Individual, strides, swing};
use super::makeup::{Dealt, Makeup, Models, Standing, dress};
use super::*;

/// Ensures the skinned copies of a model's primitives exist the first time it
/// is drawn posed (both og.load.gltf and og.load.animation of it are needed),
/// returning borrowed slices of its full meshes and coarser LOD levels.
pub(super) fn ensure_skinned_meshes<'a>(
    scene: &mut og_render::RenderScene,
    info: &ModelInfo,
    skin: &'a mut SkinnedModel,
    prims: usize,
) -> (&'a [Option<MeshHandle>], &'a [Vec<MeshHandle>]) {
    if skin.meshes.is_none() {
        let mut out = vec![None; prims];
        let mut levels = vec![Vec::new(); prims];
        for (p, slot) in out.iter_mut().enumerate() {
            let stream = skin.deformation.streams.iter().find(|s| s.primitive == p);
            let morph = skin.deformation.morphs.iter().find(|m| m.primitive == p);
            if stream.is_none() && morph.is_none() {
                continue;
            }
            // Its coarser levels' skinned copies: each vertex skinned as the
            // full mesh's vertex it is (no blendshapes: only crowds draw them).
            for (level, sources) in info.lod_sources.get(p).into_iter().flatten() {
                let Some(mesh) = scene.mesh(*level).cloned() else {
                    break;
                };
                let full = info.meshes.get(p).and_then(|h| scene.mesh(*h));
                let data = match stream {
                    Some(s)
                        if sources.len() == mesh.vertices.len()
                            && full.is_some_and(|f| f.vertices.len() == s.joints.len()) =>
                    {
                        SkinData {
                            joints: sources.iter().map(|&v| s.joints[v as usize]).collect(),
                            weights: sources.iter().map(|&v| s.weights[v as usize]).collect(),
                        }
                    }
                    Some(_) => break,
                    None => SkinData {
                        joints: vec![[0; 4]; mesh.vertices.len()],
                        weights: vec![[1.0, 0.0, 0.0, 0.0]; mesh.vertices.len()],
                    },
                };
                levels[p].push(scene.add_skinned_mesh(mesh, data));
            }
            let Some(mesh) = info.meshes.get(p).and_then(|h| scene.mesh(*h)).cloned() else {
                continue;
            };
            let n = mesh.vertices.len();
            let data = match stream {
                Some(s) if s.joints.len() == n => SkinData {
                    joints: s.joints.clone(),
                    weights: s.weights.clone(),
                },
                // Morph targets alone: every vertex on joint 0 with full weight
                // (an identity palette keeps the bind pose).
                _ => SkinData {
                    joints: vec![[0; 4]; n],
                    weights: vec![[1.0, 0.0, 0.0, 0.0]; n],
                },
            };
            let h = scene.add_skinned_mesh(mesh, data);
            if let Some(m) = morph {
                let take = m.positions.len().min(og_render::MAX_MORPH_TARGETS);
                // The deltas of every level's vertices, the full mesh's first.
                let own = |deltas: &[Vec<Vec3>]| -> Vec<Vec<Vec3>> {
                    deltas[..take]
                        .iter()
                        .map(|d| d[..n.min(d.len())].to_vec())
                        .collect()
                };
                scene.set_morph_targets(
                    h,
                    MorphTargets {
                        positions: own(&m.positions),
                        normals: m.normals.as_deref().map(own),
                    },
                );
            }
            *slot = Some(h);
        }
        skin.meshes = Some(out);
        skin.levels = levels;
    }
    (
        skin.meshes.as_deref().expect("populated above"),
        &skin.levels,
    )
}

/// Frees the skinned copies of model `id`'s primitives: its meshes were
/// swapped (a streaming group's model made resident or sent back to its
/// stand-in), and the next posed draw copies the meshes in place now.
pub(crate) fn forget_skinned(scene: &mut og_render::RenderScene, fx: &mut FxState, id: &str) {
    fx.layers.forget(scene);
    fx.garments.welds.retain(|(asset, ..), weld| {
        if fx.models.get(asset).is_some_and(|m| m.id == id) {
            for &mesh in weld.zero.iter().flatten() {
                scene.remove_mesh(mesh);
            }
            return false;
        }
        true
    });
    let Some(skin) = fx.skins.get_mut(id) else {
        return;
    };
    for h in skin.meshes.take().into_iter().flatten().flatten() {
        scene.remove_mesh(h);
    }
    for h in skin.levels.drain(..).flatten() {
        scene.remove_mesh(h);
    }
}

/// The entities with og.Skeleton (to draw their models posed).
pub(crate) fn skeletons(
    world: &World,
    layout: Option<&Layout>,
    fx: &mut FxState,
) -> std::collections::BTreeSet<u64> {
    use crate::host::codec::{Rec, Slot};
    fx.pose_issues.clear();
    fx.pose_tick = world.time().tick;
    fx.drawn_poses.clear();
    fx.drawn_soles.clear();
    fx.checked_skins.clear();
    fx.pose_sources.clear();
    let Some(layout) = layout else {
        return std::collections::BTreeSet::new();
    };
    let asset = Slot::of(layout, "asset");
    let mut entities = std::collections::BTreeSet::new();
    for (e, v) in crate::present::extract::column_rows(world, layout).iter() {
        fx.pose_sources.insert(e, v.uint(&asset).unwrap_or(0));
        entities.insert(e);
    }
    entities
}

/// The entities' og.LipSync, read for this frame. A mouth whose entity lost
/// the component is forgotten with it.
pub(crate) fn lip_syncs(world: &World, layout: Option<&Layout>, fx: &mut FxState) {
    use crate::host::codec::{Rec, Slot};
    fx.lipsync_configs.clear();
    let Some(layout) = layout else {
        fx.lipsync_smoothed.clear();
        return;
    };
    let source = Slot::of(layout, "source");
    let named = Slot::of(layout, "named");
    let morphs = ["jawMorph", "ooMorph", "eeMorph"].map(|k| Slot::of(layout, k));
    let gain = Slot::of(layout, "gain");
    let smoothing = Slot::of(layout, "smoothing");
    let mesh = Slot::of(layout, "mesh");
    for (e, v) in crate::present::extract::column_rows(world, layout).iter() {
        let morph = |i: usize| v.uint(&morphs[i]).map_or(u32::MAX, |m| m as u32);
        fx.lipsync_configs.insert(
            e,
            og_audio::LipSync {
                named: v.flag(&named).unwrap_or(false),
                source: v.uint(&source).filter(|&id| id != 0).unwrap_or(e),
                jaw_morph: morph(0),
                oo_morph: morph(1),
                ee_morph: morph(2),
                gain: v.num(&gain).map_or(1.0, |x| x as f32),
                smoothing: v.num(&smoothing).map_or(0.0, |x| x as f32),
                mesh: v.int(&mesh).map_or(-1, |x| x as i32),
            },
        );
    }
    let FxState {
        lipsync_configs,
        lipsync_smoothed,
        ..
    } = fx;
    lipsync_smoothed.retain(|e, _| lipsync_configs.contains_key(e));
}

/// The mouth of `entity` this frame: its og.LipSync's morph targets and the
/// weights the mixer's meter of its voice gives them, eased from the last
/// frame's. `None` without an og.LipSync. Read from the mixer and kept in
/// `fx`: nothing here reaches the world.
fn lip_weights(
    fx: &mut FxState,
    engine: u32,
    entity: u64,
) -> Option<(og_audio::LipSync, [f32; 3])> {
    let ls = *fx.lipsync_configs.get(&entity)?;
    let heard = og_audio::link(engine)
        .map(|l| l.viseme_for_entity(ls.source))
        .unwrap_or_default();
    let keep = if ls.smoothing.is_finite() {
        ls.smoothing.clamp(0.0, 0.99)
    } else {
        0.0
    };
    let gain = if ls.gain.is_finite() {
        ls.gain.max(0.0)
    } else {
        1.0
    };
    let mut now = fx
        .lipsync_smoothed
        .get(&entity)
        .copied()
        .unwrap_or([0.0; 3]);
    for (w, target) in now.iter_mut().zip([heard.jaw, heard.oo, heard.ee]) {
        let target = (target * gain).clamp(0.0, 1.0);
        *w = (*w * keep + target * (1.0 - keep)).clamp(0.0, 1.0);
    }
    fx.lipsync_smoothed.insert(entity, now);
    Some((ls, now))
}

// Names belong to each primitive, not to a skeleton-wide list: a blink on
// the face can share its slot number with a corrective shape on the body.
fn expression(
    names: &[String],
    weights: &mut [f32],
    face: Option<&og_anim::Blendshapes>,
    voice: Option<[f32; 3]>,
    seconds: f32,
    entity: u64,
) {
    use og_core::math::sin;
    let t = seconds + (entity % 97) as f32 * 0.73;
    let blink = if face.is_some_and(|b| b.auto_blink) {
        let phase = (t + 0.32 * sin(t * 1.3)) % 3.6 - 1.5;
        (1.0 - phase.abs() / if phase < 0.0 { 0.075 } else { 0.14 }).max(0.0)
    } else {
        0.0
    };
    let mood = face.map_or(0.0, |b| b.emotion);
    let smile = mood.max(0.0);
    let speech = face.map_or(0.0, |b| b.speech);
    // Silent dialogue: alternate vowels with short closures. A metered
    // voice takes precedence, including the pauses between words.
    let [jaw, round, wide, close, bite] = if let Some([jaw, oo, ee]) = voice {
        [jaw, oo, ee, 0.0, 0.0]
    } else {
        let beat = sin(25.0 * t + 0.8 * sin(9.0 * t));
        let open = speech * (0.4 + 0.48 * beat).max(0.0);
        let vowel = sin(10.0 * t);
        let shut = speech * (-beat).max(0.0);
        [
            open * 0.68,
            open * vowel.max(0.0),
            open * (-vowel).max(0.0),
            shut,
            shut * sin(6.0 * t).max(0.0) * 0.45,
        ]
    };
    for (name, w) in names.iter().zip(weights) {
        let add = match name.as_str() {
            "eyes_closed_l" | "eyes_closed_r" | "eyeBlinkLeft" | "eyeBlinkRight" | "blink" => blink,
            "lip_corner_puller_l"
            | "lip_corner_puller_r"
            | "mouthSmileLeft"
            | "mouthSmileRight"
            | "smile" => smile,
            "cheek_raiser_l" | "cheek_raiser_r" | "cheekSquintLeft" | "cheekSquintRight" => {
                smile * 0.45
            }
            "brow_lowerer_l"
            | "brow_lowerer_r"
            | "browDownLeft"
            | "browDownRight"
            | "lip_corner_depressor_l"
            | "lip_corner_depressor_r"
            | "mouthFrownLeft"
            | "mouthFrownRight" => (-mood).max(0.0),
            "inner_brow_raiser_l" | "inner_brow_raiser_r" | "browInnerUp" => {
                smile * 0.25 + jaw * 0.25
            }
            "jaw_drop" | "jawOpen" | "viseme_aa" => jaw,
            "lips_part" => jaw * 0.35,
            "upper_lip_raiser_l" | "upper_lip_raiser_r" => jaw * 0.5,
            "lip_pucker_l" | "lip_pucker_r" | "mouthPucker" | "viseme_O" => round,
            "lip_stretcher_l" | "lip_stretcher_r" | "mouthStretchLeft" | "mouthStretchRight"
            | "viseme_E" => wide,
            "lip_pressor_l" | "lip_pressor_r" | "mouthClose" | "viseme_PP" => close,
            "lip_suck_lb" | "lip_suck_rb" | "mouthRollLower" | "viseme_FF" => bite,
            _ => continue,
        };
        if add > 0.0 {
            *w = (*w + add).min(1.0).max(*w);
        }
    }
}

#[test]
fn named_speech_respects_each_mesh_and_voice_silence() {
    let names = [
        "mouthStretchLeft",
        "jaw_drop",
        "knee",
        "viseme_O",
        "mouthSmileRight",
    ]
    .map(String::from);
    let face = og_anim::Blendshapes {
        speech: 1.0,
        emotion: 0.5,
        ..Default::default()
    };
    let mut weights = [0., 0., 0.75, 0., 0.];
    expression(
        &names,
        &mut weights,
        Some(&face),
        Some([0.2, 0.3, 0.4]),
        0.,
        0,
    );
    assert_eq!(weights, [0.4, 0.2, 0.75, 0.3, 0.5]);
    let mut silent = [0.; 5];
    expression(&names, &mut silent, Some(&face), Some([0.; 3]), 0., 0);
    assert_eq!(silent, [0., 0., 0., 0., 0.5]);
}

/// One og.Model's own look and shadow flags, carried by each of its
/// instances: its tint and flash, `castShadow` and `receiveShadow`, and
/// whether its hair is drawn.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ModelLook {
    pub fx: og_render::InstanceFx,
    pub cast: bool,
    pub receive: bool,
    pub hair: bool,
}

// Cache only within the extraction: a streamed replacement can reuse a handle.
fn check_skin(
    fx: &mut FxState,
    asset: u64,
    skeleton: u64,
    index: u32,
    count: Option<usize>,
) -> Result<(), String> {
    let crowd = count.is_none();
    let expected = fx.checked_skins.entry((asset, skeleton, index, crowd)).or_insert_with(|| {
        let model = fx.skins.get(&fx.models[&asset].id).ok_or("model skin data is not loaded; load its animation asset")?;
        let source = fx.anim.as_ref().and_then(|a| a.skeleton(skeleton)).ok_or_else(|| format!("skeleton {skeleton} is not loaded"))?;
        if model.deformation.streams.is_empty() && !crowd {
            return Ok(0);
        }
        let expected = model.skeleton.skins.get(index as usize).ok_or_else(|| format!("model has no skin {index}"))?;
        // A crowd member supplies one palette to all its parts. Ordinary
        // animation can instead rebuild each node's palette from its pose.
        if crowd && fx.models[&asset].part_nodes.iter().any(|&node| {
            let other = model.deformation.node_skins[node];
            other != og_anim::NONE && other != index && model.skeleton.skins.get(other as usize).is_none_or(|s| {
                s.joints != expected.joints || s.inverse_bind != expected.inverse_bind
            })
        }) {
            return Err(format!("not all model parts can use crowd skin {index}; use og.Skeleton for per-node palettes"));
        }
        let actual = source.skins.get(index as usize).ok_or_else(|| format!("skeleton has no skin {index}"))?;
        if expected.joints != actual.joints || expected.inverse_bind != actual.inverse_bind || expected.joints.iter().any(|&j| model.skeleton.nodes[j as usize].name != source.nodes[j as usize].name) {
            return Err(format!("model skin {index} and skeleton have different joint order or inverse bind matrices"));
        }
        Ok(expected.joints.len())
    }).as_ref().map_err(Clone::clone)?;
    if let Some(n) = count
        && *expected != 0
        && *expected != n
    {
        return Err(format!(
            "model skin {index} needs {expected} joints but the palette has {n}"
        ));
    }
    Ok(())
}

/// Draws a model posed by og-anim: its skinned primitives as skinned
/// instances under the entity's palette (and blendshape weights), the rest
/// as instances, each with the model's own tint, flash and shadow flags
/// (`look`). A part whose node the pose hides (a visibility channel, or
/// a hidden ancestor: `AnimOutput::drawn`) is not drawn at all: a `.vox`
/// frame folded away costs no draw. `false`
/// when it cannot (no palette yet, no skin data): the caller draws it at
/// its bind pose. On a frame between ticks the pose is blended with the
/// tick before's at `alpha` (`crate::present::interpolate::pose`).
#[allow(clippy::too_many_arguments)]
pub(crate) fn posed_model(
    world: &World,
    rs: &mut RenderState,
    entity: u64,
    asset: u64,
    world_matrix: Mat4,
    alpha: Option<f32>,
    parts: &[(MeshHandle, og_render::MaterialHandle, Mat4)],
    look: ModelLook,
    keys: &mut Vec<(u64, u32)>,
) -> bool {
    let physics = rs.draw.physics.clone();
    let engine = rs.draw.engine;
    let height = rs.backend.as_ref().map_or(1, |b| b.size().1) as f32;
    let RenderState {
        scene,
        fx,
        geo,
        atmo,
        interp,
        motion,
        notes,
        ..
    } = rs;
    let Some(anim) = fx.anim.as_ref() else {
        return false;
    };
    let Some(mut out) = anim.output(Entity::from_bits(entity)) else {
        return false;
    };
    let source = fx.pose_sources.get(&entity).and_then(|&h| anim.skeleton(h));
    // og.motion's generated pose, when it has one: between ticks, blended
    // from the tick before's like og-anim's. Also sync rigid child node
    // transforms (`out.nodes`) when present so rigid accessories follow.
    let mut nodes_match = true;
    let (matrices, origin) = match motion.drawn(entity, alpha) {
        Some(m) if m.len() == out.palette.len() => {
            if let Some(nodes) = motion.drawn_nodes(entity, alpha)
                && nodes.len() == out.nodes.len()
            {
                out.nodes = nodes;
                // The shapes follow the pose drawn, not the simulation's.
                if let Some(&handle) = fx.pose_sources.get(&entity) {
                    let id = Entity::from_bits(entity);
                    anim.drive_nodes(id, handle, &out.nodes, &mut out.driven);
                }
            } else {
                nodes_match = false;
            }
            (m, "motion")
        }
        _ => (
            crate::present::interpolate::pose(interp, entity, alpha, &mut out, source.as_deref()),
            "anim",
        ),
    };
    let Some(info) = fx.models.get(&asset).cloned() else {
        return false;
    };
    if let Err(reason) = check_skin(
        fx,
        asset,
        fx.pose_sources[&entity],
        out.skin,
        Some(matrices.len()),
    ) {
        notes.push(format!("og.Model {} on entity {entity}: {reason}", info.id));
        fx.pose_issues.insert(
            entity,
            serde_json::json!({
                "model": info.id, "skin": out.skin, "paletteJoints": matrices.len(),
                "reason": reason,
            }),
        );
        return false;
    }
    if nodes_match {
        fx.drawn_soles.extend(out.sole_points(world_matrix));
    }
    fx.drawn_poses.insert(
        entity,
        (
            origin,
            if out.stepped && origin == "anim" {
                None
            } else {
                alpha
            },
        ),
    );
    let Some(skin) = fx.skins.get_mut(&info.id) else {
        return false;
    };
    let _ = ensure_skinned_meshes(scene, &info, skin, info.prim_mesh.len());
    let palette = scene.objects.joint_palettes.len() as u32;
    atmo.palettes.insert(entity, palette);
    scene.objects.joint_palettes.push(JointPalette { matrices });
    // JOINTS_0 indexes the skin of the mesh node. Build each additional
    // palette once from the interpolated pose, including for cloth.
    let mut palettes = Vec::new();
    if skin.skeleton.skins.len() > 1 && out.nodes.len() == skin.skeleton.nodes.len() {
        palettes.resize(skin.skeleton.skins.len(), palette);
        for &node in &info.part_nodes {
            let index = skin.deformation.node_skins[node];
            if index == og_anim::NONE || index == out.skin || palettes[index as usize] != palette {
                continue;
            }
            let mut matrices = Vec::new();
            skin.skeleton
                .palette_from_model(index, &out.nodes, &mut matrices);
            palettes[index as usize] = scene.objects.joint_palettes.len() as u32;
            scene.objects.joint_palettes.push(JointPalette { matrices });
        }
    }
    // og.Garment: its primitives drawn at the simulated points, posed by
    // this frame's palette (`crate::bind::garment::deformed`).
    let mut garment = crate::bind::garment::deformed(
        fx,
        scene,
        physics.as_ref(),
        entity,
        asset,
        world_matrix,
        palette,
        &palettes,
    );
    let lips = lip_weights(fx, engine, entity);
    #[cfg(not(feature = "publish"))]
    if let Some((ls, _)) = lips
        && ls.named
        && !world
            .has::<og_audio::AudioSource>(Entity::from_bits(ls.source))
            .unwrap_or(false)
    {
        notes.push(format!(
            "og.LipSync.named on {} overrides og.Blendshapes.speech with silence: {} has no og.AudioSource. Add a voice source there or remove og.LipSync for silent dialogue",
            Entity::from_bits(entity), Entity::from_bits(ls.source),
        ));
    }
    // (A model without og.Blendshapes blinks by its defaults.)
    let face = Some(
        world
            .get::<og_anim::Blendshapes>(Entity::from_bits(entity))
            .unwrap_or_default(),
    )
    .filter(|b| b.auto_blink || b.emotion != 0.0 || b.speech != 0.0);
    let skin = &fx.skins[&info.id];
    let meshes = skin.meshes.as_deref().unwrap_or(&[]);
    let mut identity = None;
    let bald = info.first_coat;
    // Parts and nodes line up unless the parts are not the model's own
    // (a bake's lightmapped parts): then every part is drawn.
    let nodes = (info.part_nodes.len() == parts.len()).then_some(&info.part_nodes);
    for (k, &(mesh, material, local)) in parts.iter().enumerate() {
        if nodes.is_some_and(|n| out.drawn.get(n[k]) == Some(&false)) || !look.hair && k >= bald {
            continue;
        }
        let p = info.primitive(mesh);
        let node = nodes.map(|n| n[k]);
        let index = node
            .and_then(|n| skin.deformation.node_skins.get(n))
            .copied()
            .unwrap_or(out.skin);
        let unbound = index == og_anim::NONE;
        let local = || {
            node.and_then(|n| out.nodes.get(n))
                .map_or(local, |pose| *pose * info.part_offsets[k])
        };
        // A rigid copy of a skinned mesh still owns its node transform.
        // Only morph targets need the skinned draw path in that case.
        let morph_only = unbound && skin.deformation.morphs.iter().any(|m| m.primitive == p);
        match meshes
            .get(p)
            .copied()
            .flatten()
            .filter(|_| !unbound || morph_only)
        {
            Some(skinned) => {
                let (transform, palette) = if unbound {
                    let id = *identity.get_or_insert_with(|| {
                        let id = scene.objects.joint_palettes.len() as u32;
                        scene.objects.joint_palettes.push(JointPalette {
                            matrices: vec![Mat4::IDENTITY],
                        });
                        id
                    });
                    (world_matrix * local(), id)
                } else {
                    (
                        world_matrix,
                        palettes.get(index as usize).copied().unwrap_or(palette),
                    )
                };
                let mut inst = SkinnedInstance::new(skinned, material, transform, palette);
                inst.fx = look.fx;
                inst.cast_shadows = look.cast;
                inst.receive_shadows = look.receive;
                if let Some((zero, vertices)) = node.and_then(|n| garment.remove(&(n, p))) {
                    inst.mesh = zero;
                    inst.deformed = Some(scene.objects.deformed_vertices.len() as u32);
                    scene.objects.deformed_vertices.push(vertices);
                    fx.deformed_keys.push(((entity, p), world_matrix));
                }
                if inst.mesh == skinned
                    && (out.mesh != og_anim::NONE || !out.driven.is_empty())
                    && let Some(&mesh) = info.prim_mesh.get(p)
                {
                    let weights = out.weights_for(mesh);
                    let n = inst.morph_weights.len().min(weights.len());
                    inst.morph_weights[..n].copy_from_slice(&weights[..n]);
                    if !out.driven.is_empty() {
                        let at = scene.objects.skinned_instances.len();
                        fx.driven_instances.push((entity, at, mesh));
                    }
                }
                // og.LipSync: the mouth on top of the pose's weights, on the
                // instance only.
                let mouth = lips.filter(|(ls, _)| {
                    ls.mesh < 0 || info.prim_mesh.get(p).copied() == Some(ls.mesh as u32)
                });
                if inst.deformed.is_none()
                    && (face.is_some() || mouth.is_some_and(|(ls, _)| ls.named))
                    && let Some(targets) = skin.deformation.morphs.iter().find(|m| m.primitive == p)
                {
                    expression(
                        &targets.names,
                        &mut inst.morph_weights,
                        face.as_ref(),
                        mouth.filter(|(ls, _)| ls.named).map(|(_, weights)| weights),
                        world.time().elapsed() as f32,
                        entity,
                    );
                }
                if inst.deformed.is_none()
                    && let Some((ls, weights)) = mouth
                    && !ls.named
                {
                    for (target, w) in [ls.jaw_morph, ls.oo_morph, ls.ee_morph]
                        .into_iter()
                        .zip(weights)
                    {
                        if let Some(slot) = inst.morph_weights.get_mut(target as usize) {
                            *slot = (*slot + w).clamp(0.0, 1.0);
                        }
                    }
                }
                if rs.draw.fx.particle_surface.is_some()
                    && (!unbound || !skin.deformation.streams.iter().any(|s| s.primitive == p))
                {
                    fx.surface_instances
                        .entry((entity, p))
                        .or_insert(scene.objects.skinned_instances.len());
                }
                scene.objects.skinned_instances.push(inst);
                fx.skinned_of.push(entity);
            }
            None => {
                let transform = world_matrix * local();
                let mesh = geo.coat_shown(scene, height, mesh, &transform);
                scene.objects.instances.push(og_render::Instance {
                    mesh,
                    material,
                    transform,
                    material_layer: None,
                    fx: look.fx,
                    cast_shadows: look.cast,
                    receive_shadows: look.receive,
                    sway: 0.0,
                });
                keys.push((entity, k as u32));
            }
        }
    }
    true
}

/// A baked clip of og.CrowdAnimation: its index in
/// `RenderScene::baked_clips`, its frames and the clip's seconds.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Baked {
    pub index: u32,
    pub frames: usize,
    pub seconds: f32,
}

/// One og.CrowdAnimation's fields.
#[derive(Clone)]
pub(crate) struct CrowdPlay {
    pub skeleton: u64,
    pub skin: u32,
    pub clip: u64,
    pub offset: f32,
    pub speed: f32,
    pub looping: bool,
    pub rate: f32,
    pub variation: f32,
    own: Individual,
    /// The makeup it is dealt from and what it was dealt; `skeleton` and
    /// `clip` are then its body's.
    pub made: Option<(u64, Arc<Makeup>, Dealt)>,
    /// The sphere it covers (none: its clip's own) and how it is baked.
    impostor: Option<(Option<(Vec3, f32)>, og_render::CrowdImpostor)>,
    fade: f32,
    tick_start: f64,
}

pub(crate) struct DrawnBaked {
    pub(crate) atlas: Result<(u32, u32, u32, f32), &'static str>,
    clip: u32,
    frame: f32,
    transform: Mat4,
    clock: CrowdClock,
    transition: Option<Transition>,
    skin: (u64, u32),
}

#[derive(Clone, Copy)]
struct Transition {
    clip: u32,
    frame: f32,
    start: f64,
    weight: f32,
}

impl Transition {
    fn sample(
        previous: &DrawnBaked,
        play: &CrowdPlay,
        clip: u32,
        seconds: f64,
    ) -> Option<(Self, f32)> {
        if play.fade <= 0.0 || play.tick_start < previous.clock.start {
            return None;
        }
        let mut from = if previous.clip != clip {
            Transition {
                clip: previous.clip,
                frame: previous.frame,
                start: play.tick_start,
                weight: 0.0,
            }
        } else {
            previous.transition?
        };
        let before = from.weight;
        let t = ((seconds - from.start) / f64::from(play.fade)).clamp(0.0, 1.0) as f32;
        from.weight = 1.0 - t * t * (3.0 - 2.0 * t);
        (before > 0.0 || from.weight > 0.0).then_some((from, before))
    }
}

#[derive(Clone, Copy)]
struct CrowdClock {
    start: f64,
    phase: f64,
    speed: f32,
    offset: f32,
}

impl CrowdClock {
    // Anchor changes to the start of the simulated step, not to a display
    // frame: drawing the same step at several blend alphas must not change it.
    fn advance(previous: Option<Self>, play: &CrowdPlay, length: f64) -> Self {
        let start = play.tick_start;
        let phase = match previous.filter(|p| p.start <= start) {
            Some(p) => {
                let t = p.sample(start);
                // Reverse immediately from a held endpoint, but preserve an
                // authored delay (negative offset) while speed is unchanged.
                let held = if !play.looping && p.speed != play.speed {
                    t.clamp(0.0, length)
                } else {
                    t
                };
                held + (f64::from(play.offset) - f64::from(p.offset))
            }
            None => f64::from(play.offset) + start * f64::from(play.speed),
        };
        Self {
            start,
            phase,
            speed: play.speed,
            offset: play.offset,
        }
    }

    fn sample(self, seconds: f64) -> f64 {
        self.phase + (seconds - self.start) * f64::from(self.speed)
    }
}

/// The entities with og.CrowdAnimation and its fields, read in place (a
/// crowd is thousands of rows: no JSON a row).
pub(crate) fn crowds(world: &World, rs: &RenderState) -> IdMap<u64, CrowdPlay> {
    use crate::host::codec::{Rec, Slot};
    let Some(layout) = rs.draw.fx.crowd.as_ref() else {
        return IdMap::new();
    };
    let slot = |key| Slot::of(layout, key);
    let (skeleton, skin, clip) = (slot("skeleton"), slot("skin"), slot("clip"));
    let fade = slot("fade");
    let (center, radius) = (slot("impostorCenter"), slot("impostorRadius"));
    let (views, frames) = (slot("impostorViews"), slot("impostorFrames"));
    let (size, elevation) = (slot("impostorSize"), slot("impostorElevation"));
    let (offset, speed, looping, rate) =
        (slot("offset"), slot("speed"), slot("loop"), slot("rate"));
    let (variation, seed, makeup) = (slot("variation"), slot("seed"), slot("makeup"));
    let time = world.time();
    let tick_start = time.tick.saturating_sub(1) as f64 / f64::from(time.rate);
    crate::present::extract::column_rows(world, layout)
        .iter()
        .map(|(e, v)| {
            let num = |s: &Slot, d: f64| v.num(s).unwrap_or(d);
            let radius = num(&radius, -1.0) as f32;
            let looping = v.flag(&looping).unwrap_or(true);
            let variation = num(&variation, 1.0) as f32;
            let seed = match v.uint(&seed) {
                Some(0) | None => u64::from(Entity::from_bits(e).index()),
                Some(seed) => seed,
            };
            let mut skeleton = num(&skeleton, 0.0) as u64;
            let mut clip = num(&clip, 0.0) as u64;
            let made = v
                .uint(&makeup)
                .and_then(|h| Some((h, rs.fx.makeups.get(&h)?.clone())));
            let made = made.map(|(h, m)| {
                let dealt = m.deal(seed);
                let body = &m.bodies[dealt.body];
                skeleton = body.skeleton;
                // Its own clip of the name; without one, the clip as it is,
                // on the bones of the same names.
                let asked = rs.fx.anim.as_ref().and_then(|a| a.clip(clip));
                if let Some(c) = asked
                    && let Some(own) = body.clips.iter().find(|(n, _)| *n == c.name)
                {
                    clip = own.1;
                }
                (h, m, dealt)
            });
            let mut own = match &made {
                Some((_, m, _)) => m.individual(seed, variation),
                None => Individual::of(seed, variation),
            };
            if !looping {
                // A blow lands when the game says: only a loop has a pace
                // and a stride of its own.
                (own.stride, own.pace, own.phase) = (1.0, 1.0, 0.0);
            }
            (
                e,
                CrowdPlay {
                    skeleton,
                    skin: num(&skin, 0.0) as u32,
                    clip,
                    offset: num(&offset, 0.0) as f32,
                    speed: num(&speed, 1.0) as f32 * own.pace,
                    looping,
                    variation,
                    own,
                    made,
                    impostor: (looping && radius != 0.0).then(|| {
                        (
                            (radius > 0.0).then(|| (col_vec3(&v, &center, Vec3::ZERO), radius)),
                            og_render::CrowdImpostor {
                                clip: 0,
                                views: num(&views, 16.) as u32,
                                frames: num(&frames, 16.) as u32,
                                size: num(&size, 64.) as u32,
                                elevation: num(&elevation, 10.) as f32,
                            },
                        )
                    }),
                    rate: num(&rate, 30.0) as f32,
                    fade: num(&fade, 0.0) as f32,
                    tick_start,
                },
            )
        })
        .collect()
}

/// Bakes `clip` ahead of its first draw, in every stride a crowd of
/// `variation` that loops it takes.
pub(crate) fn bake_ahead(
    fx: &mut FxState,
    scene: &mut og_render::RenderScene,
    (skeleton, skin, clip, rate): (u64, u32, u64, f32),
    looping: bool,
    variation: f32,
) {
    for stride in strides(if looping { variation } else { 0.0 }) {
        baked_clip(fx, scene, skeleton, skin, clip, rate, stride);
    }
}

/// Scene preparation and dynamic spawns share a single resident palette.
/// `stride`: how far the joints of a clip that loops swing against its own
/// (`individuals::swing`), 1 as it is.
pub(crate) fn baked_clip(
    fx: &mut FxState,
    scene: &mut og_render::RenderScene,
    skeleton: u64,
    skin: u32,
    clip: u64,
    rate: f32,
    stride: f32,
) -> Option<Baked> {
    let rate = if rate.is_finite() {
        rate.clamp(1.0, 120.0)
    } else {
        30.0
    };
    let key = (skeleton, skin, clip, rate.to_bits(), stride.to_bits());
    if let Some(&b) = fx.baked.get(&key) {
        return Some(b);
    }
    let of = match stride == 1.0 {
        true => None,
        false => Some(baked_clip(fx, scene, skeleton, skin, clip, rate, 1.0)?.index),
    };
    let anim = fx.anim.as_ref()?;
    let skel = anim.skeleton(skeleton)?;
    let joints = skel.skins.get(skin as usize)?.joints.len();
    if joints == 0 {
        return None;
    }
    let clip = if clip == 0 {
        None
    } else {
        Some(anim.clip(clip)?)
    };
    let seconds = clip.as_ref().map_or(0.0, |c| c.duration.max(0.0));
    let count = (((seconds * rate).ceil() as usize) + 1).clamp(2, 4096);
    let binding = clip.as_ref().map(|c| og_anim::bind(&skel, c));
    let mut frames = Vec::with_capacity(count * joints);
    let mut palette = Vec::with_capacity(joints);
    let mut poses: Vec<og_anim::Pose> = (0..count)
        .map(|k| {
            let mut pose = og_anim::Pose::rest(&skel);
            if let (Some(c), Some(b)) = (&clip, &binding) {
                let t = seconds * k as f32 / (count - 1) as f32;
                og_anim::sample(&skel, c, b, t, og_anim::NONE, &mut pose);
            }
            pose
        })
        .collect();
    if of.is_some() {
        swing(&mut poses, stride);
    }
    for mut pose in poses {
        skel.follow(&mut pose.nodes);
        skel.apply_node_constraints(&mut pose.nodes);
        skel.palette(skin, &pose.nodes, &mut palette);
        frames.extend_from_slice(&palette);
    }
    let clips = &mut scene.objects.baked_clips;
    let slot = clips
        .iter()
        .position(|c| c.frames.is_empty())
        .unwrap_or(clips.len());
    let index = slot as u32;
    let baked = og_render::BakedClip {
        joints: joints as u32,
        frames: frames.into(),
        of,
    };
    if slot == clips.len() {
        clips.push(baked);
    } else {
        clips[slot] = baked;
    }
    let b = Baked {
        index,
        frames: count,
        seconds,
    };
    fx.baked.insert(key, b);
    Some(b)
}

/// Only retired assets lose their clocks. Other transitions keep stable indices.
pub(crate) fn release_bakes(
    rs: &mut RenderState,
    skeletons: &std::collections::BTreeSet<u64>,
    clips: &std::collections::BTreeSet<u64>,
) {
    rs.fx.layers.forget(&mut rs.scene);
    let slots = &mut rs.scene.objects.baked_clips;
    rs.fx.baked.retain(|&(s, _, c, ..), b| {
        let retire = skeletons.contains(&s) || clips.contains(&c);
        if retire {
            slots[b.index as usize] = Default::default();
            for skin in rs.fx.skins.values_mut() {
                skin.spheres.remove(&b.index);
            }
        }
        !retire
    });
    for history in [&mut rs.fx.drawn_baked, &mut rs.fx.baked_now] {
        history.retain(|_, pose| {
            if pose
                .transition
                .is_some_and(|t| slots[t.clip as usize].frames.is_empty())
            {
                pose.transition = None;
            }
            !slots[pose.clip as usize].frames.is_empty()
        });
    }
    while slots.last().is_some_and(|c| c.frames.is_empty()) {
        slots.pop();
    }
}

/// Part `k` of a model, `p`, as a crowd draws it, with the model's coarser
/// levels where it has any. `None`: it is not skinned.
pub(super) fn crowd_part(
    info: &ModelInfo,
    meshes: &[Option<MeshHandle>],
    skin_levels: &[Vec<MeshHandle>],
    lods: Option<&crate::present::extract::ModelLods>,
    k: usize,
    &(mesh, material, _): &(MeshHandle, og_render::MaterialHandle, Mat4),
) -> Option<og_render::CrowdPart> {
    let p = info.primitive(mesh);
    let full = meshes.get(p).copied().flatten()?;
    let coarser = skin_levels.get(p).map_or(&[][..], |l| l.as_slice());
    let most = lods.map_or(1, |_| og_render::MAX_CROWD_LEVELS);
    let level = |l| lods.map_or(material, |m| m.material(k, l, material));
    Some(og_render::CrowdPart {
        levels: std::iter::once(full)
            .chain(coarser.iter().copied())
            .take(most)
            .collect(),
        material,
        level_materials: (0..=coarser.len()).take(most).map(level).collect(),
    })
}

/// Whether cards can be baked of parts of `materials`.
pub(super) fn carded(
    scene: &og_render::RenderScene,
    mut materials: impl Iterator<Item = og_render::MaterialHandle>,
) -> bool {
    materials.all(|material| {
        scene.material_shader(material).is_none()
            && scene
                .standard_material(material)
                .is_some_and(|m| m.transparent == 0 && m.transmission == 0.0 && m.dissolve == 0.0)
    })
}

fn crowd_parts_match(
    existing: &[og_render::CrowdPart],
    parts: &[(MeshHandle, og_render::MaterialHandle, Mat4)],
    info: &ModelInfo,
    meshes: &[Option<MeshHandle>],
    skin_levels: &[Vec<MeshHandle>],
    lods: Option<&crate::present::extract::ModelLods>,
) -> bool {
    let most = og_render::MAX_CROWD_LEVELS;
    let mut ei = 0usize;
    for (part, &(mesh, material, _)) in parts.iter().enumerate() {
        let p = info.primitive(mesh);
        let Some(m) = meshes.get(p).copied().flatten() else {
            continue;
        };
        let Some(ep) = existing.get(ei) else {
            return false;
        };
        ei += 1;
        if ep.material != material {
            return false;
        }
        let coarser = skin_levels.get(p).map_or(&[][..], |l| l.as_slice());
        let count = if lods.is_some() {
            (1 + coarser.len()).min(most)
        } else {
            1
        };
        if ep.levels.len() != count || ep.level_materials.len() != count {
            return false;
        }
        if ep.levels[0] != m || ep.levels[1..] != coarser[..count - 1] {
            return false;
        }
        for (k, &mat) in ep.level_materials.iter().enumerate().take(count) {
            let expected_mat = lods.map_or(material, |l| l.material(part, k, material));
            if mat != expected_mat {
                return false;
            }
        }
    }
    ei == existing.len()
}

/// Draws a model played by og.CrowdAnimation (`crowd`) on the GPU: its
/// skinned primitives as skinned instances posed by the shared baked clip
/// at the frame of `seconds` (the world's time, between ticks on a frame
/// drawn between them), with the frame before's clip, frame and transform
/// for TAA; its other parts (hair among them) as instances carried by the
/// joints they hang from.
/// `false` when it cannot (no skin data or skeleton yet): the caller draws
/// the model at its bind pose.
#[allow(clippy::too_many_arguments)]
pub(crate) fn crowd_model(
    rs: &mut RenderState,
    entity: u64,
    asset: u64,
    world_matrix: Mat4,
    seconds: f64,
    crowd: &CrowdPlay,
    parts: &[(MeshHandle, og_render::MaterialHandle, Mat4)],
    lods: Option<&crate::present::extract::ModelLods>,
    look: ModelLook,
    models: Models,
    keys: &mut Vec<(u64, u32)>,
) -> bool {
    let height = rs.backend.as_ref().map_or(1, |b| b.size().1) as f32;
    let world_matrix = world_matrix * Mat4::from_scale(crowd.own.scale);
    let mut look = look;
    look.fx.tint *= crowd.own.tint;
    let RenderState { scene, fx, geo, .. } = rs;
    if crowd.skeleton == 0 || !fx.models.contains_key(&asset) {
        return false;
    }
    if let Err(reason) = check_skin(fx, asset, crowd.skeleton, crowd.skin, None) {
        rs.notes
            .push(format!("og.CrowdAnimation on entity {entity}: {reason}"));
        fx.pose_issues.insert(
            entity,
            serde_json::json!({"model": fx.models[&asset].id, "skin":crowd.skin, "reason":reason}),
        );
        return false;
    }
    let Some(Baked {
        index: clip,
        frames: count,
        seconds: length,
    }) = baked_clip(
        fx,
        scene,
        crowd.skeleton,
        crowd.skin,
        crowd.clip,
        crowd.rate,
        crowd.own.stride,
    )
    else {
        let reason = format!(
            "cannot bake clip {} for skin {}: missing clip or empty skin",
            crowd.clip, crowd.skin
        );
        rs.notes
            .push(format!("og.CrowdAnimation on entity {entity}: {reason}"));
        fx.pose_issues.insert(entity, serde_json::json!({"model":fx.models[&asset].id, "skin":crowd.skin, "clip":crowd.clip,"reason":reason}));
        return false;
    };
    let Some(info) = fx.models.get(&asset) else {
        return false;
    };
    let Some(skin) = fx.skins.get_mut(&info.id) else {
        return false;
    };
    ensure_skinned_meshes(scene, info, skin, info.prim_mesh.len());
    // Every stride of a clip shares the cards of the clip's own.
    let shown = scene.objects.baked_clips[clip as usize].of.unwrap_or(clip);
    let covered = crowd.impostor.and_then(|(sphere, settings)| {
        if let Some((center, radius)) = sphere {
            return Some((center, radius, settings));
        }
        let posed = skin.meshes.iter().flatten().copied().flatten();
        let held = skin.spheres.entry(shown);
        let (center, radius) = (*held.or_insert_with(|| scene.clip_sphere(posed, shown)))?;
        // Only the copies whose texel covers under two pixels: a crowd that
        // stays close bakes no atlas.
        let scale = world_matrix.x_axis.truncate().length();
        let per_unit = og_render::lod::pixels_per_unit(
            &scene.frame.camera,
            world_matrix.transform_point3(center),
            radius * scale,
            height,
        );
        let texel = 2.0 * radius / settings.resolved().2 as f32;
        (texel * scale * per_unit < 2.0).then_some((center, radius, settings))
    });
    ensure_skinned_meshes(scene, info, skin, info.prim_mesh.len());
    skin.hung.entry(crowd.skin).or_insert_with(|| {
        let nodes = 0..skin.skeleton.nodes.len() as u32;
        let over = nodes.map(|n| skin.skeleton.joint_over(crowd.skin, n));
        over.collect()
    });
    let skin = &fx.skins[&info.id];
    let (meshes, skin_levels) = (skin.meshes.as_deref().unwrap_or(&[]), &*skin.levels);
    let hung = &skin.hung[&crowd.skin];
    // The clip's time, then its frame (in f64: a world hours old keeps
    // its sub-frame precision).
    let length = f64::from(length);
    let skin_key = (crowd.skeleton, crowd.skin);
    let previous = fx.drawn_baked.get(&entity).filter(|p| p.skin == skin_key);
    let transition = previous.and_then(|p| Transition::sample(p, crowd, clip, seconds));
    let clock = CrowdClock::advance(
        previous.filter(|p| p.clip == clip).map(|p| p.clock),
        crowd,
        length,
    );
    let t = clock.sample(seconds) + f64::from(crowd.own.phase) * length;
    let t = if length <= 0.0 {
        0.0
    } else if crowd.looping {
        t.rem_euclid(length)
    } else {
        t.clamp(0.0, length)
    };
    let frame = if length > 0.0 {
        (t / length * (count - 1) as f64) as f32
    } else {
        0.0
    };
    let (previous_clip, previous_frame, previous_transform) = previous
        .map(|p| (p.clip, p.frame, p.transform))
        .unwrap_or((clip, frame, world_matrix));
    let pose = og_render::BakedPose {
        clip,
        frame,
        previous_clip,
        previous_frame,
        previous_transform,
    };
    // Its skinned parts draw as a member of the frame's crowd of the same
    // parts (og-render's crowd.rs: culled, compacted and drawn on the GPU),
    // each with the model's coarser levels, drawn where their error shows
    // under a pixel; its rigid parts as instances.
    let bald = info.first_coat;
    let has_skinned = parts.iter().any(|&(mesh, ..)| {
        meshes
            .get(info.primitive(mesh))
            .copied()
            .flatten()
            .is_some()
    });
    let mut atlas = Err("no skinned parts");
    let mut dressed = None;
    if has_skinned {
        let mut member = og_render::CrowdMember::new(world_matrix, clip, frame);
        member.pose = pose;
        if let Some((from, before)) = transition {
            member.fade = Some(og_render::CrowdFade {
                clip: from.clip,
                frame: from.frame,
                weight: from.weight,
                previous_weight: before,
            });
        }
        member.fx = look.fx;
        member.receive_shadows = look.receive;
        let mirrored = og_render::mirrors(&world_matrix);
        let materials = parts.iter().map(|p| p.1);
        let sphere = covered
            .filter(|_| parts.len() <= og_render::MAX_SHADER_PARAMS && carded(scene, materials));
        atlas = match sphere {
            _ if !crowd.looping => Err("non-looping clip"),
            _ if crowd.impostor.is_none() => Err("impostorRadius is zero"),
            None if parts.len() > og_render::MAX_SHADER_PARAMS => Err("too many parts"),
            None if covered.is_none() => Err("near the camera"),
            None => Err("unsupported material"),
            Some(_) if transition.is_some() => Err("cross-fading"),
            Some((_, _, settings)) => Ok(settings.resolved()),
        };
        if let Some((handle, makeup, dealt)) = &crowd.made {
            let stands = Standing {
                member,
                shown,
                cast: look.cast,
            };
            dressed = Some((*handle, makeup, dealt, stands));
        } else {
            let at = scene.objects.crowds.iter().position(|c| {
                c.cast_shadows == look.cast
                    && c.mirrored() == mirrored
                    && c.impostor
                        .map(|i| (i.clip, c.center, c.radius, i.resolved()))
                        == sphere.map(|(center, radius, i)| (shown, center, radius, i.resolved()))
                    && crowd_parts_match(&c.parts, parts, info, meshes, skin_levels, lods)
            });
            let row = match at {
                Some(i) => &mut scene.objects.crowds[i],
                None => {
                    let skinned: Vec<og_render::CrowdPart> = parts
                        .iter()
                        .enumerate()
                        .filter_map(|(k, p)| crowd_part(info, meshes, skin_levels, lods, k, p))
                        .collect();
                    // The levels' errors and the sphere they are measured
                    // from: the model's, as its unposed instances draw by.
                    let levels = skinned.iter().map(|p| p.levels.len()).max().unwrap_or(1);
                    let (errors, center, radius) = match lods {
                        Some(l) if levels > 1 => (
                            (0..levels).map(|k| l.mesh_error(k)).collect(),
                            l.center,
                            l.radius,
                        ),
                        _ => (vec![0.0], Vec3::ZERO, 0.0),
                    };
                    let (center, radius) = sphere.map_or((center, radius), |(c, r, _)| (c, r));
                    scene.objects.crowds.push(og_render::Crowd {
                        parts: skinned,
                        errors,
                        center,
                        radius,
                        impostor: sphere
                            .map(|(_, _, i)| og_render::CrowdImpostor { clip: shown, ..i }),
                        cast_shadows: look.cast,
                        ..Default::default()
                    });
                    scene.objects.crowds.last_mut().expect("just pushed")
                }
            };
            row.members.push(member);
        }
    }
    fx.baked_now.insert(
        entity,
        DrawnBaked {
            atlas,
            clip,
            frame,
            transform: world_matrix,
            clock,
            transition: transition.map(|(from, _)| from),
            skin: skin_key,
        },
    );
    // Blended as the shader blends the skin they are on.
    let clips = &scene.objects.baked_clips;
    let carried = |joint| {
        let now = clips[clip as usize].joint(joint, frame);
        transition.map_or(now, |(from, _)| {
            let before = clips[from.clip as usize].joint(joint, from.frame);
            before * from.weight + now * (1.0 - from.weight)
        })
    };
    // (Parts that are not the model's own, a bake's, have no nodes.)
    let nodes = (info.part_nodes.len() == parts.len()).then_some(&info.part_nodes);
    for (k, &(mesh, material, local)) in parts.iter().enumerate() {
        let p = info.primitive(mesh);
        match meshes.get(p).copied().flatten() {
            Some(_) => {}
            None if !look.hair && k >= bald => {}
            None => {
                let mut fx = look.fx;
                if let Some((_, makeup, dealt)) = &crowd.made {
                    let Some(colour) = makeup.bare(dealt, k) else {
                        continue;
                    };
                    fx.tint *= colour;
                }
                let hung = nodes.and_then(|n| *hung.get(n[k])?);
                let local = hung.map_or(local, |(joint, bind)| carried(joint) * bind * local);
                let transform = world_matrix * local;
                let mesh = geo.coat_shown(scene, height, mesh, &transform);
                scene.objects.instances.push(og_render::Instance {
                    mesh,
                    material,
                    transform,
                    material_layer: None,
                    fx,
                    cast_shadows: look.cast,
                    receive_shadows: look.receive,
                    sway: 0.0,
                });
                keys.push((entity, k as u32));
            }
        }
    }
    if let Some((handle, makeup, dealt, mut stands)) = dressed {
        lay_dirt(&mut rs.scene, &mut stands.member, makeup, dealt);
        dress(rs, (handle, makeup, dealt), models, &stands, covered);
    }
    true
}

/// The mud and dust a member was dealt, as og.Weathered's on it.
fn lay_dirt(
    scene: &mut og_render::RenderScene,
    member: &mut og_render::CrowdMember,
    makeup: &makeup::Makeup,
    d: &Dealt,
) {
    let worn = &mut scene.objects.worn;
    // (An instance names its record in 16 bits.)
    if d.mud.max(d.dust) <= 0.0 || worn.len() >= usize::from(u16::MAX) {
        return;
    }
    let (origin, scale) = (
        member.transform.w_axis.y,
        member.transform.y_axis.truncate().length(),
    );
    worn.push(og_render::Worn {
        mud_line: origin + makeup.mud_line(d) * scale,
        mud: d.mud,
        mud_wet: 0.35,
        dust: d.dust,
        line: origin,
        ..Default::default()
    });
    member.fx.worn = worn.len() as u16;
}

#[cfg(test)]
mod tests {
    use super::{CrowdClock, CrowdPlay, DrawnBaked, Mat4, Transition};

    #[test]
    fn crowd_bakes_share_slots_without_aliasing_released_assets() {
        let mut rs = super::RenderState::new(serde_json::json!({}));
        let mut world = og_ecs::World::new(&Default::default()).unwrap();
        let anim = og_anim::install(&mut world).unwrap();
        let skeleton = og_anim::SkeletonAsset {
            nodes: vec![og_anim::SkeletonNode {
                name: "root".into(),
                parent: og_anim::NONE,
                mesh: og_anim::NONE,
                rest: Default::default(),
            }],
            skins: vec![og_anim::Skin {
                name: "body".into(),
                joints: vec![0],
                inverse_bind: vec![Mat4::IDENTITY],
            }],
            ..Default::default()
        };
        anim.add_skeleton(1, skeleton.clone()).unwrap();
        anim.add_skeleton(2, skeleton).unwrap();
        rs.fx.anim = Some(anim);
        let bake = |rs: &mut super::RenderState, s| {
            super::baked_clip(&mut rs.fx, &mut rs.scene, s, 0, 0, 30., 1.)
                .unwrap()
                .index
        };
        assert_eq!(bake(&mut rs, 1), 0);
        assert_eq!(bake(&mut rs, 2), 1);
        for _ in 0..16 {
            super::release_bakes(&mut rs, &[1].into(), &Default::default());
            assert!(rs.scene.objects.baked_clips[0].frames.is_empty());
            assert_eq!(bake(&mut rs, 2), 1);
            assert_eq!(bake(&mut rs, 1), 0);
        }
        super::release_bakes(&mut rs, &[1, 2].into(), &Default::default());
        assert!(rs.scene.objects.baked_clips.is_empty() && rs.fx.baked.is_empty());
    }

    /// A member drawn from its clip's bake stands as og.anim poses the clip.
    #[test]
    fn a_crowds_bake_lifts_the_collarbone_of_a_raised_arm() {
        use og_core::glam::{Quat, Vec3};
        let node = |name: &str, parent| og_anim::SkeletonNode {
            name: name.into(),
            parent,
            mesh: og_anim::NONE,
            rest: Default::default(),
        };
        let raised = og_core::math::quat_from_axis_angle(Vec3::Z, 1.2);
        let skeleton = og_anim::SkeletonAsset {
            nodes: vec![node("collar", og_anim::NONE), node("arm", 0)],
            skins: vec![og_anim::Skin {
                name: "body".into(),
                joints: vec![0, 1],
                inverse_bind: vec![Mat4::IDENTITY; 2],
            }],
            follows: vec![og_bundle::format::FollowRow {
                node: 0,
                source: 1,
                share: 0.33,
                x: 1.0,
                y: 0.0,
                z: 0.0,
                up_x: 0.0,
                up_y: 1.0,
                up_z: 0.0,
            }],
            ..Default::default()
        };
        let clip = og_anim::ClipAsset {
            name: "raised".into(),
            duration: 1.0,
            rate: 1.0,
            source_rate: 1.0,
            frames: 2,
            channels: vec![og_anim::Channel {
                node: 1,
                node_name: "arm".into(),
                path: og_anim::ChannelPath::Rotation,
                step: false,
                lanes: 4,
                samples: raised.to_array().repeat(2).into(),
            }],
            events: vec![],
        };
        let mut world = og_ecs::World::new(&Default::default()).unwrap();
        let anim = og_anim::install(&mut world).unwrap();
        anim.add_skeleton(1, skeleton).unwrap();
        anim.add_clip(2, clip).unwrap();
        let mut rs = super::RenderState::new(serde_json::json!({}));
        rs.fx.anim = Some(anim);
        super::baked_clip(&mut rs.fx, &mut rs.scene, 1, 0, 2, 30., 1.).unwrap();
        for frame in rs.scene.objects.baked_clips[0].frames.chunks(2) {
            let turn = |m: &Mat4| Quat::from_mat4(m).to_scaled_axis().z;
            assert!((turn(&frame[0]) - 0.33 * 1.2).abs() < 1e-3, "{}", frame[0]);
            assert!((turn(&frame[1]) - 1.2).abs() < 1e-3, "{}", frame[1]);
        }
    }

    #[test]
    fn crowd_fade_keeps_the_outgoing_pose_through_the_last_motion_vector() {
        let play = CrowdPlay {
            skeleton: 1,
            skin: 0,
            clip: 2,
            offset: 0.0,
            speed: 1.0,
            looping: true,
            rate: 30.0,
            variation: 0.0,
            own: super::Individual::NONE,
            made: None,
            impostor: None,
            fade: 0.25,
            tick_start: 12.0,
        };
        let mut drawn = DrawnBaked {
            atlas: Err("impostorRadius is zero"),
            clip: 1,
            frame: 3.75,
            transform: Mat4::IDENTITY,
            clock: CrowdClock::advance(None, &play, 1.0),
            transition: None,
            skin: (1, 0),
        };
        let (start, _) = Transition::sample(&drawn, &play, 2, 12.0).unwrap();
        assert_eq!(start.weight, 1.0);
        drawn.clip = 2;
        drawn.frame = 8.0;
        drawn.transition = Some(start);
        let (mid, last) = Transition::sample(&drawn, &play, 2, 12.125).unwrap();
        assert_eq!((mid.clip, mid.frame, mid.weight, last), (1, 3.75, 0.5, 1.0));
        drawn.transition = Some(mid);
        let (end, last) = Transition::sample(&drawn, &play, 2, 12.25).unwrap();
        assert_eq!((end.weight, last), (0.0, 0.5));
        drawn.transition = Some(end);
        assert!(Transition::sample(&drawn, &play, 2, 12.3).is_none());
    }

    #[test]
    fn crowd_speed_changes_only_advance_the_current_step() {
        let mut play = CrowdPlay {
            skeleton: 1,
            skin: 0,
            clip: 2,
            offset: 0.25,
            speed: 1.0,
            looping: true,
            rate: 30.0,
            variation: 0.0,
            own: super::Individual::NONE,
            made: None,
            impostor: None,
            fade: 0.0,
            tick_start: 3600.0,
        };
        let first = CrowdClock::advance(None, &play, 1.0);
        play.tick_start += 0.125;
        play.speed = 0.5;
        let slow = CrowdClock::advance(Some(first), &play, 1.0);
        assert_eq!(slow.sample(play.tick_start), 3600.375);
        assert_eq!(slow.sample(play.tick_start + 0.0625), 3600.40625);
        let repeated = CrowdClock::advance(Some(slow), &play, 1.0);
        play.tick_start += 0.125;
        play.speed = 0.0;
        let paused = CrowdClock::advance(Some(repeated), &play, 1.0);
        assert_eq!(paused.sample(3601.0), 3600.4375);
        play.tick_start = 3601.0;
        play.offset += 0.25;
        play.speed = -1.0;
        let reverse = CrowdClock::advance(Some(paused), &play, 1.0);
        assert_eq!(reverse.sample(3601.125), 3600.5625);

        play.looping = false;
        let reverse = CrowdClock::advance(Some(paused), &play, 1.0);
        assert_eq!(reverse.sample(3601.5), 0.75);
    }
}

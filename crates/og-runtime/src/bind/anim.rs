//! The IDL's `anim` module and `og.load.animation` over og-anim.
//!
//! Every world gets og-anim's `og.anim` system ([`install`]) after the game's
//! systems and before the UI's end and physics, so the players, graph
//! parameters and IK targets game code set this tick are posed this tick,
//! and root motion reaches og.Transform before the physics step reads it.
//! The components are the IDL's records: the world registers their layout
//! from `api/anim.rs` first and og-anim adopts it (`tests/modules.rs` keeps the
//! two equal); `og.AnimationEvent` carries a `str64` name, so og-anim
//! registers it and the runtime reads it through og-anim's layout.
//!
//! Assets (skeletons, clips, graphs) are not world state: they live per
//! engine in [`AnimAssets`] under handles minted here (generation 1, as the
//! load module's), and a hot reload registers them again in the new world's
//! system. A model loaded twice answers the same handles.
//!
//! The joint palettes and blendshape weights og-anim computes each tick are
//! drawn by extraction (`crate::present::fx::posed_model`): an entity with og.Model
//! and og.Skeleton draws its skinned primitives as og-render skinned
//! instances under its palette, its morph targets with its og.Blendshapes
//! weights; the skinned copies of the primitives are made from the
//! `#anim` blob's streams the first time such an entity is drawn.

mod makeup;
mod refresh;
pub(crate) use refresh::Revision;

pub use makeup::og_anim_crowd_makeup;

use crate::engine::{Engine, engine};
use crate::host::wire::{
    self, Animation, ClipInfo, GraphDesc, HumanBone, Humanoid, HumanoidDesc, MirrorDesc,
    RetargetDesc, ToJson,
};
use og_anim::cooked::BundleAnim;
use og_anim::{AnimationSystem, ClipAsset, GraphAsset, HumanoidMap, SkeletonAsset};
use og_core::IdMap;
use serde_json::json;
use std::collections::BTreeMap;
use std::sync::Arc;

/// The record og-anim registers itself (its `name` is a `str64`).
pub(crate) const REGISTERED_BY_ANIM: &[&str] = &["og.AnimationEvent"];

/// Immutable model-space deformation data shared by simulation and drawing.
#[derive(Clone, Default, Debug)]
pub(crate) struct Deformation {
    pub node_skins: Arc<[u32]>,
    pub streams: Arc<[og_anim::cooked::SkinStream]>,
    pub morphs: Arc<[og_anim::cooked::MorphTargets]>,
}

/// Retarget the caller's copy of this tick's output, never the entity's
/// primary palette. Mesh consumers share the pose, not the joint order.
pub(crate) fn select_skin(pose: &mut og_anim::AnimOutput, skeleton: &SkeletonAsset, skin: u32) {
    if skin != pose.skin {
        skeleton.palette_from_model(skin, &pose.nodes, &mut pose.palette);
        pose.skin = skin;
    }
}

/// An engine's animation assets, by handle.
#[derive(Clone, Default)]
pub(crate) struct AnimAssets {
    next: u64,
    skeletons: IdMap<u64, SkeletonAsset>,
    clips: IdMap<u64, ClipAsset>,
    graphs: IdMap<u64, GraphAsset>,
    /// What og.load.animation answered per model id, so a second load answers the same handles.
    loaded: BTreeMap<String, Arc<Animation>>,
    pub(crate) deformation: BTreeMap<String, Deformation>,
    /// Cooked graphs loaded by asset id, for both skeletal and 2D targets.
    graph_ids: BTreeMap<String, u64>,
    /// The source skeletons whose missing limbs were warned of.
    limbs_warned: std::collections::HashSet<u64>,
    /// What og.anim.retarget answered per (clip, source, target,
    /// options), so asking again answers the same clip.
    retargeted: BTreeMap<(u64, u64, u64, og_anim::RetargetOptions), ClipInfo>,
    worn: IdMap<u64, (u64, Arc<og_anim::FootRig>)>,
    foot_rigs: BTreeMap<u64, Arc<og_anim::FootRig>>,
    /// What og.anim.crowdMakeup answered per desc, as it was given.
    makeups: BTreeMap<Vec<u8>, u64>,
    /// What og.anim.mirror answered per (clip, skeleton).
    mirrored: BTreeMap<(u64, u64), ClipInfo>,
    /// Source bundle index for cooked animation assets and graphs.
    pub(crate) anim_bundles: BTreeMap<String, usize>,
    pub(crate) graph_bundles: BTreeMap<u64, usize>,
}

impl AnimAssets {
    /// Handle sets owned by `bundle`: `(skeletons, clips, graphs)`.
    pub(crate) fn bundle_handles(
        &self,
        bundle: usize,
    ) -> (
        std::collections::BTreeSet<u64>,
        std::collections::BTreeSet<u64>,
        std::collections::BTreeSet<u64>,
    ) {
        let mut skeletons = std::collections::BTreeSet::new();
        let mut clips = std::collections::BTreeSet::new();
        for (id, &owner) in &self.anim_bundles {
            if owner == bundle
                && let Some(anim) = self.loaded.get(id)
            {
                skeletons.insert(anim.skeleton);
                clips.extend(anim.clips.iter().map(|c| c.clip));
            }
        }
        let mut graphs: std::collections::BTreeSet<u64> = self
            .graph_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(&h, _)| h)
            .collect();
        // Mirroring and retargeting can alternate in either order.
        loop {
            let before = clips.len();
            for (&(clip, src, dst, _), info) in &self.retargeted {
                if clips.contains(&clip) || skeletons.contains(&src) || skeletons.contains(&dst) {
                    clips.insert(info.clip);
                }
            }
            for (&(clip, skel), info) in &self.mirrored {
                if clips.contains(&clip) || skeletons.contains(&skel) {
                    clips.insert(info.clip);
                }
            }
            if clips.len() == before {
                break;
            }
        }
        for (&handle, graph) in &self.graphs {
            if graph.clips().iter().any(|clip| clips.contains(clip)) {
                graphs.insert(handle);
            }
        }
        (skeletons, clips, graphs)
    }

    /// Drops the crowd makeups `gone`, made of a released bundle's models.
    pub(crate) fn forget_makeups(&mut self, gone: &std::collections::BTreeSet<u64>) {
        self.makeups.retain(|_, h| !gone.contains(h));
    }

    /// Removes cached animation assets owned by `bundle`, returning released graph handles.
    pub(crate) fn release_bundle(&mut self, bundle: usize) -> std::collections::BTreeSet<u64> {
        let (skeletons, clips, graphs) = self.bundle_handles(bundle);
        let anim_ids: Vec<String> = self
            .anim_bundles
            .iter()
            .filter(|(_, owner)| **owner == bundle)
            .map(|(id, _)| id.clone())
            .collect();
        for id in anim_ids {
            self.anim_bundles.remove(&id);
            self.loaded.remove(&id);
            self.deformation.remove(id.trim_end_matches("#anim"));
        }
        for h in &skeletons {
            self.skeletons.remove(h);
        }
        self.foot_rigs.retain(|s, _| !skeletons.contains(s));
        for h in &clips {
            self.clips.remove(h);
            self.worn.remove(h);
        }
        self.retargeted
            .retain(|_, info| !clips.contains(&info.clip));
        self.mirrored.retain(|_, info| !clips.contains(&info.clip));
        self.graph_ids.retain(|_, h| !graphs.contains(h));
        for h in &graphs {
            self.graphs.remove(h);
            self.graph_bundles.remove(h);
        }
        graphs
    }
    fn mint(&mut self) -> u64 {
        self.next += 1;
        self.next | (1u64 << 32)
    }

    // Called by the reloader, which a publish build has not.
    /// Registers every asset with `system` (a reloaded world's).
    #[cfg_attr(feature = "publish", allow(dead_code))]
    pub(crate) fn replay(&self, system: &AnimationSystem) {
        for (h, s) in &self.skeletons {
            let _ = system.add_skeleton(*h, s.clone());
        }
        for (h, c) in &self.clips {
            let _ = system.add_clip_with_rig(*h, c.clone(), self.worn.get(h).cloned());
        }
        for (h, g) in &self.graphs {
            let _ = system.add_graph(*h, g.clone());
        }
    }
}

/// Registers the records og-anim owns the layout of (before the game's
/// systems, which may read `og.AnimationEvent`), as the runtime reads them.
pub(crate) fn register_records(
    world: &mut og_ecs::World,
) -> Result<Vec<crate::host::codec::Layout>, String> {
    world
        .register::<og_anim::AnimationEvent>()
        .map_err(|e| e.reason().to_string())?;
    REGISTERED_BY_ANIM
        .iter()
        .map(|name| {
            let id = world.id_by_name(name).map_err(|e| e.reason().to_string())?;
            let schema = world.schema(id).map_err(|e| e.reason().to_string())?;
            Ok(crate::host::codec::Layout::from_schema(
                schema,
                crate::host::codec::RecordKind::Event,
            ))
        })
        .collect()
}

/// Puts og-anim on a world being assembled: after the game's systems.
pub(crate) fn install(
    world: &mut og_ecs::World,
    step: Option<og_anim::StepDefault>,
) -> Result<AnimationSystem, String> {
    og_anim::install_with(world, step).map_err(|e| e.reason().to_string())
}

/// Connect animation's environment to live physics queries and swept
/// controller motion in a natively assembled world. Schedule animation
/// before physics, with physics query initialization before animation.
pub fn connect_animation_physics(
    world: &mut og_ecs::World,
    anim: &AnimationSystem,
    physics: og_physics::PhysicsSystem,
    surfaces: Option<Surfaces>,
) -> og_core::Result<()> {
    use og_core::Reflect;
    world.register::<og_physics::CharacterController>()?;
    world.grant(
        og_anim::SYSTEM_NAME,
        &[og_physics::CharacterController::NAME],
    )?;
    let drawn = match surfaces {
        Some(s) => {
            world.grant(og_anim::SYSTEM_NAME, &["og.Mesh", "og.Model"])?;
            Some(Drawn {
                ids: [world.id_by_name("og.Mesh")?, world.id_by_name("og.Model")?],
                surfaces: s,
            })
        }
        None => None,
    };
    anim.set_environment(PhysicsEnvironment(physics, drawn));
    Ok(())
}

/// How far over or under the ground a sole put down on it may be (m).
const SOLE: f32 = 0.25;

/// The og.CharacterController that carries `skeleton`: its own, or its parent's.
fn controller(
    ctx: &og_ecs::SystemContext<'_>,
    skeleton: og_ecs::Entity,
) -> og_core::Result<Option<(og_ecs::Entity, og_physics::CharacterController)>> {
    if let Some(c) = ctx.try_get::<og_physics::CharacterController>(skeleton)? {
        return Ok(Some((skeleton, c)));
    }
    let Some(parent) = ctx
        .try_get::<og_ecs::transform::Parent>(skeleton)?
        .filter(|p| p.entity != 0)
    else {
        return Ok(None);
    };
    let parent = og_ecs::Entity::from_bits(parent.entity);
    Ok(ctx
        .try_get::<og_physics::CharacterController>(parent)?
        .map(|c| (parent, c)))
}

/// The triangles of a drawn asset.
type Triangles = Box<dyn Fn(og_anim::Surface) -> Option<Vec<[glam::Vec3; 3]>> + Send + Sync>;

/// A record that draws something, and where in it stand what and whether.
struct Draws {
    layout: crate::host::codec::Layout,
    what: crate::host::codec::Slot,
    visible: crate::host::codec::Slot,
}

/// What a hand closes on: og.Mesh and og.Model, and their surfaces.
pub struct Surfaces {
    draws: [Draws; 2],
    triangles: Triangles,
}

struct Drawn {
    ids: [og_ecs::SchemaId; 2],
    surfaces: Surfaces,
}

/// The surfaces engine `engine_id` draws, for the hands that hold them: an
/// og.Mesh's geometry, or every part of an og.Model.
pub(crate) fn surfaces(
    engine_id: u32,
    layouts: &BTreeMap<String, crate::host::codec::Layout>,
) -> Option<Surfaces> {
    let draws = |name: &str, what| {
        let layout = layouts.get(name)?.clone();
        let slot = |key| crate::host::codec::Slot::of(&layout, key);
        let (what, visible) = (slot(what), slot("visible"));
        Some(Draws {
            layout,
            what,
            visible,
        })
    };
    Some(Surfaces {
        draws: [draws("og.Mesh", "geometry")?, draws("og.Model", "asset")?],
        triangles: Box::new(move |of| {
            let eng = engine(engine_id).ok()?;
            let rs = eng.render.try_borrow().ok()?;
            let mut out = Vec::new();
            let mut add = |m: &og_physics::MeshDesc, at: glam::Mat4| {
                out.extend(
                    m.indices
                        .iter()
                        .map(|t| t.map(|i| at.transform_point3(m.positions[i as usize]))),
                );
            };
            // A streamed one is held as physics has it, by its stand-in.
            let state = eng.state.try_borrow().ok()?;
            let mesh = |h: u64, m: og_render::MeshHandle| {
                (state.physics_meshes.get(&h).cloned())
                    .or_else(|| Some(crate::bind::modules::mesh_of(rs.scene.mesh(m)?)))
            };
            let index = |h: u64| crate::world::assets::index_of(h as f64);
            match of {
                og_anim::Surface::Geometry(h) => {
                    let m = *rs.geometries.get(index(h)?)?;
                    add(&mesh(h, m)?, glam::Mat4::IDENTITY);
                }
                og_anim::Surface::Model(h) => {
                    let assets = eng.assets.try_borrow().ok()?;
                    let crate::world::assets::Payload::Gltf { geometries, .. } =
                        &assets.entries.get(index(h)?)?.payload
                    else {
                        return None;
                    };
                    for (i, (m, _, at)) in rs.models.get(&h)?.iter().enumerate() {
                        let own = geometries.get(i).copied().unwrap_or(0);
                        add(&mesh(own, *m)?, *at);
                    }
                }
            }
            Some(out)
        }),
    })
}

struct PhysicsEnvironment(og_physics::PhysicsSystem, Option<Drawn>);

impl og_anim::AnimationEnvironment for PhysicsEnvironment {
    fn with_rays(
        &self,
        _ctx: &og_ecs::SystemContext<'_>,
        run: &mut dyn FnMut(&og_anim::GroundRay<'_>),
    ) -> og_core::Result<()> {
        self.0.tick_query()?.with_rays(|rays| {
            run(&|origin, direction, max_distance, body| {
                let hit = rays.cast(&og_physics::RaycastDesc {
                    origin,
                    direction,
                    max_distance,
                    filter: og_physics::QueryFilter {
                        exclude: Some(body),
                        ..Default::default()
                    },
                    ..Default::default()
                })?;
                Ok(hit.map(|hit| og_anim::SurfaceHit {
                    body: Some(hit.body),
                    // A foot stands in the print it pressed, not over it.
                    point: hit.point - glam::Vec3::Y * rays.pressed(&hit),
                    normal: hit.normal,
                }))
            });
        });
        Ok(())
    }

    fn held(
        &self,
        ctx: &og_ecs::SystemContext<'_>,
        held: og_ecs::Entity,
    ) -> og_core::Result<Vec<(og_anim::Surface, glam::Mat4)>> {
        use crate::host::codec::Rec;
        let mut out = Vec::new();
        let Some(drawn) = &self.1 else {
            return Ok(out);
        };
        let mut bytes = Vec::new();
        let mut places: BTreeMap<u64, glam::Mat4> = BTreeMap::new();
        let tree = ctx.descendants_of(held);
        for &e in &tree {
            let own = ctx.try_get::<og_ecs::transform::Transform>(e)?;
            let above = (e != held)
                .then(|| ctx.parent_of(e).and_then(|p| places.get(&p.to_bits())))
                .flatten();
            let place = above.copied().unwrap_or_default()
                * own.map_or_else(Default::default, |t| t.matrix());
            if tree.len() > 1 {
                places.insert(e.to_bits(), place);
            }
            let has = ctx.components_of(e)?;
            let kinds = [og_anim::Surface::Geometry, og_anim::Surface::Model];
            for ((id, d), kind) in drawn.ids.iter().zip(&drawn.surfaces.draws).zip(kinds) {
                if !has.contains(id) {
                    continue;
                }
                ctx.get_bytes_into(e, *id, &mut bytes)?;
                let row = crate::host::codec::Row::new(&d.layout, &bytes);
                if row.flag(&d.visible) != Some(false)
                    && let Some(what) = row.num(&d.what)
                {
                    out.push((kind(what as u64), place));
                }
            }
        }
        Ok(out)
    }

    fn surface(&self, of: og_anim::Surface) -> Option<Vec<[glam::Vec3; 3]>> {
        (self.1.as_ref()?.surfaces.triangles)(of)
    }

    fn body(
        &self,
        ctx: &og_ecs::SystemContext<'_>,
        skeleton: og_ecs::Entity,
    ) -> og_core::Result<og_ecs::Entity> {
        // A visual child starts its ground ray inside the controller's capsule.
        Ok(controller(ctx, skeleton)?.map_or(skeleton, |(e, _)| e))
    }

    fn walks(
        &self,
        ctx: &og_ecs::SystemContext<'_>,
        skeleton: og_ecs::Entity,
    ) -> og_core::Result<Option<f32>> {
        Ok(controller(ctx, skeleton)?
            .filter(|(_, c)| c.foot_lock)
            .map(|(_, c)| c.step_height))
    }

    fn tell_prints(
        &self,
        ctx: &og_ecs::SystemContext<'_>,
        walkers: &[og_ecs::Entity],
        prints: &[og_anim::Footprint],
    ) -> og_core::Result<()> {
        if !self.0.soft_ground() {
            return Ok(());
        }
        let query = self.0.tick_query()?;
        let mut told = Vec::with_capacity(prints.len());
        for p in prints {
            let body = self.body(ctx, p.walker)?;
            let ground = query.raycast(&og_physics::RaycastDesc {
                origin: p.point + glam::Vec3::Y * SOLE,
                direction: glam::Vec3::NEG_Y,
                max_distance: 2.0 * SOLE,
                filter: og_physics::QueryFilter {
                    exclude: Some(body),
                    ..Default::default()
                },
                ..Default::default()
            })?;
            told.extend(ground.map(|g| og_physics::FootPrint {
                body,
                foot: p.foot,
                point: g.point,
                ahead: p.ahead,
                ground: g.body,
            }));
        }
        let printed: og_core::Result<_> = walkers.iter().map(|&w| self.body(ctx, w)).collect();
        self.0.tell_prints(printed?, told);
        Ok(())
    }

    /// The feet as the steps of og.SurfaceContact, each on the ground under it;
    /// a controller that walks on them tells no strides of its own.
    fn tell_steps(
        &self,
        ctx: &og_ecs::SystemContext<'_>,
        walkers: &[og_ecs::Entity],
        steps: &[og_anim::Footfall],
    ) -> og_core::Result<()> {
        if !og_physics::surface_contacts_wanted(ctx) && !self.0.soft_ground() {
            return Ok(());
        }
        let query = self.0.tick_query()?;
        let mut told = Vec::with_capacity(steps.len());
        for s in steps {
            let body = self.body(ctx, s.walker)?;
            let ground = query.raycast(&og_physics::RaycastDesc {
                origin: s.point + glam::Vec3::Y * s.reach,
                direction: glam::Vec3::NEG_Y,
                max_distance: 2.0 * s.reach,
                filter: og_physics::QueryFilter {
                    exclude: Some(body),
                    ..Default::default()
                },
                ..Default::default()
            })?;
            // Over nothing it stands on no surface.
            let Some(ground) = ground else { continue };
            let along = s.velocity.dot(s.normal);
            let step = og_physics::SurfaceContact {
                kind: og_physics::SURFACE_STEP,
                entity: s.walker.to_bits(),
                other: ground.body.to_bits(),
                part: s.foot,
                point: s.point,
                normal: s.normal,
                approach: (-along).max(0.0),
                slip: s.velocity - s.normal * along,
                surface_tag: query.surface_tag(body),
                other_surface_tag: ground.surface_tag,
                ..Default::default()
            };
            told.push((body, step));
        }
        let footed: og_core::Result<_> = walkers.iter().map(|&w| self.body(ctx, w)).collect();
        self.0.tell_steps(footed?, told);
        Ok(())
    }

    fn cast_sphere(
        &self,
        from: glam::Vec3,
        to: glam::Vec3,
        radius: f32,
        mask: u32,
        exclude: og_ecs::Entity,
    ) -> og_core::Result<Option<og_anim::SurfaceHit>> {
        Ok(self
            .0
            .tick_query()?
            .shape_cast(&og_physics::ShapeCastDesc {
                shape: og_physics::ShapeDesc {
                    shape: og_physics::SHAPE_SPHERE,
                    radius,
                    ..Default::default()
                },
                position: from,
                direction: to - from,
                max_distance: from.distance(to),
                filter: og_physics::QueryFilter {
                    mask,
                    exclude: Some(exclude),
                    ..Default::default()
                },
                ..Default::default()
            })?
            .map(|hit| og_anim::SurfaceHit {
                body: Some(hit.body),
                point: hit.point,
                normal: hit.normal,
            }))
    }

    fn wind_at(&self, point: glam::Vec3) -> glam::Vec3 {
        self.0.air_at(point)
    }

    fn move_controller(
        &self,
        ctx: &mut og_ecs::SystemContext<'_>,
        entity: og_ecs::Entity,
        delta: glam::Vec3,
    ) -> og_core::Result<()> {
        let mut controller = ctx
            .get::<og_physics::CharacterController>(entity)
            .map_err(|_| {
                og_core::Error::new(
                    og_core::ErrorKind::Invalid,
                    "controller root motion needs og.CharacterController",
                )
            })?;
        controller.root_delta += delta;
        ctx.insert(entity, controller)
    }

    /// The ragdoll's bones where the simulation's bodies lie now (not the
    /// drawn, interpolated ones), blended by og.Ragdoll.blend: what a
    /// weapon or a hit volume on a fallen body rides on.
    fn posed_nodes(
        &self,
        world: &og_ecs::World,
        entity: og_ecs::Entity,
        skeleton: &og_anim::SkeletonAsset,
        animated: &[glam::Mat4],
    ) -> Option<Vec<glam::Mat4>> {
        use og_physics::{Parent, Ragdoll, Transform};
        let ragdoll = world.get::<Ragdoll>(entity).ok()?;
        let blend = ragdoll.blend.clamp(0.0, 1.0);
        if blend <= 0.0 {
            return None;
        }
        let rig = self.0.ragdoll_rig(entity)?;
        let bodies = self.0.ragdoll_pose(entity)?;
        let skin = skeleton
            .skins
            .get(world.get::<og_anim::Skeleton>(entity).ok()?.skin as usize)?;
        let matrix = og_ecs::transform::world_matrix(
            entity,
            &og_core::IdMap::new(),
            |p| {
                world
                    .get::<Parent>(p)
                    .ok()
                    .filter(|p| p.entity != 0)
                    .map(|p| og_ecs::Entity::from_bits(p.entity))
            },
            |p| world.get::<Transform>(p).ok(),
        );
        let simulated = crate::bind::physics_ext::simulated_nodes(
            skeleton.nodes.len(),
            skin,
            &rig.joints,
            &bodies,
            |bone| ragdoll.bone_mask.as_slice().contains(&bone),
            matrix.inverse(),
        );
        Some(crate::bind::physics_ext::blend_ragdoll(
            skeleton,
            skin,
            &rig.bones,
            &rig.joints,
            animated,
            &simulated,
            blend,
        ))
    }

    fn pose_serial(&self) -> u64 {
        self.0.steps()
    }
}

fn system(eng: &Engine) -> Result<AnimationSystem, String> {
    eng.state
        .borrow()
        .anim
        .clone()
        .ok_or_else(|| "this engine has no animation system".to_string())
}

/// Check cross-component links before an out-of-system component edit.
/// Queued structural edits and direct column writes are checked again by
/// og.boneAttachments after the game's systems, before physics.
pub(crate) fn validate_attachment_edit(
    eng: &Engine,
    world: &og_ecs::World,
    e: og_ecs::Entity,
    component: &str,
    bytes: &[u8],
) -> Result<(), String> {
    use og_core::Reflect;
    use og_ecs::transform::Parent;
    let err = |e: og_core::Error| e.reason().to_string();
    let decode = |schema: og_core::Schema| og_core::Layout::of(&schema);
    let validate_attachment =
        |skeleton: og_anim::Skeleton, attachment: og_anim::BoneAttachment| -> Result<(), String> {
            let asset = system(eng)?
                .skeleton(skeleton.asset)
                .ok_or("og.BoneAttachment's skeleton asset is not loaded")?;
            asset
                .resolve_bone(
                    skeleton.skin,
                    &attachment.bone,
                    attachment.node,
                    true,
                    "og.BoneAttachment",
                )
                .map(|_| ())
                .map_err(err)
        };
    if component == "og.BoneAttachment" || component == "og.Parent" {
        let attachment = if component == "og.BoneAttachment" {
            Some(
                decode(og_anim::BoneAttachment::schema())
                    .decode::<og_anim::BoneAttachment>(bytes)
                    .map_err(err)?,
            )
        } else {
            world.get::<og_anim::BoneAttachment>(e).ok()
        };
        if let Some(attachment) = attachment {
            let parent = if component == "og.Parent" {
                decode(Parent::schema())
                    .decode::<Parent>(bytes)
                    .map_err(err)?
            } else {
                world
                    .get::<Parent>(e)
                    .map_err(|_| "og.BoneAttachment requires og.Parent naming a skeleton")?
            };
            let skeleton = world
                .get::<og_anim::Skeleton>(og_ecs::Entity::from_bits(parent.entity))
                .map_err(|_| "og.BoneAttachment's parent must have og.Skeleton")?;
            validate_attachment(skeleton, attachment)?;
            if let Ok(id) = world.id_by_name("og.RigidBody")
                && let Ok(body) = world.get_bytes(e, id)
                && decode(og_physics::RigidBody::schema())
                    .decode::<og_physics::RigidBody>(&body)
                    .map_err(err)?
                    .kind
                    == og_physics::BODY_DYNAMIC
            {
                return Err(
                    "a bone-attached transform cannot have a dynamic og.RigidBody; use kinematic"
                        .into(),
                );
            }
        }
    } else if component == "og.Skeleton" {
        let skeleton = decode(og_anim::Skeleton::schema())
            .decode::<og_anim::Skeleton>(bytes)
            .map_err(err)?;
        for a in world
            .query(&og_ecs::QueryDesc::new().read::<og_anim::BoneAttachment>())
            .map_err(err)?
        {
            for &child in a.entities() {
                if world
                    .get::<Parent>(child)
                    .is_ok_and(|p| p.entity == e.to_bits())
                {
                    validate_attachment(
                        skeleton,
                        world.get::<og_anim::BoneAttachment>(child).map_err(err)?,
                    )?;
                }
            }
        }
    } else if component == "og.RigidBody" {
        let body = decode(og_physics::RigidBody::schema())
            .decode::<og_physics::RigidBody>(bytes)
            .map_err(err)?;
        if body.kind == og_physics::BODY_DYNAMIC
            && og_ecs::transform::under_parent_frame(
                e,
                &*world.parent_frames_arc().map_err(err)?,
                |c| {
                    world
                        .get::<Parent>(c)
                        .ok()
                        .map(|p| og_ecs::Entity::from_bits(p.entity))
                },
            )
        {
            return Err(
                "a bone-attached transform cannot have a dynamic og.RigidBody; use kinematic"
                    .into(),
            );
        }
    }
    Ok(())
}

/// A clip as og.load.animation, og.anim.retarget and og.anim.mirror answer it.
fn clip_info(h: u64, c: &ClipAsset) -> ClipInfo {
    let p = c.placement;
    ClipInfo {
        clip: h,
        name: c.name.clone(),
        duration: c.duration,
        markers: c.events.iter().map(|e| e.name.clone()).collect(),
        placement: (p.scale > 0.).then_some(wire::ClipPlacement {
            start_yaw: p.start_yaw,
            relative_yaw: p.relative_yaw,
            offset: glam::Vec3::new(p.offset_x, 0., p.offset_z),
            velocity: glam::Vec3::new(p.velocity_x, 0., p.velocity_z),
            scale: p.scale,
        }),
    }
}

pub(crate) fn load_animation(eng: &Engine, path: &str) -> Result<Arc<Animation>, String> {
    let id = og_bundle::runtime::anim_id(path);
    if let Some(v) = eng.state.borrow().anim_assets.loaded.get(&id) {
        return Ok(v.clone());
    }
    let (cooked, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id).map_err(|e| {
            if e.contains("not in the cooked bundle") {
                format!("{e} (the cook writes `#anim` only for a glTF with skins, clips or morph targets)")
            } else {
                e
            }
        })?;
        let cooked = bundle
            .animation(&id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        (cooked, owner)
    };
    // The skin and morph streams, for drawing the model posed (og-render's
    // skinned path; the copies are made when an entity with og.Skeleton
    // and og.Model of it is first drawn).
    let model_id = og_bundle::runtime::asset_id(path)
        .trim_end_matches("#anim")
        .to_string();
    let deformation = Deformation {
        node_skins: cooked.node_skins.into(),
        streams: cooked.skin_streams.into(),
        morphs: cooked.morphs.into(),
    };
    {
        let mut rs = eng.render.borrow_mut();
        rs.fx.skins.insert(
            model_id.clone(),
            crate::present::fx::SkinnedModel {
                skeleton: cooked.skeleton.clone(),
                deformation: deformation.clone(),
                meshes: None,
                levels: Vec::new(),
                spheres: Default::default(),
                hung: Default::default(),
            },
        );
        if let Some(b) = owner {
            rs.fx.skin_bundles.insert(model_id.clone(), b);
        }
    }
    let sys = system(eng)?;
    let mut st = eng.state.borrow_mut();
    let assets = &mut st.anim_assets;
    let skeleton = assets.mint();
    sys.add_skeleton(skeleton, cooked.skeleton.clone())
        .map_err(|e| format!("{id}: {}", e.reason()))?;
    assets.skeletons.insert(skeleton, cooked.skeleton.clone());
    let mut clips = Vec::new();
    for c in &cooked.clips {
        let h = assets.mint();
        sys.add_clip(h, c.clone())
            .map_err(|e| format!("{id}: clip {}: {}", c.name, e.reason()))?;
        assets.clips.insert(h, c.clone());
        clips.push(clip_info(h, c));
    }
    let answer = Arc::new(Animation {
        skeleton,
        clips,
        nodes: cooked
            .skeleton
            .nodes
            .iter()
            .map(|n| n.name.clone())
            .collect(),
        skins: cooked
            .skeleton
            .skins
            .iter()
            .map(|s| s.joints.len() as u32)
            .collect(),
        skin_joints: cooked
            .skeleton
            .skins
            .iter()
            .map(|s| s.joints.clone())
            .collect(),
        morph_targets: deformation
            .morphs
            .iter()
            .map(|m| m.names.len())
            .sum::<usize>() as u32,
    });
    assets.deformation.insert(model_id, deformation);
    assets.loaded.insert(id.clone(), answer.clone());
    if let Some(b) = owner {
        assets.anim_bundles.insert(id, b);
    }
    Ok(answer)
}

pub fn og_load_animation(world: u32, path: String) -> Result<Animation, String> {
    let eng = engine(world)?;
    Ok((*load_animation(&eng, &path)?).clone())
}

pub fn og_load_animgraph(world: u32, path: String) -> Result<u64, String> {
    let eng = engine(world)?;
    let id = og_bundle::runtime::asset_id(&path).to_string();
    if let Some(v) = eng.state.borrow().anim_assets.graph_ids.get(&id) {
        return Ok(*v);
    }
    let (source, owner) = {
        let assets = eng.assets.borrow();
        let owner = assets.source(&id, None).ok();
        let (bytes, bundle) = assets.blob(&id)?;
        let source = bundle
            .animgraph(&id, bytes.bytes())
            .map_err(|e| e.to_string())?;
        (source, owner)
    };
    let mut by_name = BTreeMap::new();
    for b in source.bindings {
        let animation = load_animation(&eng, &b.source)?;
        let clip = animation
            .clips
            .iter()
            .find(|c| c.name == b.clip)
            .ok_or_else(|| format!("{id}: '{}' has no clip '{}'", b.source, b.clip))?;
        by_name.insert(b.name, clip.clip);
    }
    let mut asset = source.asset;
    if !source.sprite {
        for n in &mut asset.nodes {
            if let og_anim::Motion::Clip { clip, .. } = &mut n.motion {
                let name = &source.clips[(*clip - 1) as usize];
                *clip = *by_name
                    .get(name)
                    .ok_or_else(|| format!("{id}: unbound clip '{name}'"))?;
            }
        }
    }
    let result = register_graph(&eng, asset, source.sprite.then_some(source.clips))?;
    {
        let mut st = eng.state.borrow_mut();
        st.anim_assets.graph_ids.insert(id, result);
        if let Some(b) = owner {
            st.anim_assets.graph_bundles.insert(result, b);
        }
    }
    Ok(result)
}

pub fn og_anim_get_node_matrix(world: u32, entity: f64, node: u32) -> Result<glam::Mat4, String> {
    // Reuse world.get's live-entity, system access and column-borrow checks.
    let skeleton: wire::record::Skeleton =
        crate::host::api::component_read_typed(world, entity, "og.Skeleton")?;
    let eng = engine(world)?;
    system(&eng)?
        .node_matrix(
            og_ecs::Entity::from_bits(entity as u64),
            skeleton.asset,
            node,
        )
        .map_err(|e| e.reason().to_string())
}

fn graph(eng: &Engine, desc: &GraphDesc) -> Result<u64, String> {
    let input: og_anim::GraphDefinition = serde_json::from_value(json!({
        "params": desc.params,
        "motions": desc.motions.to_json(),
        "layers": desc.layers.to_json(),
    }))
    .map_err(|e| format!("the graph: {e}"))?;
    if desc.sprite {
        let graph =
            og_anim::SpriteGraph::new(&input).map_err(|e| format!("the graph: {}", e.reason()))?;
        return register_graph(eng, graph.asset, Some(graph.clips));
    }
    let mut by_name = BTreeMap::new();
    for c in &desc.clips {
        if c.name.is_empty() || c.clip == 0 {
            return Err(
                "desc.clips holds ClipInfo rows ({clip, name}), as og.load.animation answers them"
                    .into(),
            );
        }
        if by_name.insert(c.name.clone(), c.clip).is_some() {
            return Err(format!("desc.clips repeats '{}'", c.name));
        }
    }
    let known = eng
        .state
        .borrow()
        .anim_assets
        .clips
        .keys()
        .copied()
        .collect::<Vec<_>>();
    let missing = std::cell::RefCell::new(Vec::new());
    let parsed = input.build(&|name| {
        let h = by_name.get(name).copied().filter(|h| known.contains(h));
        if h.is_none() {
            missing.borrow_mut().push(name.to_string());
        }
        h
    });
    let graph = match parsed {
        Ok(g) => g,
        Err(e) => {
            let missing = missing.into_inner();
            return Err(if missing.is_empty() {
                format!("the graph: {}", e.reason())
            } else {
                format!(
                    "the graph names clip(s) {} that desc.clips lacks; pass og.load.animation's clips ({})",
                    missing.join(", "),
                    e.reason()
                )
            });
        }
    };
    register_graph(eng, graph, None)
}

fn register_graph(
    eng: &Engine,
    graph: GraphAsset,
    sprite_clips: Option<Vec<String>>,
) -> Result<u64, String> {
    graph.validate().map_err(|e| e.to_string())?;
    if let Some(clips) = sprite_clips {
        let graph = std::sync::Arc::new(og_anim::SpriteGraph {
            asset: graph,
            clips,
        });
        let feel = crate::present::feel::feel_of(eng)?;
        let mut st = eng.state.borrow_mut();
        let h = st.anim_assets.mint();
        feel.flipbooks
            .add_graph(h, graph.clone())
            .map_err(|e| e.to_string())?;
        feel.skeletons
            .add_graph(h, graph.clone())
            .map_err(|e| e.to_string())?;
        st.feel_assets.graphs.insert(h, graph);
        return Ok(h);
    }
    let sys = system(eng)?;
    let mut st = eng.state.borrow_mut();
    let h = st.anim_assets.mint();
    sys.add_graph(h, graph.clone())
        .map_err(|e| format!("the graph: {}", e.reason()))?;
    st.anim_assets.graphs.insert(h, graph);
    Ok(h)
}

/// A loaded skeleton and the standard bones it has.
pub(crate) fn humanoid_of(
    sys: &AnimationSystem,
    h: u64,
    what: &str,
) -> Result<(std::sync::Arc<SkeletonAsset>, HumanoidMap), String> {
    let skeleton = sys
        .skeleton(h)
        .ok_or_else(|| format!("desc.{what} {h} is not a loaded skeleton (og.load.animation)"))?;
    let map = HumanoidMap::detect(&skeleton);
    Ok((skeleton, map))
}

fn humanoid(eng: &Engine, desc: &HumanoidDesc) -> Result<Humanoid, String> {
    let sys = system(eng)?;
    let (skeleton, map) = humanoid_of(&sys, desc.skeleton, "skeleton")?;
    let skin = skeleton.skins.get(desc.skin as usize);
    if skin.is_none() && (desc.skin != 0 || !skeleton.skins.is_empty()) {
        return Err(format!("skeleton has no skin {}", desc.skin));
    }
    let rest = skeleton.model_space(&skeleton.rest_pose());
    let report = map.inspect_rest(&skeleton, &rest);
    let mut weighted = vec![false; skin.map_or(0, |s| s.joints.len())];
    let state = eng.state.borrow();
    let assets = &state.anim_assets;
    if let Some((id, _)) = assets
        .loaded
        .iter()
        .find(|(_, a)| a.skeleton == desc.skeleton)
        && let Some(data) = assets.deformation.get(id.trim_end_matches("#anim"))
    {
        for stream in data.streams.iter().filter(|s| {
            skeleton
                .nodes
                .iter()
                .zip(data.node_skins.iter())
                .any(|(node, &index)| index == desc.skin && node.mesh as usize == s.mesh)
        }) {
            for (joints, weights) in stream.joints.iter().zip(&stream.weights) {
                for (&j, &w) in joints.iter().zip(weights) {
                    if w > 0.
                        && let Some(used) = weighted.get_mut(j as usize)
                    {
                        *used = true;
                    }
                }
            }
        }
    }
    let mut bones = Vec::new();
    let mut missing = Vec::new();
    for (i, bone) in og_anim::HUMAN_BONES.into_iter().enumerate() {
        let node_index = map.nodes[i];
        if node_index == og_anim::NONE {
            missing.push(bone.to_string());
            continue;
        }
        let joint = skin.and_then(|s| s.joints.iter().position(|&n| n == node_index));
        bones.push(HumanBone {
            bone: bone.into(),
            node: skeleton.nodes[node_index as usize].name.clone(),
            node_index,
            joint: joint.map(|j| j as u32),
            weighted: joint.is_some_and(|j| weighted[j]),
            rest_position: rest[node_index as usize].translation,
            rest_quaternion: rest[node_index as usize].rotation,
            segment: report.segments[i],
            palm_normal: report.palms[i],
            foot_height: report.foot_heights[i],
            source: map.sources[i].into(),
        });
    }
    Ok(Humanoid {
        bones,
        missing,
        missing_core: report.missing_core,
        invalid_chains: report.invalid_chains,
        forward: report.forward,
        scheme: map.scheme,
    })
}

pub fn og_anim_humanoid(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<crate::host::wire::Humanoid, String> {
    engine(world).and_then(|eng| humanoid(&eng, &wire::decode(desc, "desc")?))
}

fn library_clip(eng: &Engine, d: &wire::LibraryClipDesc) -> Result<ClipInfo, String> {
    let (model, name) =
        d.id.split_once('#')
            .filter(|(model, name)| !model.is_empty() && !name.is_empty())
            .ok_or("expected a library ID of the form <model>#<clip>")?;
    let source = load_animation(eng, model)?;
    let mut matches = source.clips.iter().filter(|c| c.name == name);
    let clip = matches
        .next()
        .ok_or_else(|| format!("'{model}' has no clip '{name}'"))?;
    if matches.next().is_some() {
        return Err(format!("'{model}' has multiple clips named '{name}'"));
    }
    retarget(
        eng,
        &RetargetDesc {
            clip: clip.clip,
            source: source.skeleton,
            target: d.target,
            ..Default::default()
        },
    )
}

pub fn og_anim_library_clip(world: u32, desc: Option<&[u8]>) -> Result<ClipInfo, String> {
    let d: wire::LibraryClipDesc = wire::decode(desc, "desc")?;
    let eng = engine(world)?;
    library_clip(&eng, &d).map_err(|e| format!("og.anim.libraryClip '{}': {e}", d.id))
}

// Read the same boot geometry as simulation mesh samples, never a rendered
// LOD. Animation-only targets retain the skeleton's contact points.
fn foot_rig(
    eng: &Engine,
    assets: &AnimAssets,
    target: u64,
    map: HumanoidMap,
) -> Result<og_anim::FootRig, String> {
    let mut rig = og_anim::FootRig::new(map);
    let Some((id, _)) = assets.loaded.iter().find(|(_, a)| a.skeleton == target) else {
        return Ok(rig);
    };
    let path = id.trim_end_matches("#anim");
    let deformation = &assets.deformation[path];
    if !deformation.streams.is_empty() {
        let files = eng.assets.borrow();
        let owner = assets.anim_bundles.get(id).copied();
        let source = match files.group_from(path, owner) {
            Some(_) => format!("{path}#proxy"),
            None => path.to_owned(),
        };
        let (bytes, bundle) = files.blob_from(&source, owner)?;
        let model = bundle
            .model(&source, bytes.bytes())
            .map_err(|e| e.to_string())?;
        rig.bind_soles(
            &assets.skeletons[&target],
            &deformation.node_skins,
            &deformation.streams,
            |p| {
                Some(
                    model
                        .primitives
                        .get(p)?
                        .vertices
                        .iter()
                        .map(|v| v.position.into()),
                )
            },
        );
    }
    Ok(rig)
}

/// Warns, once for each source, of the arm and leg joints a clip's own
/// skeleton was not recognised to have and the character has: they keep
/// still. A joint its rig sets to null is left out on purpose.
fn warn_of_missing_limbs(
    st: &mut crate::engine::State,
    source: u64,
    from: &HumanoidMap,
    to: &HumanoidMap,
) {
    let limb = |bone: &str| {
        [
            "UpperArm", "LowerArm", "Hand", "UpperLeg", "LowerLeg", "Foot",
        ]
        .iter()
        .any(|part| bone.strip_prefix("left").or(bone.strip_prefix("right")) == Some(part))
    };
    let missing: Vec<&str> = og_anim::HUMAN_BONES
        .into_iter()
        .enumerate()
        .filter(|&(b, bone)| {
            limb(bone) && from.nodes[b] == og_anim::NONE && to.nodes[b] != og_anim::NONE
        })
        .map(|(_, bone)| bone)
        .collect();
    let assets = &mut st.anim_assets;
    if missing.is_empty() || from.node("hips").is_none() || !assets.limbs_warned.insert(source) {
        return;
    }
    let model = assets
        .loaded
        .iter()
        .find(|(_, a)| a.skeleton == source)
        .map_or("the clip's model", |(id, _)| id.trim_end_matches("#anim"));
    let text = format!(
        "og.anim: no {} recognised in the skeleton of '{model}', so its clips leave them still on another character; name them in a file.rig (bones: {{{}: '<node>'}}) and set it as that import's animation.rig",
        missing.join(", "),
        missing[0],
    );
    st.log
        .push(json!({ "tick": og_ecs::last_tick(), "warning": true, "text": text }));
}

pub(crate) fn retarget(eng: &Engine, d: &RetargetDesc) -> Result<ClipInfo, String> {
    let sys = system(eng)?;
    let clip_h = d.clip;
    let (source_h, target_h) = (d.source, d.target);
    let options = og_anim::RetargetOptions {
        bones: d.bones.clone(),
    };
    let key = (clip_h, source_h, target_h, options.clone());
    if let Some(v) = eng.state.borrow().anim_assets.retargeted.get(&key) {
        return Ok(v.clone());
    }
    let clip = sys
        .clip(clip_h)
        .ok_or_else(|| format!("desc.clip {clip_h} is not a loaded clip (og.load.animation)"))?;
    let (source, source_map) = humanoid_of(&sys, source_h, "source")?;
    let (target, target_map) = humanoid_of(&sys, target_h, "target")?;
    let out = og_anim::retarget(&source, &source_map, &target, &target_map, &clip, &options)
        .map_err(|e| format!("og.anim.retarget: {}", e.reason()))?;
    let mut st = eng.state.borrow_mut();
    if options.bones.is_empty() {
        warn_of_missing_limbs(&mut st, source_h, &source_map, &target_map);
    }
    let assets = &mut st.anim_assets;
    // A clip of a person reads its contacts from the soles the target wears.
    let worn = if options.bones.is_empty() && target_map.node("leftFoot").is_some() {
        let rig = if let Some(rig) = assets.foot_rigs.get(&target_h) {
            rig.clone()
        } else {
            let rig = Arc::new(foot_rig(eng, assets, target_h, target_map)?);
            assets.foot_rigs.insert(target_h, rig.clone());
            rig
        };
        Some((target_h, rig))
    } else {
        None
    };
    let h = assets.mint();
    sys.add_clip_with_rig(h, out.clip.clone(), worn.clone())
        .map_err(|e| format!("og.anim.retarget: {}", e.reason()))?;
    if let Some(rig) = worn {
        assets.worn.insert(h, rig);
    }
    let answer = clip_info(h, &out.clip);
    assets.clips.insert(h, out.clip);
    assets.retargeted.insert(key, answer.clone());
    Ok(answer)
}

pub fn og_anim_retarget(world: u32, desc: Option<&[u8]>) -> Result<ClipInfo, String> {
    engine(world).and_then(|eng| {
        let desc = wire::decode(desc, "desc")?;
        retarget(&eng, &desc)
    })
}

fn mirror(eng: &Engine, desc: &MirrorDesc) -> Result<ClipInfo, String> {
    let sys = system(eng)?;
    let (clip_h, skeleton_h) = (desc.clip, desc.skeleton);
    let key = (clip_h, skeleton_h);
    if let Some(v) = eng.state.borrow().anim_assets.mirrored.get(&key) {
        return Ok(v.clone());
    }
    let clip = sys
        .clip(clip_h)
        .ok_or_else(|| format!("desc.clip {clip_h} is not a loaded clip (og.load.animation)"))?;
    let skeleton = sys.skeleton(skeleton_h).ok_or_else(|| {
        format!("desc.skeleton {skeleton_h} is not a loaded skeleton (og.load.animation)")
    })?;
    let rig = eng
        .state
        .borrow()
        .anim_assets
        .worn
        .get(&clip_h)
        .filter(|(target, _)| *target == skeleton_h)
        .cloned();
    let out = match &rig {
        Some((_, rig)) => og_anim::mirror(&skeleton, &clip, rig.map()),
        None => og_anim::mirror(&skeleton, &clip, &HumanoidMap::detect(&skeleton)),
    }
    .map_err(|e| format!("og.anim.mirror: {}", e.reason()))?;
    let mut st = eng.state.borrow_mut();
    let assets = &mut st.anim_assets;
    let h = assets.mint();
    sys.add_clip_with_rig(h, out.clone(), rig.clone())
        .map_err(|e| format!("og.anim.mirror: {}", e.reason()))?;
    let answer = clip_info(h, &out);
    assets.clips.insert(h, out);
    // Re-solving a shorter leg can clamp its reach. A second reflection
    // must recover the original solved clip, not the clamped trajectory.
    if let Some(rig) = rig {
        assets.worn.insert(h, rig);
        assets
            .mirrored
            .insert((h, skeleton_h), clip_info(clip_h, &clip));
    }
    assets.mirrored.insert(key, answer.clone());
    Ok(answer)
}

pub fn og_anim_mirror(world: u32, desc: Option<&[u8]>) -> Result<ClipInfo, String> {
    engine(world).and_then(|eng| mirror(&eng, &wire::decode(desc, "desc")?))
}

pub fn og_anim_graph(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    engine(world).and_then(|eng| {
        let handle = graph(&eng, &wire::decode(desc, "desc")?)?;
        eng.assets.borrow_mut().made(
            "GraphAsset",
            handle,
            "og.anim.graph",
            &[desc.unwrap_or_default()],
        );
        Ok(handle)
    })
}

/// `og.anim.destroyGraph`: frees a graph og.anim.graph made.
pub fn og_anim_destroy_graph(world: u32, graph: f64) -> Result<(), String> {
    let eng = engine(world)?;
    let h = graph as u64;
    let made = eng
        .assets
        .borrow()
        .made
        .get(&h)
        .is_some_and(|names| names.iter().any(|(c, _)| *c == "GraphAsset"));
    let (skeletal, sprite) = {
        let st = eng.state.borrow();
        (
            st.anim_assets.graphs.contains_key(&h),
            st.feel_assets.graphs.contains_key(&h),
        )
    };
    if !made || !(skeletal || sprite) {
        return Err(format!(
            "{graph} is not a graph og.anim.graph made (or it was destroyed); a loaded one goes with its bundle (og.load.release)"
        ));
    }
    crate::world::assets::refuse_named(
        &eng,
        "og.anim.destroyGraph",
        "graph",
        &["GraphAsset"],
        &[h],
    )?;
    if skeletal {
        system(&eng)?.remove_graph(h);
        eng.state.borrow_mut().anim_assets.graphs.remove(&h);
    }
    if sprite {
        let feel = crate::present::feel::feel_of(&eng)?;
        feel.flipbooks.remove_graph(h);
        feel.skeletons.remove_graph(h);
        eng.state.borrow_mut().feel_assets.graphs.remove(&h);
    }
    Ok(())
}

/// How many graphs an engine holds.
#[cfg(test)]
pub(crate) fn live_graphs(world: u32) -> usize {
    engine(world).map_or(0, |eng| {
        let st = eng.state.borrow();
        st.anim_assets.graphs.len() + st.feel_assets.graphs.len()
    })
}

fn resolve_graph_asset(eng: &Engine, handle: u64) -> Option<std::sync::Arc<GraphAsset>> {
    if let Ok(sys) = system(eng)
        && let Some(g) = sys.graph(handle)
    {
        return Some(g);
    }
    eng.state
        .borrow()
        .feel_assets
        .graphs
        .get(&handle)
        .map(|sg| std::sync::Arc::new(sg.asset.clone()))
}

/// `og.anim.setParams`: resolves parameter names against the entity's
/// `og.AnimationGraph` asset and writes their 0..32 slots (or arms trigger bits).
pub fn og_anim_set_params(world: u32, entity: f64, params: Option<&[u8]>) -> Result<(), String> {
    let eng = engine(world)?;
    let e = og_ecs::Entity::from_bits(entity as u64);
    let raw: wire::WireValue = wire::decode(params, "params")?;
    let wire::WireValue::Object(map) = raw else {
        return Err("og.anim.setParams: params must be an object mapping names to values".into());
    };
    let mut comp = if let Some(f) = crate::engine::running(world) {
        // SAFETY: the frame is published while its system runs.
        unsafe { f.ctx() }
            .get::<og_anim::AnimationGraph>(e)
            .map_err(|err| format!("og.anim.setParams: {}", err.reason()))?
    } else {
        let w = eng.world_ref()?;
        w.get::<og_anim::AnimationGraph>(e)
            .map_err(|err| format!("og.anim.setParams: {}", err.reason()))?
    };
    let graph = resolve_graph_asset(&eng, comp.asset).ok_or_else(|| {
        format!(
            "og.anim.setParams: graph {} is not registered on this world",
            comp.asset
        )
    })?;
    let mut updates = Vec::with_capacity(map.len());
    for (name, value) in &map {
        let pv = match value {
            wire::WireValue::Number(n) => og_anim::ParamValue::Float(*n as f32),
            wire::WireValue::Bool(b) => og_anim::ParamValue::Bool(*b),
            wire::WireValue::String(s) if s == "trigger" => og_anim::ParamValue::Trigger,
            other => {
                return Err(format!(
                    "og.anim.setParams: parameter '{name}' expects a number, boolean, or \"trigger\" (got {other:?})"
                ));
            }
        };
        updates.push((name.as_str(), pv));
    }
    og_anim::apply_named_params(&graph, &mut comp, updates)
        .map_err(|err| format!("og.anim.setParams: {}", err.reason()))?;
    if let Some(f) = crate::engine::running(world) {
        // SAFETY: the frame is published while its system runs.
        unsafe { f.ctx() }
            .set(e, comp)
            .map_err(|err| format!("og.anim.setParams: {}", err.reason()))
    } else {
        let mut w = eng.world()?;
        w.insert(e, comp)
            .map_err(|err| format!("og.anim.setParams: {}", err.reason()))
    }
}

/// `og.anim.stateName`: returns the current base-layer state name of the
/// entity's `og.AnimationGraph`, or `None` if no valid graph/state is active.
pub fn og_anim_state_name(world: u32, entity: f64) -> Result<Option<String>, String> {
    let eng = engine(world)?;
    let e = og_ecs::Entity::from_bits(entity as u64);
    let comp = if let Some(f) = crate::engine::running(world) {
        // SAFETY: the frame is published while its system runs.
        unsafe { f.ctx() }
            .get::<og_anim::AnimationGraph>(e)
            .map_err(|err| format!("og.anim.stateName: {}", err.reason()))?
    } else {
        let w = eng.world_ref()?;
        w.get::<og_anim::AnimationGraph>(e)
            .map_err(|err| format!("og.anim.stateName: {}", err.reason()))?
    };
    let Some(graph) = resolve_graph_asset(&eng, comp.asset) else {
        return Ok(None);
    };
    Ok(og_anim::state_name(&graph, &comp).map(str::to_string))
}

/// `og.anim.morphIndex`: returns the zero-based morph target index for `name`
/// on `skeleton` (from glTF `extras.targetNames`), or `None` when unknown.
pub fn og_anim_morph_index(world: u32, skeleton: f64, name: String) -> Option<u32> {
    if !skeleton.is_finite() || skeleton < 0.0 || name.is_empty() {
        return None;
    }
    let eng = engine(world).ok()?;
    morph_index(&eng, skeleton as u64, &name)
}

/// The index of morph target `name` in skeleton asset `skeleton`'s rig.
pub(crate) fn morph_index(eng: &crate::engine::Engine, skeleton: u64, name: &str) -> Option<u32> {
    let st = eng.state.borrow();
    if let Some(anim) = st.anim.as_ref()
        && let Some(idx) = anim.morph_index(skeleton, name)
    {
        return Some(idx);
    }
    st.anim_assets
        .skeletons
        .get(&skeleton)
        .and_then(|s| s.morph_index(name))
}

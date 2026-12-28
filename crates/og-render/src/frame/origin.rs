//! The render origin: the frame is drawn relative to a point near the
//! camera, so the GPU's f32 arithmetic works on small numbers however far
//! from the world's zero the camera is.
//!
//! A scene's positions are in a frame whose zero is [`RenderScene::origin`]
//! in the caller's world. [`RenderScene::rebase`] moves that zero: every
//! world-space position the frame draws is moved by the same exact amount
//! (the caller picks an origin on a coarse power-of-two grid, so the
//! subtraction is exact for every value near it). The renderer carries what
//! it keeps between frames (TAA and motion history, world-space particles,
//! trails) across a change of origin, so a move of the origin is invisible,
//! and shaders that read the world position for its look (terrain layers,
//! lake normal maps, caustics, the wind on scattered copies, the stylised
//! canvas) add `Frame.origin` back, so their patterns stay put.

use crate::RenderScene;
use crate::particles::SceneCollider;
use glam::{Mat4, Vec2, Vec3};
use og_env::WaterMesh;
use og_env::river::River;
use std::sync::Arc;

/// The water records a rebase moved, kept across frames: each one's
/// source, the move and the moved copy. While the origin holds, the scene
/// hands the same source to every frame and gets the same moved copy back,
/// so whatever the renderer keeps by a record's identity (a river's mesh
/// and flow map) is kept, and a lake's triangles are not copied every
/// frame. Copied afresh each frame, every river's mesh and flow map was
/// rebuilt every frame away from the world's zero.
#[derive(Default)]
pub struct OriginMemo {
    rivers: Vec<Moved<River>>,
    meshes: Vec<Moved<WaterMesh>>,
    particle_histories: Vec<Moved<crate::ParticleHistory>>,
}

impl OriginMemo {
    /// Drops memoized shifted particle histories so tick-start recording sees
    /// unique `Arc` ownership when no checkpoint holds a history.
    pub fn clear_particle_histories(&mut self) {
        self.particle_histories.clear();
    }
}

struct Moved<T> {
    source: Arc<T>,
    by: [u32; 3],
    moved: Arc<T>,
    used: bool,
}

/// `source` moved by `d`: the copy made for it in an earlier frame, or a
/// new one.
fn moved_copy<T>(
    kept: &mut Vec<Moved<T>>,
    source: &Arc<T>,
    d: Vec3,
    make: impl FnOnce(&T) -> T,
) -> Arc<T> {
    let by = d.to_array().map(f32::to_bits);
    if let Some(k) = kept
        .iter_mut()
        .find(|k| k.by == by && Arc::ptr_eq(&k.source, source))
    {
        k.used = true;
        return k.moved.clone();
    }
    let moved = Arc::new(make(source));
    kept.push(Moved {
        source: source.clone(),
        by,
        moved: moved.clone(),
        used: true,
    });
    moved
}

fn sweep<T>(kept: &mut Vec<Moved<T>>) {
    kept.retain(|k| k.used);
    for k in kept.iter_mut() {
        k.used = false;
    }
}

fn moved(m: &mut Mat4, d: Vec3) {
    m.w_axis += d.extend(0.0) * m.w_axis.w;
}

impl RenderScene {
    /// Moves the scene's zero to `origin`, a point in its current
    /// coordinates: subtracts it from every world-space position the frame
    /// draws (instances, the camera and secondary cameras, lights, sprites,
    /// text, particle systems, debris, trails, ribbons, beams, lines and points,
    /// decals, probes and irradiance regions, water, terrains, scatters' instance
    /// sets and clearings, fog heights, 2D
    /// lights and fluids, wind motors, grass pushers) and adds it to [`RenderScene::origin`]. Screen
    /// lines, screen points and the overlay are screen space and stay.
    /// `origin` should lie on a grid coarse enough that `p - origin` is
    /// exact for the positions near it (og-runtime uses 4096 m). `memo`
    /// carries the moved water records from frame to frame ([`OriginMemo`]).
    pub fn rebase(&mut self, origin: Vec3, memo: &mut OriginMemo) {
        if origin == Vec3::ZERO {
            sweep(&mut memo.rivers);
            sweep(&mut memo.meshes);
            sweep(&mut memo.particle_histories);
            return;
        }
        self.frame.origin += origin;
        let d = -origin;
        let d2 = d.truncate();
        self.shift_visual_surfaces(d);
        for deformation in &mut self.objects.deformed_vertices {
            if let Some(g) = &mut deformation.garment {
                moved(&mut g.world, d);
                for p in std::sync::Arc::make_mut(&mut g.points) {
                    *p += d;
                }
                for p in std::sync::Arc::make_mut(&mut g.targets) {
                    *p += d;
                }
                if let Some(body) = &mut g.visual
                    && let Some(shapes) = &mut std::sync::Arc::make_mut(body).garment
                {
                    for p in std::sync::Arc::make_mut(&mut shapes.rest) {
                        *p += d;
                    }
                    for c in std::sync::Arc::make_mut(&mut shapes.capsules) {
                        c.a += d;
                        c.b += d;
                    }
                }
            }
        }
        let has_visual = self.mesh_visual.iter().any(Option::is_some);
        if !has_visual {
            use wide::f32x4;
            let dx = f32x4::splat(d.x);
            let dy = f32x4::splat(d.y);
            let dz = f32x4::splat(d.z);
            let insts = &mut self.objects.instances;
            let mut k = 0;
            while k + 4 <= insts.len() {
                let wx: [f32; 4] = (f32x4::new([
                    insts[k].transform.w_axis.x,
                    insts[k + 1].transform.w_axis.x,
                    insts[k + 2].transform.w_axis.x,
                    insts[k + 3].transform.w_axis.x,
                ]) + dx)
                    .into();
                let wy: [f32; 4] = (f32x4::new([
                    insts[k].transform.w_axis.y,
                    insts[k + 1].transform.w_axis.y,
                    insts[k + 2].transform.w_axis.y,
                    insts[k + 3].transform.w_axis.y,
                ]) + dy)
                    .into();
                let wz: [f32; 4] = (f32x4::new([
                    insts[k].transform.w_axis.z,
                    insts[k + 1].transform.w_axis.z,
                    insts[k + 2].transform.w_axis.z,
                    insts[k + 3].transform.w_axis.z,
                ]) + dz)
                    .into();
                for j in 0..4 {
                    insts[k + j].transform.w_axis.x = wx[j];
                    insts[k + j].transform.w_axis.y = wy[j];
                    insts[k + j].transform.w_axis.z = wz[j];
                }
                k += 4;
            }
            while k < insts.len() {
                moved(&mut insts[k].transform, d);
                k += 1;
            }
            let prevs = &mut self.objects.previous_transforms;
            k = 0;
            while k + 4 <= prevs.len() {
                let wx: [f32; 4] = (f32x4::new([
                    prevs[k].w_axis.x,
                    prevs[k + 1].w_axis.x,
                    prevs[k + 2].w_axis.x,
                    prevs[k + 3].w_axis.x,
                ]) + dx)
                    .into();
                let wy: [f32; 4] = (f32x4::new([
                    prevs[k].w_axis.y,
                    prevs[k + 1].w_axis.y,
                    prevs[k + 2].w_axis.y,
                    prevs[k + 3].w_axis.y,
                ]) + dy)
                    .into();
                let wz: [f32; 4] = (f32x4::new([
                    prevs[k].w_axis.z,
                    prevs[k + 1].w_axis.z,
                    prevs[k + 2].w_axis.z,
                    prevs[k + 3].w_axis.z,
                ]) + dz)
                    .into();
                for j in 0..4 {
                    prevs[k + j].w_axis.x = wx[j];
                    prevs[k + j].w_axis.y = wy[j];
                    prevs[k + j].w_axis.z = wz[j];
                }
                k += 4;
            }
            while k < prevs.len() {
                moved(&mut prevs[k], d);
                k += 1;
            }
        } else {
            for i in &mut self.objects.instances {
                if self
                    .mesh_visual
                    .get(i.mesh.index())
                    .is_none_or(Option::is_none)
                {
                    moved(&mut i.transform, d);
                }
            }
            for (index, m) in self.objects.previous_transforms.iter_mut().enumerate() {
                if self.objects.instances.get(index).is_none_or(|i| {
                    self.mesh_visual
                        .get(i.mesh.index())
                        .is_none_or(Option::is_none)
                }) {
                    moved(m, d);
                }
            }
        }
        for m in self
            .objects
            .previous_joint_palettes
            .iter_mut()
            .flat_map(|p| &mut p.matrices)
        {
            moved(m, d);
        }
        for i in &mut self.objects.skinned_instances {
            moved(&mut i.transform, d);
        }
        for w in &mut self.objects.worn {
            w.line += d.y;
            w.mud_line += d.y;
            w.wheels.rear = (glam::Vec3::from(w.wheels.rear) + d).to_array();
        }
        self.frame.camera.position += d;
        self.frame.camera.target += d;
        if let Some(camera) = &mut self.frame.motion_camera {
            camera.position += d;
            camera.target += d;
        }
        if let crate::ShadowBounds::Sphere { center, .. } = &mut self.lighting.light.shadow_bounds {
            *center += d;
        }
        if let Some(f) = &mut self.look.fog_of_war {
            f.min -= match f.plane {
                crate::SightPlane::Ground => glam::Vec2::new(origin.x, origin.z),
                crate::SightPlane::Flat => origin.truncate(),
            };
        }
        for m in &mut self.atmosphere.wind_motors {
            m.position -= origin;
        }
        for p in &mut self.atmosphere.grass_pushers {
            p.position -= origin;
        }
        for l in &mut self.lighting.lights {
            l.position += d;
        }
        for v in &mut self.frame.views {
            v.camera.position += d;
            v.camera.target += d;
            if let Some(m) = &mut v.mirror {
                moved(&mut m.transform, d);
            }
        }
        for s in &mut self.sprite.sprites {
            s.position += d;
        }
        for s in &mut self.sprite.sprite_shadows {
            s.ground.height += d.y;
            if let Some(b) = &mut s.ground.bend {
                for h in b.heights.iter_mut().flatten() {
                    *h += d.y;
                }
            }
        }
        for t in &mut self.sprite.texts {
            t.position += d;
        }
        for m in &mut self.sprite.sprite_meshes {
            for v in &mut m.vertices {
                v.position += d;
            }
            if let Some(skin) = &mut m.skin {
                for bone in &mut skin.bones {
                    moved(bone, d);
                }
            }
        }
        for t in &mut self.sprite.tile_layers {
            t.origin += d;
        }
        for p in &mut self.effects.particles {
            moved(&mut p.transform, d);
            crate::particles::shift_particle_air(&mut p.air, d);
        }
        for h in self.effects.particle_history.values_mut() {
            *h = moved_copy(&mut memo.particle_histories, h, d, |src| {
                let mut copy = src.clone();
                copy.shift(d);
                copy
            });
        }
        for m in &mut self.effects.effect_meshes {
            moved(&mut m.transform, d);
        }
        for c in &mut self.world.colliders {
            move_collider(c, d);
        }
        for m in &mut self.world.collider_motion {
            m.about += d;
        }
        for f in &mut self.world.force_fields.fields {
            f.at.position += d;
        }
        for p in &mut self.objects.debris {
            p.position += d;
        }
        for t in &mut self.effects.trails {
            t.position += d;
        }
        for r in &mut self.effects.ribbons {
            for p in &mut r.points {
                p.position += d;
            }
        }
        for b in &mut self.effects.beams {
            b.start += d;
            b.end += d;
        }
        for l in self.effects.lines.iter_mut().filter(|l| !l.screen) {
            moved(&mut l.transform, d);
        }
        for p in self.effects.points.iter_mut().filter(|p| !p.screen) {
            moved(&mut p.transform, d);
        }
        for x in &mut self.effects.decals {
            moved(&mut x.transform, d);
        }
        for l in &mut self.sprite.lights_2d {
            l.position += d2;
        }
        for o in &mut self.sprite.occluders_2d {
            o.center += d2;
        }
        for p in &mut self.lighting.reflection_probes {
            p.position += d;
        }
        for v in &mut self.lighting.baked.volumes {
            v.min += d;
            v.max += d;
        }
        for r in &mut self.lighting.live_regions {
            r.min += d;
            r.max += d;
        }
        if let Some(g) = &mut self.lighting.environment.ground {
            g.center += d;
        }
        if let Some(f) = &mut self.atmosphere.fog {
            f.height += d.y;
        }
        for v in &mut self.atmosphere.fog_volumes {
            v.at.position += d;
        }
        for w in &mut self.world.water {
            moved(&mut w.transform, d);
            match &mut w.form {
                crate::WaterForm::Sea(s) => {
                    if let Some(s) = &mut s.shore {
                        s.origin += Vec2::new(d.x, d.z);
                    }
                }
                crate::WaterForm::River(r) => {
                    r.course = moved_copy(&mut memo.rivers, &r.course, d, |r| r.translated(d));
                }
                crate::WaterForm::Lake(l) => {
                    if let crate::LakeOutline::Mesh { field, .. } = &mut l.outline {
                        *field = moved_copy(&mut memo.meshes, field, d, |m| m.translated(d));
                    }
                }
            }
        }
        for t in &mut self.world.terrain_stamps {
            moved(&mut t.transform, d);
        }
        for t in &mut self.world.terrains {
            moved(&mut t.transform, d);
        }
        // A set's copies stand in their scatter's frame, and the clearings
        // in the scene's: left unmoved, both stayed at the old origin's
        // place (a set's copies drawn kilometres off their ground).
        for s in &mut self.world.scatters {
            if let Some(i) = &mut s.instances {
                moved(&mut i.transform, d);
            }
        }
        for m in &mut self.world.ground_marks {
            m.mark.from += d;
            m.mark.to += d;
        }
        for r in &mut self.world.raised {
            r.at += d;
        }
        for c in &mut self.world.scatter_clearings {
            moved(&mut c.transform, d);
        }
        for w in &mut self.sprite.water_2d {
            w.origin += d2;
        }
        for m in &mut self.sprite.metaballs {
            m.particles = m.particles.iter().map(|p| *p + d2).collect();
        }
        for f in &mut self.world.fluids_3d {
            f.particles = f.particles.iter().map(|p| *p + d).collect();
            if let Some(v) = &mut f.visual {
                let v = std::sync::Arc::make_mut(v);
                v.centre += d;
                v.emit_at += d;
                v.sink = v.sink.map(|(lo, hi)| (lo + d, hi + d));
                for c in &mut v.solids {
                    move_collider(c, d);
                }
            }
        }
        sweep(&mut memo.rivers);
        sweep(&mut memo.meshes);
        sweep(&mut memo.particle_histories);
    }
}

fn move_collider(c: &mut SceneCollider, d: Vec3) {
    match c {
        SceneCollider::Plane { normal, offset } => *offset += normal.dot(d),
        SceneCollider::Box { transform, .. }
        | SceneCollider::Cylinder { transform, .. }
        | SceneCollider::Convex { transform, .. }
        | SceneCollider::HeightField { transform, .. }
        | SceneCollider::TriMesh { transform, .. }
        | SceneCollider::Stand { transform, .. } => moved(transform, d),
        SceneCollider::Sphere { center, .. } => *center += d,
        SceneCollider::Capsule { a, b, .. } => {
            *a += d;
            *b += d;
        }
    }
}

/// What the renderer kept from frames drawn at another origin, carried to
/// this frame's: `d` is the old origin minus the new (added to positions
/// in the old frame's coordinates).
pub(crate) fn shift_matrix(m: Mat4, d: Vec3) -> Mat4 {
    // A clip position of the old frame: M · p_old = M · (p_new - d).
    m * Mat4::from_translation(-d)
}

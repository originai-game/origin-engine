//! Shared draw-list construction for GPU- and CPU-simulated particle systems
//! and their sub-emitter children.

use super::*;

pub(super) const FULL_UV: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// Returns the tight non-transparent UV box for a plain single-frame textured
/// billboard emitter without effect materials (100% pixel-identical cutout).
pub(super) fn billboard_crop(
    e: &ParticleEmitter,
    texture_bounds: &impl Fn(usize) -> [f32; 4],
) -> [f32; 4] {
    if !matches!(e.render, ParticleRender::Billboard)
        || e.effect.is_some()
        || e.sheet.mode != SheetMode::Off
        || e.sheet.columns > 1
        || e.sheet.rows > 1
    {
        return FULL_UV;
    }
    e.texture.map_or(FULL_UV, |t| texture_bounds(t.index()))
}

/// The least screen a half-resolution system's particles cover together,
/// in squares of the view's height: below it the full-resolution fill
/// costs too little to be worth the pass.
const HALF_RES_COVER: f32 = 0.15;
/// The least share of the view's height a splash's mist draws there from: its drops
/// are far under it.
const MIST_SIZE: f32 = 0.015;

/// How much of the view a system's particles cover: one particle's largest
/// side as a share of the view's height at the emitter's depth, and how
/// many particles there are (live, or at most).
#[derive(Clone, Copy, Debug)]
pub(super) struct Cover {
    pub share: f32,
    pub count: u32,
}

/// The [`Cover`] of `count` particles of `e` placed by `transform` at view
/// depth `depth` in the scene's camera.
pub(super) fn cover(
    scene: &RenderScene,
    e: &ParticleEmitter,
    transform: Mat4,
    depth: f32,
    count: u32,
) -> Cover {
    let peak =
        |c: &crate::particles::Curve| c.keys.iter().map(|k| k.1.abs()).fold(0.0_f32, f32::max);
    let side = e.size[0].abs().max(e.size[1].abs())
        * peak(&e.size_over_life).max(e.height_over_life.as_ref().map_or(0.0, peak))
        * crate::particles::transform_scale(transform);
    let view = match scene.frame.camera.projection {
        crate::Projection::Orthographic { height } => height.abs(),
        crate::Projection::Perspective { fov_y_degrees }
        | crate::Projection::PerspectiveShifted { fov_y_degrees, .. } => {
            2.0 * depth.max(scene.frame.camera.near.max(1e-3))
                * (fov_y_degrees.to_radians() * 0.5).tan()
        }
    };
    Cover {
        share: if side.is_finite() {
            side / view.max(1e-6)
        } else {
            0.0
        },
        count,
    }
}

/// Whether a 3D system draws in the half-resolution pass (`fx.half`: a
/// quarter of the fill, composited onto the full resolution against the
/// depth): the engine's choice for large, low-detail billboards. A
/// camera-facing billboard without an effect hook, with an ordered look, whose
/// particles are each at least the budget's share of the view's height and
/// together cover [`HALF_RES_COVER`] of it. Whether it fades softly
/// against the depth is apart from this: one without a soft distance is
/// hidden behind the half-resolution depth outright (`particle_soft`).
/// Uses `main_oit_capable` (not `oit_order_free`) so alpha billboards do not
/// double-draw in both OIT and half-res when reflection probes or secondary views exist.
/// The mist a splash throws up ([`EmitterShape::Points`]) is too fine to tell its
/// streaks apart and fills the view where it is near, so it goes there at every
/// quality, over whatever else is blended.
pub(super) fn qualifies_half_res(
    scene: &RenderScene,
    kind: DrawKind,
    fx: FxLook,
    look: Look,
    e: &ParticleEmitter,
    cover: Cover,
    main_oit_capable: bool,
) -> bool {
    let budget = crate::particles::budget::FxBudget::of(scene.frame.quality.effects);
    let mist = matches!(e.shape, EmitterShape::Points { .. });
    let least = if mist {
        MIST_SIZE
    } else {
        budget.half_res_size
    };
    scene.frame.debug == crate::DebugView::None
        && kind == DrawKind::Billboard
        && look.hook.is_none()
        && (mist || !matches!(e.align, ParticleAlign::Velocity { .. }))
        && cover.share >= least
        && cover.count as f32 * cover.share * cover.share >= HALF_RES_COVER
        // A pure glow hides nothing, but smoke can hide it. Compositing
        // it after OIT would put it in front of every full-size layer.
        && fx.blend() == FxBlend::Ordered
        && (mist || budget.half_res_ordered || !main_oit_capable)
}

/// The box a system's particles are drawn in, from `b`, the box they stay
/// in at the tick: a local-space system's moves with its emitter's drawn
/// place (`b` is round the emitter, whatever its turn).
pub(super) fn drawn_bound(
    e: &ParticleEmitter,
    sys: &ParticleSystem,
    drawn: Mat4,
    b: (Vec3, Vec3),
) -> (Vec3, Vec3) {
    if e.space != SimulationSpace::Local || drawn == sys.transform {
        return b;
    }
    let d = drawn.w_axis.truncate() - sys.transform.w_axis.truncate();
    (b.0.min(b.0 + d), b.1.max(b.1 + d))
}

/// The effect material an emitter's particles of `kind` draw with.
pub(super) fn effect_of<'s>(
    scene: &'s RenderScene,
    e: &ParticleEmitter,
    kind: DrawKind,
    emitter: EmitterKey,
) -> Result<
    (
        Option<crate::EffectMaterialHandle>,
        Option<&'s crate::EffectMaterial>,
    ),
    RenderError,
> {
    let Some(h) = e.effect else {
        return Ok((None, None));
    };
    let m = scene.effect_material(h).ok_or_else(|| {
        RenderError::InvalidHandle(format!("{emitter}: effect material {}", h.index()))
    })?;
    Ok(match kind {
        DrawKind::Billboard | DrawKind::Mesh | DrawKind::Trail | DrawKind::Distort => {
            (Some(h), Some(m))
        }
        DrawKind::Sprite => (None, None),
    })
}

/// A draw entry's trail: its seconds between samples and its newest
/// sample at the system's `time`.
pub(super) fn newest_sample(entry: &mut EmitterDrawGpu, interval: Option<f32>, time: f32) {
    if let Some(iv) = interval {
        let (i, age) = crate::particles::trail_newest(time, iv);
        entry.trail[2] = iv;
        entry.trail[3] = i as f32;
        entry.counts2[2] = age;
    }
}

/// World-space AABB enclosing a sub-emitter child's particles born anywhere
/// its parent's were over the child's lifetime (`parent`), each inheriting
/// `inherit` of its parent's velocity.
pub(super) fn child_bound(
    ce: &ParticleEmitter,
    sys: &ParticleSystem,
    parent: Option<Swept>,
    inherit: f32,
    parent_scale: f32,
    tick_rate: f32,
    force_fields_peak: f32,
) -> Option<(Vec3, Vec3)> {
    let parent = parent?;
    let (plo, phi) = parent.births;
    let (clo, chi, _) = reach(
        ce,
        Mat4::from_scale(Vec3::splat(parent_scale)),
        tick_rate,
        0.0,
        parent.speed * inherit.abs(),
    );
    let life = ce.max_lifetime() + 2.0 / tick_rate.max(1e-3);
    let c_pull = ce.force_fields.abs() * force_fields_peak;
    let air = (air_peak(ce, &sys.air) * life + 0.5 * c_pull * life * life).min(500.0);
    let (lo, hi) = (plo + clo - Vec3::splat(air), phi + chi + Vec3::splat(air));
    if ce.seek.is_none() {
        return Some((lo, hi));
    }
    let target = sys.transform.transform_point3(sys.target);
    Some((lo.min(target - 1.0), hi.max(target + 1.0)))
}

/// Tie-break order at equal view depth (the order views without the
/// order-independent pass draw in): what covers, then what multiplies and
/// subtracts, then what glows over them, then what bends them.
pub(super) fn fx_order(fx: FxLook) -> u8 {
    match fx {
        FxLook::Medium { .. } | FxLook::Surface { .. } => 0,
        FxLook::Multiply => 1,
        FxLook::Subtract => 2,
        FxLook::Emissive { .. } => 3,
        FxLook::Distortion { .. } => 4,
    }
}

/// The soft distance a system of `e` drawn with `material` fades by
/// (`EmitterDraw.render.z`): the larger of its emitter's and its
/// material's; without either, below 0: the engine's, half of each
/// particle's radius; 0 (none) where the frame's quality draws no soft
/// particles.
pub(super) fn soft_of(
    scene: &RenderScene,
    e: &ParticleEmitter,
    material: Option<&crate::EffectMaterial>,
) -> f32 {
    if !scene.frame.quality.soft_particles {
        return 0.0;
    }
    let material = material.and_then(|m| m.soft_depth);
    if let Some(distance) = material {
        e.soft_distance.max(distance)
    } else if e.soft_distance > 0.0 {
        e.soft_distance
    } else if matches!(e.render, ParticleRender::Mesh { .. }) {
        0.0
    } else {
        -1.0
    }
}

/// Shared metadata needed to push a child [`FrameSystem`] for either the GPU or CPU path.
pub(super) struct ChildDrawArgs<'a> {
    pub sys: &'a ParticleSystem,
    pub parent_emitter: &'a ParticleEmitter,
    pub child_idx: usize,
    pub ce: &'a ParticleEmitter,
    pub seed: u32,
    /// The drawn instant ([`ParticleSystem::present_seconds`]).
    pub present: f32,
    pub depth: f32,
    pub layers: u32,
    pub slots: [std::ops::Range<u32>; 2],
    /// Its particles: live, or at most.
    pub count: u32,
    pub source: VertexSource,
    pub bound: Option<(Vec3, Vec3)>,
    pub main_oit_capable: bool,
    /// The share of its emission the frame's quality kept: its parent's
    /// (a child is born at its parent's thinned emission).
    pub thinning: f32,
}

/// Builds and pushes one sub-emitter child's draw entry and [`FrameSystem`].
pub(super) fn push_child_draw(
    scene: &RenderScene,
    args: ChildDrawArgs<'_>,
    texture_bounds: &impl Fn(usize) -> [f32; 4],
    draw_entries: &mut Vec<EmitterDrawGpu>,
    out: &mut ParticleFrame,
) -> Result<(), RenderError> {
    let ce = args.ce;
    let ckind = draw_kind(ce);
    let budget = crate::particles::budget::FxBudget::of(scene.frame.quality.effects);
    if ckind == DrawKind::Distort {
        if !budget.distortion {
            return Ok(());
        }
        out.distortion = true;
    }
    let (ceffect, cmaterial) = effect_of(
        scene,
        ce,
        ckind,
        EmitterKey::Scene(
            args.parent_emitter.sub_emitters[args.child_idx]
                .emitter
                .index(),
        ),
    )?;
    let csoft = soft_of(scene, ce, cmaterial);
    out.needs_depth |= csoft != 0.0;
    out.soft |= csoft != 0.0;
    let cfx = fx_of(ce, cmaterial);
    let clook = look_of(ckind, cmaterial, cfx);
    let draw_entry = draw_entries.len() as u32;
    let entry = emitter_draw_gpu(
        ce,
        Mat4::IDENTITY,
        args.present,
        (args.sys.tint, args.sys.opacity),
        args.sys.hue,
        crate::particles::child_seed(args.seed, args.child_idx),
        ce.texture.is_some(),
        csoft,
        billboard_crop(ce, texture_bounds),
        true,
        cfx,
        crate::particles::budget::FxBudget::of(scene.frame.quality.effects).cheap_medium,
        args.thinning,
    );
    draw_entries.push(entry);
    out.systems.push(FrameSystem {
        id: args.sys.id,
        draw_entry,
        fx: cfx,
        texture: ce.texture,
        depth: args.depth,
        layers: args.layers,
        child: Some(args.child_idx),
        slots: args.slots,
        source: args.source,
        bound: args.bound,
        kind: ckind,
        mesh: match ce.render {
            ParticleRender::Mesh { mesh } => Some(mesh),
            _ => None,
        },
        effect: ceffect,
        look: clook,
        half_res: qualifies_half_res(
            scene,
            ckind,
            cfx,
            clook,
            ce,
            cover(scene, ce, args.sys.transform, args.depth, args.count),
            args.main_oit_capable,
        ),
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn billboard_softness_distinguishes_omission_from_zero() {
        let mut scene = RenderScene::new();
        scene.frame.quality.soft_particles = true;
        let mut e = ParticleEmitter::default();
        let mut m = crate::EffectMaterial::default();
        assert_eq!(soft_of(&scene, &e, Some(&m)), -1.0);
        m.soft_depth = Some(0.0);
        assert_eq!(soft_of(&scene, &e, Some(&m)), 0.0);
        e.soft_distance = 0.15;
        assert_eq!(soft_of(&scene, &e, Some(&m)), 0.15);
        m.soft_depth = Some(0.4);
        assert_eq!(soft_of(&scene, &e, Some(&m)), 0.4);
        scene.frame.quality.soft_particles = false;
        assert_eq!(soft_of(&scene, &e, Some(&m)), 0.0);
    }

    #[test]
    fn mesh_emitter_without_soft_distance_does_not_force_depth() {
        let scene = RenderScene::new();
        let e = ParticleEmitter {
            render: ParticleRender::Mesh {
                mesh: crate::MeshHandle::from_index(0),
            },
            soft_distance: 0.0,
            ..Default::default()
        };
        assert_eq!(
            soft_of(&scene, &e, None),
            0.0,
            "mesh emitter without explicit soft_distance should not return -1.0"
        );
    }

    #[test]
    fn child_distortion_respects_low_quality_budget() {
        let mut scene = RenderScene::new();
        scene.frame.quality.effects = crate::QualityPreset::Low;
        let child = ParticleEmitter {
            look: Some(FxLook::Distortion { strength: 0.05 }),
            ..Default::default()
        };
        let child_h = scene.add_emitter(child.clone());
        let parent = ParticleEmitter {
            sub_emitters: vec![crate::particles::SubEmitter {
                trigger: crate::particles::SubTrigger::Event(
                    crate::particles::ParticleEventKind::Death,
                ),
                emitter: child_h,
                count: 1,
                inherit_velocity: 0.0,
            }],
            ..Default::default()
        };
        let parent_h = scene.add_emitter(parent.clone());
        let sys = ParticleSystem::new(1, parent_h, Mat4::IDENTITY, 1, 1);
        let mut entries = Vec::new();
        let mut frame = ParticleFrame::default();
        push_child_draw(
            &scene,
            ChildDrawArgs {
                sys: &sys,
                parent_emitter: &parent,
                child_idx: 0,
                ce: &child,
                seed: 1,
                present: 0.0,
                depth: 5.0,
                layers: 1,
                slots: [0..1, 0..0],
                count: 1,
                source: VertexSource::Cpu(Packed::default()),
                bound: None,
                main_oit_capable: true,
                thinning: 1.0,
            },
            &|_| FULL_UV,
            &mut entries,
            &mut frame,
        )
        .expect("push_child_draw");
        assert!(
            !frame.distortion,
            "child distortion must respect FxBudget::distortion == false on Low quality"
        );
        assert!(frame.systems.is_empty());
        assert!(entries.is_empty());
    }
}

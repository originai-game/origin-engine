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

/// Whether a 3D billboard system qualifies for the half-resolution soft pass
/// (4x fillrate reduction on large soft clouds/fireballs with bilateral upsample).
/// Uses `main_oit_capable` (not `oit_order_free`) so alpha billboards do not
/// double-draw in both OIT and half-res when reflection probes or secondary views exist.
pub(super) fn qualifies_half_res(
    scene: &RenderScene,
    kind: DrawKind,
    blend: ParticleBlend,
    look: Look,
    soft: f32,
    main_oit_capable: bool,
) -> bool {
    scene.frame.debug == crate::DebugView::None
        && scene.frame.quality.soft_particles
        && kind == DrawKind::Billboard
        && look.hook.is_none()
        && soft >= 0.25
        && (blend == ParticleBlend::Additive
            || (blend == ParticleBlend::Alpha && !main_oit_capable))
}

/// The effect material an emitter's particles of `kind` draw with.
pub(super) fn effect_of<'s>(
    scene: &'s RenderScene,
    e: &ParticleEmitter,
    kind: DrawKind,
    emitter: usize,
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
        RenderError::InvalidHandle(format!("emitter {emitter}: effect material {}", h.index()))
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

/// World-space AABB enclosing a sub-emitter child's particles spawned anywhere
/// inside `parent_bound`.
pub(super) fn child_bound(
    ce: &ParticleEmitter,
    sys: &ParticleSystem,
    parent_bound: Option<(Vec3, Vec3)>,
    parent_scale: f32,
    tick_rate: f32,
    force_fields_peak: f32,
) -> Option<(Vec3, Vec3)> {
    let (plo, phi) = parent_bound?;
    let (clo, chi) = reach(
        ce,
        Mat4::from_scale(Vec3::splat(parent_scale)),
        tick_rate,
        0.0,
        0.0,
    );
    let life = ce.max_lifetime() + 2.0 / tick_rate.max(1e-3);
    let c_pull = ce.force_fields.abs() * force_fields_peak;
    let air = (crate::particles::carrying_air(ce, sys.air, None).length() * life
        + 0.5 * c_pull * life * life)
        .min(500.0);
    Some((plo + clo - Vec3::splat(air), phi + chi + Vec3::splat(air)))
}

/// Tie-break order at equal view depth: alpha/multiply/subtractive before
/// additive so glowing emissives layer cleanly over smoke.
pub(super) fn blend_order(b: ParticleBlend) -> u8 {
    match b {
        ParticleBlend::Alpha => 0,
        ParticleBlend::Multiply => 1,
        ParticleBlend::Subtractive => 2,
        ParticleBlend::Additive => 3,
    }
}

/// Shared metadata needed to push a child [`FrameSystem`] for either the GPU or CPU path.
pub(super) struct ChildDrawArgs<'a> {
    pub sys: &'a ParticleSystem,
    pub parent_emitter: &'a ParticleEmitter,
    pub child_idx: usize,
    pub ce: &'a ParticleEmitter,
    pub seed: u32,
    pub depth: f32,
    pub layers: u32,
    pub slots: [std::ops::Range<u32>; 2],
    pub source: VertexSource,
    pub bound: Option<(Vec3, Vec3)>,
    pub main_oit_capable: bool,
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
    out.distortion |= ckind == DrawKind::Distort;
    let (ceffect, cmaterial) = effect_of(
        scene,
        ce,
        ckind,
        args.parent_emitter.sub_emitters[args.child_idx]
            .emitter
            .index(),
    )?;
    let csoft = if scene.frame.quality.soft_particles {
        ce.soft_distance
            .max(cmaterial.map_or(0.0, |m| m.soft_depth))
            .max(0.0)
    } else {
        0.0
    };
    out.needs_depth |= csoft > 0.0;
    out.soft |= csoft > 0.0;
    let clook = look_of(
        ckind,
        cmaterial,
        cmaterial.and_then(|m| m.shader).map(|h| h.index()),
    );
    let cblend = cmaterial
        .and_then(|m| m.blend)
        .unwrap_or_else(|| ce.blend());
    let draw_entry = draw_entries.len() as u32;
    let entry = emitter_draw_gpu(
        ce,
        Mat4::IDENTITY,
        args.sys.tint,
        args.sys.hue,
        crate::particles::child_seed(args.seed, args.child_idx),
        ce.texture.is_some(),
        csoft,
        billboard_crop(ce, texture_bounds),
        true,
    );
    draw_entries.push(entry);
    out.systems.push(FrameSystem {
        id: args.sys.id,
        draw_entry,
        blend: cblend,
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
        half_res: qualifies_half_res(scene, ckind, cblend, clook, csoft, args.main_oit_capable),
    });
    Ok(())
}

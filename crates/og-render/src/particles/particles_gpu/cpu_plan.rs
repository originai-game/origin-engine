//! CPU particle simulation intake, hosted simulation sync, CPU vertex packing,
//! and 2D CPU sprite emission.

use super::draw_build::*;
use super::gpu_plan::finest_eye;
use super::*;

/// Appends the rows of `ranges`' slots (`per` items a slot) to the
/// frame's CPU vertices; where each range starts (bytes).
pub(super) fn pack<T: bytemuck::Pod>(
    bytes: &mut Vec<u8>,
    items: &[T],
    per: usize,
    ranges: &[std::ops::Range<u32>; 2],
) -> [u64; 2] {
    let all: &[u8] = bytemuck::cast_slice(items);
    let row = per * std::mem::size_of::<T>();
    ranges.clone().map(|r| {
        let at = bytes.len() as u64;
        bytes.extend_from_slice(&all[r.start as usize * row..r.end as usize * row]);
        at
    })
}

/// The main camera as distant rain is gathered for it ([`rain_shows`]).
#[derive(Clone, Copy)]
pub(crate) struct RainView {
    pub view_proj: Mat4,
    pub up: Vec3,
    pub at: Vec3,
    /// The height it draws at (pixels).
    pub height: f32,
}

/// Whom distant rain is gathered for.
#[derive(Clone, Copy)]
enum RainEye<'a> {
    Main(&'a RainView),
    /// The views and probes, by [`finest_eye`].
    Others(f32),
}

// particle_common.wgsl's.
const RAIN_NEAR: f32 = 7.0;
const RAIN_FAR: f32 = 92.0;
const RAIN_SCATTER: f32 = 4.0;
const RAIN_FAINT: f32 = 0.1;

/// Whether a distant rain particle is drawn: `shows` in
/// particles_compact.wgsl, for a device without compute. Its vertex shader
/// tests each again, so this may keep one too many and never one too few.
fn rain_shows(p: &ParticleState, eye: RainEye) -> bool {
    if !p.alive() || p.misc[0] <= 0.0 {
        return false;
    }
    let [x, y, z, _] = p.pos_age;
    let at = Vec3::new(x, y, z);
    let (depth, lens) = match eye {
        RainEye::Others(lens) => (0.0, lens),
        RainEye::Main(v) => (
            v.view_proj.row(3).dot(at.extend(1.0)),
            0.5 * v.height * v.view_proj.row(1).truncate().dot(v.up).abs(),
        ),
    };
    let kept = (p.misc[0] * lens / (RAIN_FAINT * depth.max(RAIN_NEAR))).clamp(0.1, 1.0);
    let h = p.misc[3].to_bits().wrapping_mul(747_796_405);
    // The margin is the shader's rounding.
    if ((h ^ (h >> 15)) & 0xff_ffff) as f32 >= kept * 1.0001 * 16_777_216.0 {
        return false;
    }
    let RainEye::Main(v) = eye else {
        return true;
    };
    let [x, y, z, _] = p.vel_life;
    let reach = 1.74 * RAIN_SCATTER + 0.1 * Vec3::new(x, y, z).length();
    if at.distance(v.at) > RAIN_FAR + reach {
        return false;
    }
    let [x, y, w] = [0, 1, 3].map(|i| v.view_proj.row(i));
    [w + x, w - x, w + y, w - y]
        .iter()
        .all(|side| side.dot(at.extend(1.0)) >= -reach * side.truncate().length())
}

/// Appends the distant rain of `ranges`' slots that `eye` draws, in slot
/// order; where it starts (bytes) and how many there are.
fn pack_rain(
    bytes: &mut Vec<u8>,
    slots: &[ParticleState],
    ranges: &[std::ops::Range<u32>; 2],
    eye: RainEye,
) -> (u64, u32) {
    let (at, mut count) = (bytes.len() as u64, 0);
    for r in ranges {
        for p in &slots[r.start as usize..r.end as usize] {
            if rain_shows(p, eye) {
                bytes.extend_from_slice(bytemuck::bytes_of(p));
                count += 1;
            }
        }
    }
    (at, count)
}

/// A sub-emitter's living particles and the births they are among.
pub(super) fn child_live(c: &crate::particles::ChildParticles) -> (u32, std::ops::Range<u64>) {
    let m = c.slots.len() as u64;
    let last = c.born.wrapping_sub(1);
    let (mut alive, mut oldest) = (0, c.born);
    for (s, p) in c.slots.iter().enumerate() {
        if p.alive() {
            alive += 1;
            oldest = oldest.min(last - (last % m + m - s as u64) % m);
        }
    }
    (alive, oldest..c.born)
}

/// A host's own simulation of a system moved to the scene's render origin,
/// copied when the host hands a new one (a tick stepped it): a frame that
/// hands the same keeps the copy, which the origin's moves since carried.
pub(super) fn take_hosted(
    state: &mut SystemState,
    hosted: &std::sync::Arc<CpuParticles>,
    space: SimulationSpace,
    origin: Vec3,
) {
    if state
        .hosted
        .as_ref()
        .is_some_and(|h| std::sync::Arc::ptr_eq(h, hosted))
    {
        return;
    }
    state.hosted = Some(hosted.clone());
    let cpu = &mut state.cpu;
    cpu.clone_from(hosted);
    let back = |slots: &mut [ParticleState]| {
        for p in slots {
            for (c, o) in p.pos_age.iter_mut().zip(origin.to_array()) {
                *c -= o;
            }
        }
    };
    if origin != Vec3::ZERO {
        if space == SimulationSpace::World {
            back(&mut cpu.slots);
            for p in &mut cpu.trail {
                for (c, o) in p.iter_mut().zip(origin.to_array()) {
                    *c -= o;
                }
            }
        }
        for c in &mut cpu.children {
            back(&mut c.slots);
        }
    }
}

/// How a sprite-mode emitter's sprites blend in the 2D batch: a glow adds,
/// everything else is alpha blended.
pub(super) fn sprite_blend(e: &ParticleEmitter) -> crate::SpriteBlend {
    match e.look() {
        FxLook::Emissive { .. } => crate::SpriteBlend::Additive,
        _ => crate::SpriteBlend::Alpha,
    }
}

/// A sprite-mode emitter's strength in the 2D glow ([`crate::Glow`]): a
/// glow's sprites glow, nothing else does.
pub(super) fn sprite_glow(e: &ParticleEmitter) -> f32 {
    f32::from(u8::from(matches!(e.look(), FxLook::Emissive { .. })))
}

/// Sprite-mode particles as sprites (alive slots, in slot order), as the
/// frame draws them: `drawn` the emitter's drawn transform, `present` the
/// drawn instant ([`ParticleState::drawn_at`]), `thinning` the share of
/// its emission simulated ([`crate::particles::thinned_size`]).
#[allow(clippy::too_many_arguments)]
pub(super) fn push_sprites(
    e: &ParticleEmitter,
    sys: &ParticleSystem,
    (drawn, present): (Mat4, f32),
    slots: &[ParticleState],
    (layer, layers): (i32, u32),
    array: Option<(crate::TextureArrayHandle, u32)>,
    grid: f32,
    world_override: bool,
    thinning: f32,
    out: &mut Vec<ExtraSprite>,
) {
    let grown = crate::particles::thinned_size(thinning);
    let columns = e.sheet.columns.max(1);
    let rows = e.sheet.rows.max(1);
    let blend = sprite_blend(e);
    let z = drawn.w_axis.z;
    let frames = array.map_or_else(|| sheet_frames(&e.sheet), |(_, n)| n);
    let soft = e.round || (e.texture.is_none() && array.is_none());
    let local = !world_override && e.space == SimulationSpace::Local;
    let anchor = Vec2::new(0.5 + e.pivot[0], 0.5 + e.pivot[1]);
    for p in slots.iter().filter_map(|p| p.drawn_at(present)) {
        let (size, mut color, mut rotation, frame) = appearance(e, &p, frames);
        let mut size = size.map(|s| s * grown);
        let tinted = Vec3::new(
            color[0] * sys.tint.x,
            color[1] * sys.tint.y,
            color[2] * sys.tint.z,
        );
        let rgb = og_render_data::hue_rotated(tinted, sys.hue);
        color = [rgb.x, rgb.y, rgb.z, color[3] * sys.opacity];
        let mut pos = Vec3::from_slice(&p.pos_age[..3]);
        let mut vel = Vec3::from_slice(&p.vel_life[..3]);
        if local {
            pos = drawn.transform_point3(pos);
            vel = drawn.transform_vector3(vel);
        }
        if let ParticleAlign::Velocity { stretch } = e.align {
            let speed = Vec2::new(vel.x, vel.y).length();
            if speed > 1e-4 {
                size[1] += speed * stretch.abs();
                rotation = (-vel.x).atan2(vel.y);
            }
        }
        let (col, row) = (frame % columns, frame / columns);
        let (du, dv) = (1.0 / columns as f32, 1.0 / rows as f32);
        let uv_rect = match array {
            Some(_) => [0.0, 0.0, 1.0, 1.0],
            None => [
                col as f32 * du,
                row as f32 * dv,
                (col + 1) as f32 * du,
                (row + 1) as f32 * dv,
            ],
        };
        let mut sprite = Sprite {
            texture: if array.is_some() { None } else { e.texture },
            position: Vec3::new(pos.x, pos.y, z),
            size: Vec2::from(size),
            anchor,
            rotation,
            color,
            uv_rect,
            layer,
            clip: None,
        };
        sprite.snap(grid);
        out.push(ExtraSprite {
            sprite,
            blend,
            glow: sprite_glow(e),
            soft,
            array: array.map(|(a, _)| (a, frame)),
            layers,
        });
    }
}

/// Child slots are already in world space, even under a local 3D parent.
#[allow(clippy::too_many_arguments)]
fn push_child_sprites(
    scene: &RenderScene,
    sys: &ParticleSystem,
    ce: &ParticleEmitter,
    drawn: (Mat4, f32),
    slots: &[ParticleState],
    layer: (i32, u32),
    thinning: f32,
    out: &mut ParticleFrame,
) -> Result<(), RenderError> {
    let array = match ce.array {
        Some(a) => {
            let data = scene.texture_array(a).ok_or_else(|| {
                RenderError::InvalidHandle(format!(
                    "particle system {}: sub-emitter texture array {}",
                    sys.id,
                    a.index()
                ))
            })?;
            Some((a, array_frames(&ce.sheet, data.layers.len() as u32)))
        }
        None => None,
    };
    push_sprites(
        ce,
        sys,
        drawn,
        slots,
        layer,
        array,
        scene.sprite.grid,
        true,
        thinning,
        &mut out.sprites,
    );
    Ok(())
}

/// Steps a CPU-simulated 2D sprite-mode particle system (and its sub-emitters)
/// without cloning `ParticleEmitter`.
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_cpu_sprites(
    scene: &RenderScene,
    sys: &ParticleSystem,
    e: &ParticleEmitter,
    subs: &[Option<&ParticleEmitter>],
    hosted: Option<&std::sync::Arc<CpuParticles>>,
    history: Option<&crate::particles::ParticleHistory>,
    shape_pts: &[[f32; 4]],
    colliders: Colliders<'_>,
    tick_rate: f32,
    quality_thinning: f32,
    (layer, layers): (i32, u32),
    array: Option<(crate::TextureArrayHandle, u32)>,
    state: &mut SystemState,
    out: &mut ParticleFrame,
) -> Result<(), RenderError> {
    // A host simulates every particle: nothing to grow.
    let thinning = if hosted.is_some() {
        1.0
    } else {
        quality_thinning
    };
    match hosted {
        Some(h) => take_hosted(state, h, e.space, scene.frame.origin),
        None => {
            state.hosted = None;
            out.ticks += state.cpu.advance_scaled(
                e,
                sys,
                tick_rate,
                shape_pts,
                colliders,
                subs,
                None,
                history,
                &scene.world.force_fields,
                quality_thinning,
            );
        }
    }
    out.cpu_alive += state.cpu.alive() as u32;
    let drawn = (sys.drawn_transform(), sys.present_seconds(tick_rate));
    push_sprites(
        e,
        sys,
        drawn,
        &state.cpu.slots,
        (layer, layers),
        array,
        scene.sprite.grid,
        false,
        thinning,
        &mut out.sprites,
    );
    for (c, ce) in state.cpu.children.iter().zip(subs) {
        let Some(ce) = ce else { continue };
        if !crate::particles::budget::FxBudget::of(scene.frame.quality.effects).distortion
            && matches!(ce.look(), FxLook::Distortion { .. })
        {
            continue;
        }
        let child_layer = match ce.render {
            ParticleRender::Sprite { layer } => layer,
            _ => layer,
        };
        push_child_sprites(
            scene,
            sys,
            ce,
            drawn,
            &c.slots,
            (child_layer, layers),
            thinning,
            out,
        )?;
    }
    Ok(())
}

/// Per-system inputs needed to plan a 3D CPU-simulated system.
pub(super) struct CpuSystemCtx<'a> {
    pub scene: &'a RenderScene,
    pub sys: &'a ParticleSystem,
    pub key: EmitterKey,
    pub e: &'a ParticleEmitter,
    pub subs: &'a [Option<&'a ParticleEmitter>],
    pub hosted: Option<&'a std::sync::Arc<CpuParticles>>,
    pub history: Option<&'a crate::particles::ParticleHistory>,
    pub shape_pts: &'a [[f32; 4]],
    pub shape_radius: f32,
    pub colliders: Colliders<'a>,
    pub tick_rate: f32,
    pub quality_thinning: f32,
    pub seed: u32,
    /// The emitter's drawn transform and the drawn instant
    /// ([`ParticleSystem::drawn_transform`], [`ParticleSystem::present_seconds`]).
    pub drawn: Mat4,
    pub present: f32,
    pub depth: f32,
    pub layers: u32,
    pub interval: Option<f32>,
    pub pull: f32,
    pub force_fields_peak: f32,
    pub kind: DrawKind,
    pub fx: FxLook,
    pub look: Look,
    pub soft: f32,
    pub effect: Option<crate::EffectMaterialHandle>,
    pub mesh: Option<crate::MeshHandle>,
    pub invisible_parent: bool,
    pub main_oit_capable: bool,
    pub rain_view: &'a RainView,
}

/// Steps and packs a 3D CPU-simulated particle system (and its sub-emitters).
#[allow(clippy::too_many_arguments)]
pub(super) fn plan_cpu_system(
    cx: CpuSystemCtx<'_>,
    state: &mut SystemState,
    cpu_bytes: &mut Vec<u8>,
    texture_bounds: &impl Fn(usize) -> [f32; 4],
    draw_entries: &mut Vec<EmitterDrawGpu>,
    out: &mut ParticleFrame,
) -> Result<(), RenderError> {
    let e = cx.e;
    let sys = cx.sys;
    // A host simulates every particle: nothing to grow.
    let thinning = if cx.hosted.is_some() {
        1.0
    } else {
        cx.quality_thinning
    };
    match cx.hosted {
        Some(h) => take_hosted(state, h, e.space, cx.scene.frame.origin),
        None => {
            state.hosted = None;
            out.ticks += state.cpu.advance_scaled(
                e,
                sys,
                cx.tick_rate,
                cx.shape_pts,
                cx.colliders,
                cx.subs,
                None,
                cx.history,
                &cx.scene.world.force_fields,
                cx.quality_thinning,
            );
        }
    }
    let alive = state.cpu.alive() as u32;
    out.cpu_alive += alive;
    let stepped = state.cpu.last_tick == Some(sys.tick);
    let slots = drawn(
        state.cpu.slots.len() as u32,
        stepped.then(|| crate::particles::live_spawns(e, sys, cx.tick_rate, &state.cpu.clock)),
    );
    let parent_bound = stepped.then(|| {
        swept_bound(
            e,
            cx.subs,
            sys,
            cx.tick_rate,
            &state.cpu.clock,
            &mut state.path,
            cx.pull,
            cx.shape_radius,
        )
    });
    if !cx.invisible_parent {
        let packed = if e.precipitation == og_render_data::PrecipitationLayer::DistantRain {
            // A million particles, most of them beside or behind the eye:
            // gathered here as the compaction gathers them on the GPU.
            let mut gather = |eye| pack_rain(cpu_bytes, &state.cpu.slots, &slots, eye);
            let main = gather(RainEye::Main(cx.rain_view));
            let others = finest_eye(cx.scene).map(|lens| gather(RainEye::Others(lens)));
            Packed {
                rain: Some([main, others.unwrap_or_default()]),
                ..Packed::default()
            }
        } else {
            Packed {
                particles: pack(cpu_bytes, &state.cpu.slots, 1, &slots),
                trails: match state.cpu.trail.is_empty() {
                    true => [0; 2],
                    false => pack(cpu_bytes, &state.cpu.trail, TRAIL_POINTS, &slots),
                },
                rain: None,
            }
        };
        let draw_entry = draw_entries.len() as u32;
        let mut draw = emitter_draw_gpu(
            e,
            cx.drawn,
            cx.present,
            (sys.tint, sys.opacity),
            sys.hue,
            cx.seed,
            e.texture.is_some(),
            cx.soft,
            billboard_crop(e, texture_bounds),
            false,
            cx.fx,
            crate::particles::budget::FxBudget::of(cx.scene.frame.quality.effects).cheap_medium,
            thinning,
        );
        newest_sample(&mut draw, cx.interval, state.cpu.time);
        draw_entries.push(draw);
        let cpu_half = qualifies_half_res(
            cx.scene,
            cx.kind,
            cx.fx,
            cx.look,
            e,
            cover(cx.scene, e, sys.transform, cx.depth, alive),
            cx.main_oit_capable,
        );
        out.systems.push(FrameSystem {
            id: sys.id,
            draw_entry,
            fx: cx.fx,
            texture: e.texture,
            depth: cx.depth,
            layers: cx.layers,
            child: None,
            slots,
            source: VertexSource::Cpu(packed),
            held: false,
            bound: parent_bound.map(|b| drawn_bound(e, sys, cx.drawn, b.bound)),
            kind: cx.kind,
            mesh: cx.mesh,
            effect: cx.effect,
            look: cx.look,
            half_res: cpu_half,
        });
        if !state.cpu.trail.is_empty() {
            push_trail(out, e, cx.scene, cx.key)?;
        }
    }
    let parent_scale = crate::particles::transform_scale(sys.transform);
    for (k, (c, ce)) in state.cpu.children.iter().zip(cx.subs).enumerate() {
        let Some(ce) = ce else { continue };
        if c.slots.is_empty() {
            continue;
        }
        let (alive, live) = child_live(c);
        out.cpu_alive += alive;
        if let ParticleRender::Sprite { layer } = ce.render {
            push_child_sprites(
                cx.scene,
                sys,
                ce,
                (cx.drawn, cx.present),
                &c.slots,
                (layer, cx.layers),
                thinning,
                out,
            )?;
            continue;
        }
        let cslots = drawn(c.slots.len() as u32, Some(live));
        let packed = Packed {
            particles: pack(cpu_bytes, &c.slots, 1, &cslots),
            trails: [0; 2],
            rain: None,
        };
        let cbound = child_bound(
            ce,
            sys,
            parent_bound,
            e.sub_emitters[k].inherit_velocity,
            parent_scale,
            cx.tick_rate,
            cx.force_fields_peak,
        );
        push_child_draw(
            cx.scene,
            ChildDrawArgs {
                sys,
                parent_emitter: e,
                child_idx: k,
                ce,
                seed: cx.seed,
                present: cx.present,
                depth: cx.depth,
                layers: cx.layers,
                slots: cslots,
                count: alive,
                source: VertexSource::Cpu(packed),
                bound: cbound,
                main_oit_capable: cx.main_oit_capable,
                thinning,
            },
            texture_bounds,
            draw_entries,
            out,
        )?;
    }
    Ok(())
}

/// With a trail, the CPU system `out` just took draws its particles' trails
/// too, from its draw entry, or (`head` off) them instead of its particles.
fn push_trail(
    out: &mut ParticleFrame,
    e: &ParticleEmitter,
    scene: &RenderScene,
    emitter: EmitterKey,
) -> Result<(), RenderError> {
    let Some(t) = e.trail else {
        return Ok(());
    };
    let (effect, material) = effect_of(scene, e, DrawKind::Trail, emitter)?;
    let last = out.systems.last_mut().expect("the system's");
    let look = look_of(DrawKind::Trail, material, last.fx);
    if !t.head {
        last.kind = DrawKind::Trail;
        last.mesh = None;
        last.half_res = false;
        (last.effect, last.look) = (effect, look);
        return Ok(());
    }
    let trail = FrameSystem {
        id: last.id,
        draw_entry: last.draw_entry,
        fx: last.fx,
        texture: last.texture,
        depth: last.depth,
        layers: last.layers,
        child: None,
        slots: last.slots.clone(),
        source: last.source,
        held: false,
        bound: last.bound,
        kind: DrawKind::Trail,
        mesh: None,
        effect,
        look,
        half_res: false,
    };
    out.systems.push(trail);
    Ok(())
}

#[test]
fn billboard_parent_routes_sprite_child_to_its_array_and_layer() {
    let mut scene = RenderScene::new();
    let array = scene
        .add_texture_array(crate::TextureArrayData {
            layers: vec![crate::TextureSource::Rgba(crate::TextureData {
                width: 1,
                height: 1,
                rgba: vec![255; 4],
                ..Default::default()
            })],
        })
        .unwrap();
    let child = ParticleEmitter {
        render: ParticleRender::Sprite { layer: 7 },
        array: Some(array),
        space: SimulationSpace::Local,
        ..Default::default()
    };
    let parent = ParticleEmitter {
        sub_emitters: vec![crate::particles::SubEmitter {
            trigger: crate::particles::SubTrigger::Life,
            emitter: scene.add_emitter(child.clone()),
            count: 1,
            inherit_velocity: 0.0,
        }],
        ..Default::default()
    };
    let handle = scene.add_emitter(parent.clone());
    let key = EmitterKey::Scene(handle.index());
    let drawn = Mat4::from_translation(Vec3::new(10.0, 20.0, 30.0));
    let sys = ParticleSystem::new(1, handle, drawn, 1, 1);
    let hosted = std::sync::Arc::new(CpuParticles {
        children: vec![crate::particles::ChildParticles {
            born: 1,
            slots: vec![ParticleState {
                pos_age: [2.0, 3.0, 4.0, 0.5],
                vel_life: [0.0, 0.0, 0.0, 1.0],
                misc: [1.0, 0.0, 0.0, 0.0],
            }],
        }],
        ..Default::default()
    });
    // A pixel of 1.5: its corner at (1.5, 2.5) goes to (1.5, 3).
    scene.sprite.grid = 1.5;
    let mut out = ParticleFrame::default();
    let mut bytes = Vec::new();
    plan_cpu_system(
        CpuSystemCtx {
            scene: &scene,
            sys: &sys,
            key,
            e: &parent,
            subs: &[Some(&child)],
            hosted: Some(&hosted),
            history: None,
            shape_pts: &[],
            shape_radius: 0.0,
            colliders: (&[], &[]),
            tick_rate: 60.0,
            quality_thinning: 1.0,
            seed: 1,
            drawn,
            present: 0.0,
            depth: 1.0,
            layers: 4,
            interval: None,
            pull: 0.0,
            force_fields_peak: 0.0,
            kind: DrawKind::Billboard,
            fx: parent.look(),
            look: Look::default(),
            soft: 0.0,
            effect: None,
            mesh: None,
            invisible_parent: false,
            main_oit_capable: false,
            rain_view: &RainView {
                view_proj: Mat4::IDENTITY,
                up: Vec3::Y,
                at: Vec3::ZERO,
                height: 1.0,
            },
        },
        &mut SystemState::new(key, parent.max_particles),
        &mut bytes,
        &|_| FULL_UV,
        &mut Vec::new(),
        &mut out,
    )
    .unwrap();
    assert_eq!(out.systems.len(), 1);
    assert!(bytes.is_empty());
    assert_eq!(out.sprites.len(), 1);
    let sprite = &out.sprites[0];
    assert_eq!(sprite.array, Some((array, 0)));
    assert_eq!(sprite.layers, 4);
    assert_eq!(sprite.sprite.layer, 7);
    assert_eq!(sprite.sprite.position, Vec3::new(2.0, 3.5, 30.0));
}

#[test]
fn distant_rain_is_gathered_as_the_compaction_gathers_it() {
    for (name, v) in [
        ("RAIN_NEAR", RAIN_NEAR),
        ("RAIN_FAR", RAIN_FAR),
        ("RAIN_SCATTER", RAIN_SCATTER),
        ("RAIN_FAINT", RAIN_FAINT),
    ] {
        assert!(COMMON_WGSL.contains(&format!("const {name}: f32 = {v:?};")));
    }
    // Looking down -z, 90 degrees high and wide.
    let view = RainView {
        view_proj: Mat4::from_cols_array(&[
            1.0, 0.0, 0.0, 0.0, // x
            0.0, 1.0, 0.0, 0.0, // y
            0.0, 0.0, 0.0, -1.0, // z
            0.0, 0.0, 0.1, 0.0,
        ]),
        up: Vec3::Y,
        at: Vec3::ZERO,
        height: 1080.0,
    };
    // Random 0 is of every share, however few are drawn.
    let drop = |at: [f32; 3], age: f32, random: f32| ParticleState {
        pos_age: [at[0], at[1], at[2], age],
        vel_life: [0.0, -10.0, 0.0, 1.0],
        misc: [0.001, 0.0, 0.0, random],
    };
    let slots = [
        drop([0.0, 0.0, -20.0], 0.5, 0.0),
        // Dead, behind, beside, and past the rain.
        drop([0.0, 0.0, -20.0], 1.0, 0.0),
        drop([0.0, 0.0, 30.0], 0.5, 0.0),
        drop([60.0, 0.0, -20.0], 0.5, 0.0),
        drop([0.0, 0.0, -110.0], 0.5, 0.0),
        // Outside the view by less than its drops scatter.
        drop([25.0, 0.0, -20.0], 0.5, 0.0),
    ];
    let gather = |eye| {
        let mut bytes = vec![0; 48];
        let (at, count) = pack_rain(&mut bytes, &slots, &[4..6, 0..4], eye);
        assert_eq!(at, 48);
        let kept = bytemuck::cast_slice::<u8, ParticleState>(&bytes[48..]).to_vec();
        assert_eq!(kept.len(), count as usize);
        kept
    };
    assert_eq!(gather(RainEye::Main(&view)), [slots[5], slots[0]]);
    let others = [slots[4], slots[5], slots[0], slots[2], slots[3]];
    assert_eq!(gather(RainEye::Others(128.0)), others);
}

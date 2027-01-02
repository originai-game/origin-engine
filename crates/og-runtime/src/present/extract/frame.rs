//! Per-frame scene extraction and particle colliders.

use super::*;

mod colliders;
mod debris;
mod lights;
mod models;
mod occlusion;
mod origin;
mod weathered;

use colliders::*;
pub(crate) use colliders::{ColliderHistory, SolidMesh};
use debris::*;
pub(crate) use debris::{Seeded, chip_id, chip_meshes, push_piece};
use lights::*;
use models::*;
pub(crate) use occlusion::Touch;
pub(crate) use origin::*;

/// The render target's size, (1, 1) without a renderer.
fn backend_size(rs: &RenderState) -> (u32, u32) {
    rs.backend.as_ref().map_or((1, 1), |b| b.size())
}

/// The frame's beginning, as the stages after it read it.
struct Begun {
    /// What a review camera frames of the last frame, in this frame's world.
    framed: Option<(Vec3, Vec3)>,
    /// The render target's size.
    size: (u32, u32),
    camera: Option<crate::host::wire::record::Camera>,
    settings: Option<crate::host::wire::record::RenderSettings>,
    /// The world's zero in the absolute world (og.WorldOrigin).
    zero: glam::DVec3,
    /// The queued sprites and texts are this tick's (or a command's since).
    fresh: bool,
}

/// Where the frame is seen from: the camera's exposure, the render origin
/// and the camera's forward.
struct View {
    exposure: f32,
    origin: Vec3,
    look_along: Option<Vec3>,
}

/// Rebuild the per-frame part of `rs.scene` from the world as of its tick,
/// stage by stage: the frame begins (the lists cleared, the display frame
/// blended), then the camera, the settings, the models, the meshes, the
/// lights, the effects and the world's other drawables, the text, and the
/// frame's end (queued sprites, lines, motion, views, the UI, the render
/// origin).
pub(crate) fn extract(world: &World, rs: &mut RenderState) {
    crate::present::hlod::collect(world, rs);
    let mut h = std::mem::take(&mut rs.hierarchy);
    let b = begin(world, rs, &mut h);
    let view = camera(rs, &b);
    settings(world, rs, &b, view.exposure);
    let mut keys = std::mem::take(&mut rs.scene.objects.instance_keys);
    keys.clear();
    weathered::name(world, rs, &mut h);
    models(world, rs, &mut h, &b, &mut keys);
    super::geometry::grow_coats(rs);
    meshes(world, rs, &mut h, &mut keys);
    let rigid = keys.len();
    // The authored environment before the lights (a map drawn as the sky
    // keeps the light its own sun) and the atmosphere (whose clouds, weather
    // and lightning modulate its intensity rather than being overwritten).
    super::environment::extract(world, rs);
    lights(world, rs, &mut h);
    let mut touched = std::mem::take(&mut rs.touched_scratch);
    touched.clear();
    let (vp, tick) = effects(world, rs, &mut h, &mut keys, &mut touched);
    rs.scene.frame.sightlines = Default::default();
    weathered::apply(rs, &h, &keys[..rigid], &mut touched);
    if rs.review.is_none() {
        occlusion::apply(world, rs, &mut h, &keys[..rigid], &mut touched);
    }
    occlusion::merge(&mut touched);
    texts(rs, b.fresh, vp);
    finish(world, rs, h, &b, &view, &keys, vp, tick);
    occlusion::clamp_kept_for_touched(
        &mut rs.scene.objects.kept,
        &mut rs.scene.objects.dirty_instances,
        rs.touched_list,
        &rs.touched,
        &touched,
    );
    rs.touched_list = rs.scene.objects.kept.list;
    std::mem::swap(&mut rs.touched, &mut touched);
    rs.touched_scratch = touched;
    rs.scene.objects.instance_keys = keys;
}

/// The frame begins: the hierarchy, timelines' materials and the art
/// contract; the per-frame lists cleared; the display frame between ticks.
fn begin(world: &World, rs: &mut RenderState, h: &mut Hierarchy) -> Begun {
    h.refresh(world);
    // Timelines' material tracks, at their time (presentation only).
    crate::bind::timeline::present(world, rs);
    // The art contract this frame (nothing without project.ts's `look`).
    super::art::frame(world, rs);
    super::fx::settle_lifelike(world, rs);
    // A review camera frames what the last frame drew for its entity, so
    // the models below pick their levels for it (once more at the end).
    let ids = std::mem::take(&mut rs.ids.instances);
    // The last frame was drawn from its render origin; this one is built
    // in the world and moved to its own at the end (`rebase`).
    // In the absolute world (R12's og.WorldOrigin moves the world's zero
    // there); the world's place is it less the zero.
    let drawn_at = std::mem::take(&mut rs.scene.frame.origin);
    let zero = crate::world::origin::zero(world, rs.draw.origin.as_ref());
    let back = drawn_at - zero.as_vec3();
    let framed = super::review::bounds(rs, h, &ids).map(|(a, b)| (a + back, b + back));
    rs.ids.instances = ids;
    let size = backend_size(rs);
    // Preserve the extraction-only background fallback for partial layouts.
    let camera = rs.camera.as_ref().and_then(|layout| {
        let id = world.id_by_name(&layout.schema).ok()?;
        let base = crate::host::wire::record::Camera {
            background: crate::host::wire::Color {
                r: 0.0,
                g: 0.0,
                b: 0.0,
            },
            ..Default::default()
        };
        layout
            .read_packed_over(&world.resource_bytes(id).ok()?, base)
            .ok()
    });
    let settings =
        read_resource::<crate::host::wire::record::RenderSettings>(world, rs.settings.as_ref());
    // A display frame between ticks: every world matrix and the camera
    // from here on are blended with the tick before (`super::interpolate`).
    super::interpolate::begin(world, rs, settings.as_ref(), h);
    let blended = rs.interp.drawn;
    rs.atmo.palettes.clear();
    rs.ids.sprites.clear();
    rs.ids.sprite_meshes.clear();
    rs.ids.tile_layers.clear();
    rs.ids.vfx.clear();
    rs.ids.strips.clear();
    // A display frame draws without a pipeline that is not ready; every
    // other kind waits for the pipelines it meets (og-render
    // gpu/deferred.rs, `FrameKind`).
    rs.scene.frame.display = rs.display.kind.displayed() && !rs.display.capture_only;
    rs.scene.frame.prepare_scripted = rs.display.kind == crate::FrameKind::Prepare;
    let scene = &mut rs.scene;
    scene.objects.instances.clear();
    scene.objects.dirty_instances.clear();
    scene.objects.static_count = 0;
    scene.lighting.lights.clear();
    scene.sprite.texts.clear();
    scene.sprite.sprites.clear();
    scene.sprite.sprite_meshes.clear();
    scene.ui.overlay = None;
    scene.look.color_filter = None;
    scene.look.range_limit = Default::default();
    scene.objects.joint_palettes.clear();
    scene.objects.skinned_instances.clear();
    scene.objects.prepare_morphs.clear();
    rs.fx.surface_instances.clear();
    scene.objects.crowds.clear();
    scene.objects.deformed_vertices.clear();
    scene.objects.previous_deformed_vertices.clear();
    rs.fx.deformed_keys.clear();
    scene.objects.skinned_keys.clear();
    rs.fx.driven_instances.clear();
    rs.fx.drawn_baked = std::mem::take(&mut rs.fx.baked_now);
    scene.sprite.sprite_order.clear();
    scene.sprite.sprite_fx.clear();
    scene.sprite.sprite_arrays.clear();
    scene.sprite.sprite_shadows.clear();
    scene.sprite.sprite_outlines.clear();
    scene.sprite.sprite_shading.clear();
    scene.sprite.text_outlines.clear();
    scene.sprite.tile_layers.clear();
    scene.effects.trail_layers.clear();
    scene.effects.lines.clear();
    scene.effects.points.clear();
    // Layer masks of the sprites, lines, points and particle systems
    // (views.rs): filled by what pushes them, 1 past their ends.
    scene.sprite.sprite_layers.clear();
    // 2D light masks of the sprites (og.LightMask2D): 1 past the end.
    scene.sprite.sprite_light_masks.clear();
    // Billboards (sprites' facing): set by what pushes them, none past the end.
    scene.sprite.sprite_facing.clear();
    scene.sprite.text_facing.clear();
    scene.effects.line_layers.clear();
    scene.effects.point_layers.clear();
    scene.effects.particle_layers.clear();
    let time = world.time();
    scene.frame.tick = time.tick;
    scene.frame.tick_rate = time.rate as f32;
    // The sea's clock between ticks (og_render's `RenderScene::interpolation`).
    scene.frame.interpolation = blended;
    // og.render.sprite and og.render.text are immediate mode: what the last
    // tick submitted (or a command since it) is drawn, and a tick that
    // submitted nothing draws nothing. The queues are cleared lazily by the
    // next submission, so a queue from an older tick is stale here.
    let now = world.time().tick;
    let fresh = rs.texts_tick == now || rs.texts_tick + 1 == now;

    Begun {
        framed,
        size,
        camera,
        settings,
        zero,
        fresh,
    }
}

/// The camera (with a review camera's framing).
// Rendering only: the drawn cameras' field of view.
#[allow(clippy::disallowed_methods)]
fn camera(rs: &mut RenderState, b: &Begun) -> View {
    let (zero, size, framed) = (b.zero, b.size, b.framed);
    let camera = &b.camera;
    // Camera.backgroundTexture + backgroundFit: the renderer's texture it names, once loaded.
    let plate = camera.as_ref().and_then(|c| {
        let idx = crate::world::assets::index_of(c.background_texture as f64)?;
        let tex = rs.textures.get(idx).copied()?;
        let fit = if c.background_fit == crate::host::wire::BackgroundFit::Contain {
            og_render::PlateFit::Contain
        } else {
            og_render::PlateFit::Cover
        };
        Some(og_render::FramePlate::single(tex, fit))
    });
    let scene = &mut rs.scene;
    // Camera.
    let mut exposure = 1.0f32;
    scene.frame.camera_layers = camera.as_ref().map_or(1, |c| c.layers);
    // In the drawn sky's place, whatever the scene's sky or background.
    scene.frame.plate = plate;
    scene.frame.plate_over = None;
    scene.frame.camera_cut = false;
    scene.frame.unseen = rs.interp.display && rs.interp.unseen;
    let (mut origin, mut look_along) = (Vec3::ZERO, None);
    if let Some(c) = camera {
        // Pose and optics blended with the tick before's between ticks.
        let (drawn, cut) = super::interpolate::drawn_camera(&rs.interp, c);
        let c = drawn.as_ref().unwrap_or(c);
        let (position, rot) = super::interpolate::camera_pose(c);
        scene.frame.camera_cut =
            (rs.interp.display && rs.interp.draws(scene.frame.tick, position)) || cut;
        scene.frame.camera = super::super::lens::view(c, size.0 as f32 / size.1.max(1) as f32);
        origin = render_origin(position, zero);
        look_along = Some(og_core::facing::camera_forward(rot));
        exposure = c.exposure.max(0.0);
        let bg = &c.background;
        scene.lighting.environment.background =
            og_render::Background::Color(Vec3::new(bg.r, bg.g, bg.b));
    }
    super::review::apply(&mut scene.frame.camera, rs.review.as_ref(), size, framed);

    View {
        exposure,
        origin,
        look_along,
    }
}

/// RenderSettings: environment, sky, bloom, exposure, tone mapping and
/// the quality fields; a world without the resource draws its defaults.
// Rendering only: the exposure's log.
#[allow(clippy::disallowed_methods)]
fn settings(world: &World, rs: &mut RenderState, b: &Begun, exposure: f32) {
    let s = &b.settings.clone().unwrap_or_default();
    rs.quality_sources = Some((s.quality.as_str(), rs.display.settings.quality));
    let mut exposure = exposure;
    let layouts = &rs.draw;
    let scene = &mut rs.scene;
    // RenderSettings.exposure scales every camera's, as three.js
    // toneMappingExposure does the whole frame's.
    exposure *= s.exposure.max(0.0);
    if s.sky {
        scene.lighting.environment.background = og_render::Background::Sky;
    }
    scene.look.post.bloom = s.bloom.then_some(og_render::Bloom {
        threshold: s.bloom_threshold,
        knee: s.bloom_knee,
        intensity: s.bloom_intensity,
    });
    scene.look.post.tonemap = if s.tone_mapped {
        match s.tone_mapping {
            crate::host::wire::ToneMapping::Agx => og_render::Tonemap::Agx,
            crate::host::wire::ToneMapping::None => og_render::Tonemap::None,
            crate::host::wire::ToneMapping::Neutral => og_render::Tonemap::Neutral,
            crate::host::wire::ToneMapping::Aces => og_render::Tonemap::Aces,
        }
    } else {
        og_render::Tonemap::None
    };
    scene.look.post.agx = og_render::AgxLook {
        contrast: s.agx_contrast.clamp(0.5, 2.0),
        saturation: s.agx_saturation.clamp(0.0, 2.0),
    };
    let night = &s.night_color;
    scene.look.post.night = og_render::NightLook {
        color: glam::Vec3::new(night.r, night.g, night.b),
        depth: s.night_depth.clamp(0.0, 1.0),
    };
    scene.lighting.light_cutoff = s.light_cutoff.max(0.0);
    scene.look.post.exposure_meter = og_render::ExposureMeter {
        low: s.auto_exposure_low,
        high: s.auto_exposure_high,
        centre: s.auto_exposure_centre,
        incident: s.auto_exposure_incident.clamp(0.0, 1.0),
        outside: s.auto_exposure_outside.clamp(0.0, 1.0),
    };
    scene.frame.camera.exposure = if s.auto_exposure {
        og_render::Exposure::Auto {
            compensation: exposure.max(1e-6).log2(),
            min_ev: s.auto_exposure_min,
            max_ev: s.auto_exposure_max.max(s.auto_exposure_min),
            adapt_speed_up: s.adapt_speed_up.max(0.0),
            adapt_speed_down: s.adapt_speed_down.max(0.0),
        }
    } else {
        og_render::Exposure::linear(exposure)
    };
    // The quality fields, one to one (og.render.applyQuality writes a
    // preset's row of them; RenderSettings.quality is only its record).
    // The counts go through f32 as the hand read took them.
    scene.frame.quality = og_render::RenderQuality {
        shadow_filter: match s.shadow_filter {
            crate::host::wire::ShadowFilter::Hard => og_render::ShadowFilter::Hard,
            crate::host::wire::ShadowFilter::Soft => og_render::ShadowFilter::Soft,
            crate::host::wire::ShadowFilter::Layered => og_render::ShadowFilter::Layered,
        },
        bloom: s.bloom_enabled,
        shadowed_lights: s.shadowed_lights as f32 as u32,
        shadow_cascades: (s.shadow_cascades as f32).max(1.0) as u32,
        shadow_cascades_sliced: s.shadow_cascades_sliced,
        shadow_map_scale: s.shadow_map_scale,
        far_shadows: s.far_shadows,
        volumetric_fog: s.volumetric_fog,
        sky_capture_sliced: s.sky_capture_sliced,
        soft_particles: s.soft_particles,
        particle_emission: s.particle_emission.clamp(0.0, 1.0),
        max_vfx: s.max_vfx,
        max_vfx_particles: s.max_vfx_particles,
        ssr: s.screen_space_reflections,
        reflection_layers: s.reflection_layers,
        reflection_size: s.reflection_size,
        contact_shadows: s.contact_shadows,
        ssr_resolution: match s.ssr_resolution {
            crate::host::wire::AoResolutionSetting::PostEffects => None,
            crate::host::wire::AoResolutionSetting::Full => Some(og_render::AoResolution::Full),
            crate::host::wire::AoResolutionSetting::Half => Some(og_render::AoResolution::Half),
        },
        ambient_occlusion: s.ambient_occlusion,
        // On the lazy og.GlobalIllumination's `allowed` (crate::present::fx).
        global_illumination: crate::present::fx::gi_allowed(
            read_resource::<crate::host::wire::record::GlobalIllumination>(
                world,
                layouts.fx.global_illumination.as_ref(),
            )
            .as_ref(),
            rs.fx.gi_preset,
        ),
        ssgi: s.screen_space_gi,
        gi_cascades: (s.gi_cascades as f32).max(1.0) as u32,
        gi_rays: s.gi_rays,
        ao_resolution: match s.ao_resolution {
            crate::host::wire::AoResolutionSetting::PostEffects => None,
            crate::host::wire::AoResolutionSetting::Full => Some(og_render::AoResolution::Full),
            crate::host::wire::AoResolutionSetting::Half => Some(og_render::AoResolution::Half),
        },
        ssr_step_scale: s.ssr_step_scale,
        volumetric_step_scale: s.volumetric_step_scale,
        msaa_samples: (s.msaa_samples as f32).max(1.0) as u32,
        upscaler: match s.upscaler {
            crate::host::wire::Upscaler::Taau => og_render::Upscaler::Taau,
            crate::host::wire::Upscaler::Fsr3 => og_render::Upscaler::Fsr3,
            crate::host::wire::Upscaler::Auto => og_render::Upscaler::Auto,
        },
        max_anisotropy: s.max_anisotropy,
        cloud_step_scale: s.cloud_step_scale,
        cloud_layers: s.cloud_layers.clamp(1, 2),
        cloud_detail: s.cloud_detail,
        cloud_texel: s.cloud_texel.clamp(2, 4),
        air_step_scale: s.air_step_scale,
        terrain: match s.terrain_quality {
            crate::host::wire::TerrainQualitySetting::Low => og_render::TerrainQuality::Low,
            crate::host::wire::TerrainQualitySetting::Medium => og_render::TerrainQuality::Medium,
            crate::host::wire::TerrainQualitySetting::High => og_render::TerrainQuality::High,
        },
        water: match s.water_quality {
            crate::host::wire::GraphicsQuality::Low => og_render::QualityPreset::Low,
            crate::host::wire::GraphicsQuality::Medium => og_render::QualityPreset::Medium,
            crate::host::wire::GraphicsQuality::High => og_render::QualityPreset::High,
        },
        vegetation: match s.vegetation_quality {
            crate::host::wire::GraphicsQuality::Low => og_render::QualityPreset::Low,
            crate::host::wire::GraphicsQuality::Medium => og_render::QualityPreset::Medium,
            crate::host::wire::GraphicsQuality::High => og_render::QualityPreset::High,
        },
        sky: match s.sky_quality {
            crate::host::wire::GraphicsQuality::Low => og_render::QualityPreset::Low,
            crate::host::wire::GraphicsQuality::Medium => og_render::QualityPreset::Medium,
            crate::host::wire::GraphicsQuality::High => og_render::QualityPreset::High,
        },
        effects: match s.effects_quality {
            crate::host::wire::GraphicsQuality::Low => og_render::QualityPreset::Low,
            crate::host::wire::GraphicsQuality::Medium => og_render::QualityPreset::Medium,
            crate::host::wire::GraphicsQuality::High => og_render::QualityPreset::High,
        },
    };
}

/// Whether the frame has terrain work to extract: a terrain loaded, one or
/// a cover drawn last frame (the last to go would stay in the picture), an
/// og.Terrain (which names no loaded terrain yet), or
/// an og.GroundCover, whose instance set stands without any terrain
/// (skipped with none, a world of scattered sets drew no copies).
fn uses_terrain(world: &World, rs: &RenderState) -> bool {
    let rows = |l: &Option<Layout>| {
        l.as_ref()
            .is_some_and(|l| !super::column_rows(world, l).is_empty())
    };
    rs.terrain.loaded.iter().next().is_some()
        || !rs.scene.world.terrains.is_empty()
        || !rs.scene.world.scatters.is_empty()
        || rows(&rs.draw.terrain)
        || rows(&rs.draw.cover)
}

/// The effects games declare, the atmosphere, the environment, probes,
/// terrain, the camera's feel, sprites, tiles and the 2D drawables: the
/// viewport (CSS pixels) and the tick.
fn effects(
    world: &World,
    rs: &mut RenderState,
    h: &mut Hierarchy,
    keys: &mut Vec<(u64, u32)>,
    touched: &mut Vec<(u32, Touch)>,
) -> ((f32, f32), u64) {
    // The effects games declare: the post stack, shake and 2D lighting,
    // then the effect components.
    let tick = world.time().tick;
    super::fx::settings(world, rs);
    super::fx::components(world, rs, h, tick);
    crate::present::vfx::extract(world, rs, h, (keys, touched), tick, true);
    rs.fx.cut_trails(&mut rs.scene, tick, world.time().rate);
    rs.interp.cuts.clear();
    super::fx::particle_surfaces(world, rs);
    rs.fx.reclaim_trail_styles();
    if rs.particle_history.is_empty() {
        rs.scene.effects.particle_history.clear();
    } else {
        rs.scene
            .effects
            .particle_history
            .clone_from(&rs.particle_history);
    }
    // Cloth meshes are instances too: keyed for per-object motion.
    let soft = keys.len();
    keys.extend(super::atmosphere::extract(world, rs, h));
    weathered::soft(rs, h, soft, &keys[soft..]);
    // The fog of war, as this tick's start cast it.
    rs.scene.look.fog_of_war =
        crate::bind::sight::extract(world, rs.draw.engine, rs.draw.sight.as_ref());
    super::probes::extract(world, rs, h);
    super::probes::extract_irradiance_regions(world, rs, h);
    // Scattered copies are instances too, keyed by their terrain cell. A
    // world that has loaded no terrain and has no og.Terrain extracts none:
    // terrain is the 3D world's engine module.
    if uses_terrain(world, rs) {
        keys.extend(super::terrain::extract(world, rs, h));
    }
    colliders(world, rs, h);
    force_fields(world, rs, h);
    let vp = super::fx::viewport(rs);
    // The camera's shake, punch, kick and zones (on the frame only), then
    // og.Sprite rows and tile layers.
    let aspect = match rs.backend.as_ref().map(|b| b.size()) {
        Some((w, ht)) if ht > 0 => w as f32 / ht as f32,
        _ if vp.1 > 0.0 => vp.0 / vp.1,
        _ => 16.0 / 9.0,
    };
    super::feel::camera_frame(world, rs, aspect);
    super::feel::extract(world, rs, h);
    if crate::engine::engine(rs.engine).is_ok_and(|e| {
        e.modules
            .destruction2d
            .1
            .load(std::sync::atomic::Ordering::Relaxed)
    }) {
        crate::bind::destruction2d::extract(world, rs, h);
    }
    super::skeleton2d::extract(world, rs, h);

    (vp, tick)
}

/// Text queued for this frame.
fn texts(rs: &mut RenderState, fresh: bool, vp: (f32, f32)) {
    // Text from the glyph atlas; screen text into the overlay.
    let queued = if fresh {
        std::mem::take(&mut rs.texts)
    } else {
        Vec::new()
    };
    for t in &queued {
        let glyphs = crate::present::faces::text_glyphs(rs, &t.family, &t.text, t.align, t.color);
        let text = og_render::Text {
            glyphs,
            position: t.position,
            size: t.size,
            rotation: t.rotation,
            color: t.color,
            layer: t.layer,
            clip: None,
        };
        let scene = &mut rs.scene;
        if t.screen {
            let o = scene
                .ui
                .overlay
                .get_or_insert_with(|| og_render::Overlay::new(vp.0, vp.1, 0.0));
            let clip = t.clip.map(|c| o.add_clip(c));
            // Not the UI's alone: nothing names what it is made from.
            o.key = None;
            o.texts.push(og_render::Text {
                clip,
                layer: og_render::screen_layer(text.layer),
                ..text
            });
        } else {
            if t.outline > 0.0 {
                scene.sprite.text_outlines.push(og_render::TextOutline {
                    text: scene.sprite.texts.len() as u32,
                    width: t.outline,
                    color: t.outline_color,
                });
            }
            if t.facing != og_render::SpriteFacing::None {
                scene.sprite.text_facing.push(og_render::TextFacing {
                    text: scene.sprite.texts.len() as u32,
                    facing: t.facing,
                });
            }
            scene.sprite.texts.push(text);
        }
    }
    if fresh {
        rs.texts = queued;
    }
}

/// The frame's end: queued sprites, the review camera, lines and points,
/// per-object motion, views, ids, drop shadows, video, the UI, and the
/// render origin.
#[allow(clippy::too_many_arguments)]
fn finish(
    world: &World,
    rs: &mut RenderState,
    mut h: Hierarchy,
    b: &Begun,
    view: &View,
    keys: &[(u64, u32)],
    vp: (f32, f32),
    _tick: u64,
) {
    let (fresh, size, zero, camera) = (b.fresh, b.size, b.zero, b.camera.as_ref());
    let (origin, look_along) = (view.origin, view.look_along);
    if !rs.fills.is_empty() {
        let fills = std::mem::take(&mut rs.fills);
        let overlay = &mut rs.scene.ui.overlay;
        let o = overlay.get_or_insert_with(|| og_render::Overlay::new(vp.0, vp.1, 0.0));
        o.key = None;
        o.sprites.extend(fills);
    }
    // Sprites and ribbons queued this tick.
    super::fx::queued(rs, fresh, vp);
    // The review camera on this frame's instances of its entity.
    if rs.review.is_some() {
        let ids: Vec<u64> = keys.iter().map(|k| k.0).collect();
        let framed = super::review::bounds(rs, &h, &ids);
        super::review::apply(&mut rs.scene.frame.camera, rs.review.as_ref(), size, framed);
    }
    // The pixel grid's snap: after every sprite, tile layer and world text
    // is in and the camera's feel and review have moved it.
    super::fx::snap_to_grid(rs);
    // Lines, points and debug draw (after every instance is in, for the
    // bounds view).
    super::geometry::extract(world, rs, &mut h, vp);
    let list = rs.kept_models.list;
    let lens = camera;
    let physical = rs.review.is_none()
        && lens.is_some_and(|c| {
            c.lens_mode == crate::host::wire::CameraLensMode::Physical || c.post_blending
        });
    let previous = super::fx::motion(
        rs,
        keys,
        world,
        list,
        physical,
        b.settings.as_ref().map_or(10.0, |s| s.snap_distance),
        &mut h,
    );
    if rs.review.is_none()
        && !rs.fx.unasked_blur
        && let Some(c) = lens
    {
        super::super::lens::post::apply(c, &mut rs.scene.look.post, rs.fx.motion_clock.seconds);
    }
    // Layer masks, secondary cameras and custom post passes.
    let settings_exposure = b.settings.as_ref().map_or_else(
        || crate::host::wire::record::RenderSettings::default().exposure,
        |s| s.exposure,
    );
    super::views::extract(world, rs, keys, &mut h, settings_exposure);
    // Which entity each instance came from, for the probe's id pass.
    rs.ids.instances.clear();
    rs.ids.instances.extend(keys.iter().map(|k| k.0));
    // Drop shadows over the terrain under their sprites.
    if !rs.scene.world.terrains.is_empty() && !rs.scene.sprite.sprite_shadows.is_empty() {
        super::terrain::ground_drop_shadows(rs);
    }

    // Each video's texture shows its player's frame.
    super::video::extract(world, rs);
    // The UI, over everything else; anchored nodes moved with their
    // entity's drawn place (`super::interpolate`).
    super::interpolate::ui_anchors(rs, &mut h, camera);
    super::modules::emit(rs);
    // The inspector's gizmo (development builds).
    #[cfg(not(feature = "publish"))]
    crate::author::inspector::emit(rs);
    super::interpolate::end(rs, &mut h);
    rebase(&mut rs.scene, &mut rs.origin_memo, origin, look_along);
    // What the renderer need not compare of the list (`kept.rs`).
    rs.scene.objects.kept =
        rs.kept_models
            .promise(origin, previous, &mut rs.scene.objects.dirty_instances);
    // The frame's zero is the grid point, in the absolute world.
    rs.scene.frame.origin += zero.as_vec3();
    rs.zero = zero.as_vec3();
    rs.hierarchy = h;
}

#[cfg(test)]
mod tests {
    use crate::{
        Dispatch, Fetch, Hooks, RenderBackend, og_engine_create, og_engine_frame,
        og_engine_write_resource, og_game_game, og_host_begin_bundle, og_world_insert,
        og_world_spawn, set_hooks, set_render_backend,
    };
    use og_render::{Exposure, RenderScene, RgbaImage};
    use serde_json::{Value, json};
    use std::cell::RefCell;
    use std::rc::Rc;

    struct NoAssets;

    impl Hooks for NoAssets {
        fn dispatch(&self, _call: &Dispatch) -> Result<Value, String> {
            Ok(Value::Null)
        }
        fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
            Fetch::Failed(format!("{path}: no assets in this test"))
        }
    }

    struct Recorded {
        main: Exposure,
        views: Vec<Exposure>,
        rigid: Vec<(glam::Vec3, u8, f32)>,
    }

    struct Recorder(Rc<RefCell<Option<Recorded>>>);

    impl RenderBackend for Recorder {
        fn tier(&self) -> String {
            "vulkan".into()
        }
        fn size(&self) -> (u32, u32) {
            (320, 180)
        }
        fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
            *self.0.borrow_mut() = Some(Recorded {
                main: scene.frame.camera.exposure,
                rigid: scene
                    .objects
                    .instances
                    .iter()
                    .map(|i| (i.transform.w_axis.truncate(), i.fx.sightlines, i.fx.reveal))
                    .collect(),
                views: scene
                    .frame
                    .views
                    .iter()
                    .map(|v| v.camera.exposure)
                    .collect(),
            });
            Ok(())
        }
        fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
            None
        }
    }

    fn wire(v: Value) -> Vec<u8> {
        crate::wire::encode_value(&crate::wire::WireValue::from(v))
    }

    #[test]
    fn camera_only_removes_geometry_between_eye_and_subject() {
        set_hooks(Rc::new(NoAssets));
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
        let engine = og_engine_create(game, &wire(json!({}))).unwrap();
        let recorded = Rc::new(RefCell::new(None));
        set_render_backend(engine, Some(Box::new(Recorder(recorded.clone())))).unwrap();
        let geometry = crate::og_render_box_geometry(engine, None).unwrap();
        let material = crate::og_render_standard_material(engine, None).unwrap();
        let cube = |x, z| {
            let e = og_world_spawn(engine, Some(&wire(json!({"position":{"x":x,"y":0,"z":z}}))))
                .unwrap() as f64;
            og_world_insert(
                engine,
                e,
                "og.Mesh".into(),
                Some(&wire(json!({"geometry":geometry,"material":material}))),
            )
            .unwrap();
            e
        };
        let subject = cube(0, 0);
        cube(0, 2);
        cube(3, 2);
        cube(0, -2);
        og_world_insert(engine, subject, "og.FollowCamera".into(), Some(&wire(json!({"primed":true,"occludeFade":true,"hideWithin":0.5,"lookOffset":{"x":0,"y":0,"z":0}})))).unwrap();
        let draw = |z: f32| {
            og_engine_write_resource(
                engine,
                "og.Camera".into(),
                &wire(json!({"position":{"x":0,"y":0,"z":z}})),
            )
            .unwrap();
            let frame = og_engine_frame(engine, 1000.0 / 60.0);
            assert!(frame.ok, "{frame:?}");
            let rec = recorded.borrow();
            let rigid = &rec.as_ref().unwrap().rigid;
            assert_eq!(rigid.len(), 4);
            rigid
                .iter()
                .filter(|(_, mask, _)| *mask != 0)
                .copied()
                .collect::<Vec<_>>()
        };
        assert_eq!(draw(5.0), vec![(glam::Vec3::Z * 2.0, 1, 1.0)]);
        assert_eq!(draw(0.25), vec![(glam::Vec3::ZERO, 4, 1.0)]);
        assert!(draw(1.0).is_empty());
    }

    #[test]
    fn secondary_camera_view_scales_by_render_settings_exposure() {
        set_hooks(Rc::new(NoAssets));
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
        let engine = og_engine_create(game, &wire(json!({}))).unwrap();
        let recorded = Rc::new(RefCell::new(None));
        set_render_backend(engine, Some(Box::new(Recorder(recorded.clone())))).unwrap();

        let cam_entity = og_world_spawn(engine, None).unwrap() as f64;
        og_world_insert(
            engine,
            cam_entity,
            "og.CameraView".into(),
            Some(&wire(json!({
                "active": true,
                "exposure": 1.5,
                "viewportX": 0.0,
                "viewportY": 0.0,
                "viewportWidth": 0.5,
                "viewportHeight": 0.5
            }))),
        )
        .unwrap();

        og_engine_write_resource(
            engine,
            "og.RenderSettings".into(),
            &wire(json!({ "exposure": 0.5, "autoExposure": false })),
        )
        .unwrap();

        let answer = og_engine_frame(engine, 1000.0 / 60.0);
        assert!(answer.ok, "{answer:?}");
        {
            let rec = recorded.borrow();
            let rec = rec.as_ref().expect("a frame was drawn");
            assert_eq!(rec.main, Exposure::linear(0.5));
            assert_eq!(rec.views, vec![Exposure::linear(1.5 * 0.5)]);
        }

        og_engine_write_resource(
            engine,
            "og.RenderSettings".into(),
            &wire(json!({ "exposure": 2.0, "autoExposure": true })),
        )
        .unwrap();

        let answer = og_engine_frame(engine, 1000.0 / 60.0);
        assert!(answer.ok, "{answer:?}");
        {
            let rec = recorded.borrow();
            let rec = rec.as_ref().expect("a second frame was drawn");
            match rec.main {
                Exposure::Auto { compensation, .. } => {
                    assert!((compensation - 1.0_f32).abs() < 1e-6);
                }
                other => panic!("expected Auto exposure on main camera, got {other:?}"),
            }
            assert_eq!(rec.views, vec![Exposure::linear(1.5 * 2.0)]);
        }
    }
}

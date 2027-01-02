//! The frame's post stack, 2D lighting and stylise settings, read from the world's resources.

use super::*;
use crate::present::feel::vcam;

/// How much DisplaySettings.reduceFlashing lets the whole picture jump: a change
/// of a tenth of the display's range is where WCAG 2.2 begins to count a flash.
pub(crate) const CALM: f32 = 0.1;

/// Whether neither og.Stylise nor og.MaterialStyle restyles the frame.
pub(crate) fn unstyled(
    restyled: Option<&record::Stylise>,
    surfaces: Option<&record::MaterialStyle>,
) -> bool {
    restyled.is_none_or(|s| *s == Default::default())
        && surfaces.is_none_or(|m| *m == Default::default())
}

/// Whether the frame is [`unstyled`], or drawn under og.MaterialStyle's toon:
/// a drawn world is as alive as a photographed one.
fn alive(restyled: Option<&record::Stylise>, surfaces: Option<&record::MaterialStyle>) -> bool {
    unstyled(restyled, surfaces) || surfaces.is_some_and(|m| m.toon)
}

/// Whether the world is a 3D one whose styles are as `asked`.
fn styled(
    eng: &crate::engine::Engine,
    r: &crate::bind::physics_ext::Reader<'_>,
    asked: fn(Option<&record::Stylise>, Option<&record::MaterialStyle>) -> bool,
) -> Result<bool, String> {
    let st = eng.state.borrow();
    Ok(st.profile != og_physics::PROFILE_2D
        && asked(
            r.declared_resource(st.layouts.get("og.Stylise"))?.as_ref(),
            r.declared_resource(st.layouts.get("og.MaterialStyle"))?
                .as_ref(),
        ))
}

/// Whether the world is a 3D one nothing restyles: what the engine gives a
/// lifelike world unasked keys on it.
pub(crate) fn lifelike(
    eng: &crate::engine::Engine,
    r: &crate::bind::physics_ext::Reader<'_>,
) -> Result<bool, String> {
    styled(eng, r, unstyled)
}

/// Whether the world is a 3D one, lifelike or toon: the air moves in both.
pub(crate) fn natural(
    eng: &crate::engine::Engine,
    r: &crate::bind::physics_ext::Reader<'_>,
) -> Result<bool, String> {
    styled(eng, r, alive)
}

/// Settles [`FxState::lifelike`] and [`FxState::natural`] for this frame, before what is drawn asks it.
pub(crate) fn settle_lifelike(world: &World, rs: &mut RenderState) {
    let layouts = &rs.draw.fx;
    let restyled = read_resource::<record::Stylise>(world, layouts.stylise.as_ref());
    let surfaces = read_resource::<record::MaterialStyle>(world, layouts.material_style.as_ref());
    let (restyled, surfaces) = (restyled.as_ref(), surfaces.as_ref());
    rs.fx.lifelike = rs.fx.realistic && unstyled(restyled, surfaces);
    rs.fx.natural = rs.fx.realistic && alive(restyled, surfaces);
}

/// `PostEffects` and `Lighting2D` into the scene's post stack, shake and 2D lighting.
pub(crate) fn settings(world: &World, rs: &mut RenderState) {
    let unasked = driving::unasked(world, rs);
    let RenderState {
        fx,
        scene,
        draw,
        textures,
        art,
        display,
        ..
    } = rs;
    let layouts = &draw.fx;
    let post = &mut scene.look.post;
    post.ao = None;
    post.outline = None;
    post.depth_of_field = None;
    post.motion_blur = None;
    post.lens_flare = None;
    post.lens_rain = None;
    post.ssr = None;
    post.gi = None;
    post.glow = None;
    post.color_grading = None;
    post.color_adjust = None;
    post.vignette = None;
    post.chromatic_aberration = None;
    post.lens_distortion = None;
    post.screen_blur = None;
    post.film_grain = None;
    post.sharpen = None;
    post.flash = None;
    scene.frame.shake = CameraShake::default();
    scene.sprite.lighting_2d = None;
    if let Some(mut p) = read_resource::<record::PostEffects>(world, layouts.post.as_ref()) {
        if let Some(brain) = read_resource(world, layouts.camera_brain.as_ref()) {
            vcam::draw_focus(vcam::shown_focus(&brain), &mut p);
        }
        let rgb = |c: &wire::Color| Vec3::new(c.r, c.g, c.b);
        let resolution = |r: wire::AoResolution| match r {
            wire::AoResolution::Full => AoResolution::Full,
            wire::AoResolution::Half => AoResolution::Half,
        };
        if p.ao {
            post.ao = Some(AmbientOcclusion {
                radius: p.ao_radius,
                intensity: p.ao_intensity,
                method: match p.ao_method {
                    wire::AoMethod::Auto => AoMethod::Auto,
                    wire::AoMethod::Gtao => AoMethod::Gtao,
                    wire::AoMethod::Ssao => AoMethod::Ssao,
                    wire::AoMethod::Screen => AoMethod::Screen,
                },
                resolution: resolution(p.ao_resolution),
                direct: p.ao_direct.clamp(0.0, 1.0),
                radius_scale: p.ao_radius_scale.max(0.0),
            });
        }
        if p.outline {
            let c = rgb(&p.outline_color);
            post.outline = Some(Outline {
                color: [c.x, c.y, c.z, 1.0],
                width: p.outline_width,
                depth_threshold: p.outline_depth_threshold,
                normal_threshold: p.outline_normal_threshold,
            });
        }
        if p.depth_of_field {
            post.depth_of_field = Some(DepthOfField {
                focus_distance: p.dof_focus_distance,
                focus_range: p.dof_focus_range,
                max_blur: p.dof_max_blur,
                falloff: p.dof_falloff,
                tilt_shift: p.dof_tilt_shift,
                quality: match p.dof_quality {
                    wire::DofQuality::High => DofQuality::High,
                    wire::DofQuality::Low => DofQuality::Low,
                },
            });
        }
        let asked = p.motion_blur_shutter >= 0.0;
        fx.unasked_blur = !asked;
        if p.motion_blur && (asked || unasked > 0.0) {
            post.motion_blur = Some(MotionBlur {
                shutter: if asked {
                    p.motion_blur_shutter
                } else {
                    unasked
                },
                samples: p.motion_blur_samples,
                max_pixels: p.motion_blur_max_pixels,
            });
        }
        let blur_kind = match p.screen_blur {
            wire::ScreenBlur::None => None,
            wire::ScreenBlur::Zoom => Some(ScreenBlurKind::Zoom),
            wire::ScreenBlur::Spin => Some(ScreenBlurKind::Spin),
            wire::ScreenBlur::Directional => Some(ScreenBlurKind::Directional),
        };
        let blur_strength = p.screen_blur_strength;
        if let Some(kind) = blur_kind
            && blur_strength != 0.0
        {
            post.screen_blur = Some(ScreenBlur {
                kind,
                strength: blur_strength,
                center: p.screen_blur_center,
                angle: p.screen_blur_angle.to_radians(),
                samples: p.screen_blur_samples,
            });
        }
        if p.ssr {
            post.ssr = Some(og_render::ScreenSpaceReflections {
                max_distance: p.ssr_max_distance,
                thickness: p.ssr_thickness,
                steps: p.ssr_steps,
                fade: p.ssr_fade,
                intensity: p.ssr_intensity,
                max_roughness: p.ssr_max_roughness,
                resolution: resolution(p.ssr_resolution),
            });
        }
        if p.glow {
            post.glow = Some(Glow {
                intensity: p.glow_intensity,
            });
        }
        if let Some(lut) = crate::world::assets::index_of(p.lut as f64)
            .and_then(|i| fx.luts.get(i))
            .and_then(|l| l.handle)
        {
            post.color_grading = Some(ColorGrading {
                lut,
                intensity: p.lut_intensity,
            });
        }
        let adjust = ColorAdjust {
            temperature: p.temperature,
            tint: p.tint,
            brightness: p.brightness,
            contrast: p.contrast,
            shadows: p.balance_shadows,
            midtones: p.balance_midtones,
            highlights: p.balance_highlights,
            preserve_luminosity: p.preserve_luminosity,
            hue: p.hue,
            saturation: p.saturation,
            vibrance: p.vibrance,
            grayscale: p.grayscale,
            invert: p.invert,
            threshold: p.threshold,
        };
        post.color_adjust = (!adjust.is_identity()).then_some(adjust);
        if p.vignette {
            post.vignette = Some(Vignette {
                intensity: p.vignette_intensity,
                radius: p.vignette_radius,
                smoothness: p.vignette_smoothness,
                color: rgb(&p.vignette_color),
            });
        }
        let aberration = p.chromatic_aberration;
        if aberration > 0.0 {
            post.chromatic_aberration = Some(ChromaticAberration {
                intensity: aberration,
            });
        }
        let lens = p.lens_distortion;
        if lens != 0.0 {
            post.lens_distortion = Some(LensDistortion {
                amount: lens,
                center: p.lens_distortion_center,
            });
        }
        let grain = p.film_grain;
        if grain > 0.0 {
            post.film_grain = Some(FilmGrain {
                intensity: grain,
                size: p.film_grain_size,
            });
        }
        let sharpen = p.sharpen;
        if sharpen >= 0.0 {
            post.sharpen = Some(sharpen);
        }
        let flash = if display.settings.reduce_flashing {
            p.flash.min(CALM)
        } else {
            p.flash
        };
        if flash > 0.0 {
            post.flash = Some(ScreenFlash {
                color: rgb(&p.flash_color),
                amount: flash,
            });
        }
    }
    let restyled = read_resource::<record::Stylise>(world, layouts.stylise.as_ref());
    let surfaces = read_resource::<record::MaterialStyle>(world, layouts.material_style.as_ref());
    scene.look.stylise = stylise(
        restyled.as_ref(),
        surfaces.as_ref(),
        &fx.look.palettes,
        textures,
    );
    post.lens_rain = read_resource::<record::LensRain>(world, layouts.lens_rain.as_ref())
        .or_else(|| fx.lifelike.then(record::LensRain::default))
        .filter(|p| p.enabled)
        .map(|p| og_render::LensRain { amount: p.amount });
    // Painted 2D (crate::present::art::texel_paint): the cook painted and washed
    // each texture in its own texels, so sprites draw without the fullscreen paint
    // pass; video plates are uncooked footage and still keep the look's paint pass.
    art.saved_paint = scene.look.stylise.paint;
    if art.texel_paint && !scene.frame.plate.is_some_and(|p| p.active()) {
        scene.look.stylise.paint = None;
    }
    if let Some(p) = read_resource::<record::LensFlare>(world, layouts.lens_flare.as_ref())
        && p.enabled
    {
        post.lens_flare = Some(LensFlare {
            intensity: p.intensity,
            ghosts: p.ghosts,
            ghost_spacing: p.ghost_spacing,
            ghost_threshold: p.ghost_threshold,
            halo_radius: p.halo_radius,
            halo_thickness: p.halo_thickness,
            halo_threshold: p.halo_threshold,
            chromatic_aberration: p.chromatic_aberration,
            starburst: p.starburst,
            sun: p.sun,
            lights: p.lights,
        });
    }
    // The art contract's line round meshes (ArtLine, art.rs).
    crate::present::art::mesh_line(&art.frame, &mut scene.look.stylise.material);
    // Under the art contract a frame that quantises without a palette of
    // its own takes the contract's (ArtPalette.colors): the colours the
    // cook put the art on are the ones the frame keeps.
    if let Some(q) = scene.look.stylise.quantize.as_mut()
        && q.palette.is_none()
    {
        q.palette = art.frame.palette;
    }
    let gi =
        read_resource::<record::GlobalIllumination>(world, layouts.global_illumination.as_ref())
            .or_else(|| {
                // Without the resource, a 3D world draws it at its record's
                // defaults, whatever look is applied.
                fx.realistic.then(record::GlobalIllumination::default)
            });
    if let Some(g) = gi
        && g.enabled
        && g.allowed
    {
        post.gi = Some(og_render::GlobalIllumination {
            spacing: g.spacing.max(0.05),
            intensity: g.intensity.max(0.0),
        });
    }
    if let Some(l) = read_resource::<record::Lighting2D>(world, layouts.lighting_2d.as_ref())
        && l.enabled
    {
        scene.sprite.lighting_2d = Some(Lighting2d {
            ambient: Vec3::new(l.ambient.r, l.ambient.g, l.ambient.b),
            min_layer: l.min_layer,
            max_layer: l.max_layer,
            resolution: l.resolution,
            shadow_angles: l.shadow_angles,
        });
    }
}

/// Pixel snap (`Stylise.pixelSnap`): on a logical pixel grid with the 2D
/// camera (orthographic, looking down -z), the camera and every world
/// sprite, sprite particle, tile layer and world text move by whole logical pixels, so a
/// scrolling scene never swims between pixel rows and sprites keep their
/// edges. Under a project's art contract, `ArtCamera.pixelPerfect` does the
/// same on the contract's grid. Run once the frame's camera is final (its
/// kick, zone and review) and every one of them is in.
pub(crate) fn snap_to_grid(rs: &mut RenderState) {
    let art = &rs.art.frame;
    let scene = &mut rs.scene;
    scene.sprite.grid = 0.0;
    // The frame's grid (Stylise.pixelHeight with pixelSnap), else the art
    // contract's (ArtCamera.pixelPerfect: ArtPixels.logicalHeight rows of
    // the view, or 1 / ArtPixels.unit world units).
    let rows = match scene.look.stylise.pixel.filter(|p| p.snap && p.height > 0) {
        Some(p) => Some(p.height),
        None if art.pixel_perfect && art.logical_height > 0 => Some(art.logical_height),
        None => None,
    };
    let og_render::Projection::Orthographic { height } = scene.frame.camera.projection else {
        return;
    };
    let unit = match rows {
        Some(rows) => height / rows as f32,
        None if art.pixel_perfect && art.unit > 0.0 => 1.0 / art.unit,
        None => return,
    };
    let forward = (scene.frame.camera.target - scene.frame.camera.position).normalize_or_zero();
    if forward.z > -0.999 {
        return;
    }
    if unit <= 0.0 {
        return;
    }
    scene.sprite.grid = unit;
    let snap = |v: f32| (v / unit).round() * unit;
    let c = &mut scene.frame.camera;
    let d = c.target - c.position;
    c.position.x = snap(c.position.x);
    c.position.y = snap(c.position.y);
    c.target = c.position + d;
    for s in &mut scene.sprite.sprites {
        s.snap(unit);
    }
    for t in &mut scene.sprite.tile_layers {
        t.origin.x = snap(t.origin.x);
        t.origin.y = snap(t.origin.y);
    }
    for t in &mut scene.sprite.texts {
        t.position.x = snap(t.position.x);
        t.position.y = snap(t.position.y);
    }
}

/// `Stylise` and `MaterialStyle` as og-render's description (every
/// primitive `None` or zero unless its field turns it on).
pub(super) fn stylise(
    s: Option<&record::Stylise>,
    m: Option<&record::MaterialStyle>,
    palettes: &[(String, Option<og_render::PaletteHandle>)],
    textures: &crate::world::assets::Slots<og_render::TextureHandle>,
) -> og_render::Stylise {
    let rgb = |c: &wire::Color| [c.r, c.g, c.b];
    let texture =
        |h: u64| crate::world::assets::index_of(h as f64).and_then(|i| textures.get(i).copied());
    let mut out = og_render::Stylise::default();
    if let Some(s) = s {
        let height = s.pixel_height;
        if height > 0 {
            out.pixel = Some(og_render::PixelScale {
                height,
                upscale: s.pixel_upscale,
                snap: s.pixel_snap,
            });
        }
        let posterize = s.posterize;
        // A palette whose streaming group is not resident quantises to none.
        let palette =
            crate::world::assets::index_of(s.palette as f64).and_then(|i| palettes.get(i)?.1);
        let dither = match s.dither {
            wire::DitherPattern::Bayer2 => og_render::DitherPattern::Bayer2,
            wire::DitherPattern::Bayer4 => og_render::DitherPattern::Bayer4,
            wire::DitherPattern::Bayer8 => og_render::DitherPattern::Bayer8,
            wire::DitherPattern::BlueNoise => og_render::DitherPattern::BlueNoise,
            wire::DitherPattern::InterleavedGradient => {
                og_render::DitherPattern::InterleavedGradient
            }
            wire::DitherPattern::None => og_render::DitherPattern::None,
        };
        let space = |v: wire::StyliseSpace| match v {
            wire::StyliseSpace::Surface => og_render::StyliseSpace::Surface,
            wire::StyliseSpace::Object => og_render::StyliseSpace::Object,
            wire::StyliseSpace::Screen => og_render::StyliseSpace::Screen,
        };
        if posterize > 0 || palette.is_some() || dither != og_render::DitherPattern::None {
            out.quantize = Some(og_render::Quantize {
                posterize,
                mode: match s.posterize_mode {
                    wire::PosterizeMode::Tone => og_render::PosterizeMode::Tone,
                    wire::PosterizeMode::Channel => og_render::PosterizeMode::Channel,
                },
                palette,
                dither,
                dither_strength: s.dither_strength,
                dither_scale: s.dither_scale.max(1),
                space: space(s.dither_space),
            });
        }
        let halftone = s.halftone;
        if halftone > 0.0 {
            out.halftone = Some(og_render::Halftone {
                strength: halftone,
                size: s.halftone_size,
                angle_degrees: s.halftone_angle,
                color: rgb(&s.halftone_color),
                space: space(s.halftone_space),
                mode: match s.halftone_mode {
                    wire::HalftoneMode::Cmyk => og_render::HalftoneMode::Cmyk,
                    wire::HalftoneMode::Ink => og_render::HalftoneMode::Ink,
                },
                misregistration: s.halftone_misregistration,
                region: match s.halftone_region {
                    wire::HalftoneRegion::Shade => og_render::HalftoneRegion::Shade,
                    wire::HalftoneRegion::Highlight => og_render::HalftoneRegion::Highlight,
                    wire::HalftoneRegion::Shadow => og_render::HalftoneRegion::Shadow,
                    wire::HalftoneRegion::All => og_render::HalftoneRegion::All,
                },
            });
        }
        let hatching = s.hatching;
        if hatching > 0.0 {
            out.hatching = Some(og_render::Hatching {
                strength: hatching,
                scale: s.hatching_scale,
                levels: s.hatching_levels,
                angle_degrees: s.hatching_angle,
                color: rgb(&s.hatching_color),
                paper: rgb(&s.hatching_paper),
                space: space(s.hatching_space),
                depth: s.hatching_depth,
                distance: s.hatching_distance,
                keep_color: s.hatching_keep_color,
            });
        }
        let paint = og_render::Paint {
            radius: s.paint_radius,
            anisotropy: s.paint_anisotropy,
            edge_darkening: s.paint_edge_darkening,
            bleed: s.paint_bleed,
            strokes: s.paint_strokes,
            canvas: texture(s.paint_canvas),
            canvas_strength: s.paint_canvas_strength,
            canvas_scale: s.paint_canvas_scale,
            canvas_space: space(s.paint_canvas_space),
            canvas_world_scale: s.paint_canvas_world_scale,
            detail: s.paint_detail,
            character_detail: s.paint_character_detail,
            watercolor: og_render::Watercolor {
                edge_darkening: s.watercolor_edge_darkening,
                granulation: s.watercolor_granulation,
                turbulence: s.watercolor_turbulence,
                dry_brush: s.watercolor_dry_brush,
                wobble: s.watercolor_wobble,
                dilution: s.watercolor_dilution,
                paper: rgb(&s.watercolor_paper),
            },
        };
        if paint.paints() || paint.watercolor.active() {
            out.paint = Some(paint);
        }
        if s.ink {
            out.ink = Some(og_render::Ink {
                threshold: s.ink_threshold,
                width: s.ink_width,
                color: rgb(&s.ink_color),
                depth: s.ink_depth,
                depth_threshold: s.ink_depth_threshold,
                normal_threshold: s.ink_normal_threshold,
            });
        }
        let bands = s.depth_bands;
        if bands > 0 {
            out.depth_bands = Some(og_render::DepthBands {
                count: bands,
                fit: s.depth_bands_fit,
                near: s.depth_bands_near,
                far: s.depth_bands_far,
                near_color: rgb(&s.depth_bands_near_color),
                far_color: rgb(&s.depth_bands_far_color),
                flatten: s.depth_bands_flatten,
            });
        }
        let retro = og_render::Retro3d {
            vertex_snap: s.vertex_snap,
            affine: s.affine_texturing,
            depth_bits: s.depth_bits,
        };
        if retro.vertex_snap > 0.0 || retro.affine > 0.0 || retro.depth_bits > 0 {
            out.retro = Some(retro);
        }
    }
    if let Some(m) = m {
        out.material = og_render::MaterialStyle {
            toon: m.toon,
            gradient_map: texture(m.gradient_map),
            shadow_tint: rgb(&m.shadow_tint),
            shadow_tint_amount: m.shadow_tint_amount,
            shadow_darkness: m.shadow_darkness,
            rim_color: rgb(&m.rim_color),
            rim_intensity: m.rim_intensity,
            rim_power: m.rim_power,
            outline_color: rgb(&m.outline_color),
            outline_width: m.outline_width,
            outline_distance: m.outline_distance,
            outline_near_cap: m.outline_near_cap,
            flat_shading: m.flat_shading,
            surface: og_render::MaterialSurface::from_index(m.surface as usize),
            surface_strength: m.surface_strength,
            surface_scale: m.surface_scale,
            toon_ambient: m.toon_ambient,
            toon_softness: m.toon_softness,
            toon_blend: m.toon_blend,
            outline_place: match m.outline_place {
                wire::OutlinePlace::Outside => og_render::OutlinePlace::Outside,
                wire::OutlinePlace::Both => og_render::OutlinePlace::Both,
                wire::OutlinePlace::Inside => og_render::OutlinePlace::Inside,
            },
            outline_folds: m.outline_folds,
            wireframe: m.wireframe,
            wireframe_angle: m.wireframe_angle,
            wireframe_color: rgb(&m.wireframe_color),
        };
    }
    out
}

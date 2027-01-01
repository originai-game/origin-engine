//! Temporal exposure adaptation (`Exposure::Auto` with adapt speeds): the
//! exposure walks towards the metered one at its speeds in EV per second of
//! the scene's ticks, easing in over its last stops, so the same ticks give
//! the same frames in two runs and after a renderer state restore, and it
//! settles on the metered exposure.

use glam::{Mat4, Vec2, Vec3};
use og_render::{
    AgxLook, Background, Beam, DepthBands, EffectMaterial, EffectMesh, Exposure, FogOfWar, FxLook,
    LightDesc, MaterialHandle, Outline, OutlinePlace, RenderScene, RenderTarget, Renderer,
    RendererState, RgbaImage, SightPlane, StandardMaterial, Tonemap,
};
use og_tests::contract::exposure::dim_light;
use og_tests::registry;

/// The dusk scene lit `brightness` times, adapting at 10 EV/s up, 20 down
/// (10x faster than default so full convergence takes ~65 ticks instead of 630).
fn scene(brightness: f32) -> RenderScene {
    let mut s = og_tests::contract::exposure::dim_scene();
    // Each frame is the exposure's alone: nothing carries an earlier
    // frame's light into it (GI, reflections; TAA is off in `renderer`).
    s.look.post.gi = None;
    s.look.post.ssr = None;
    dim_light(&mut s, brightness);
    s.frame.camera.exposure = Exposure::Auto {
        compensation: 0.0,
        min_ev: -10.0,
        max_ev: 10.0,
        adapt_speed_up: 10.0,
        adapt_speed_down: 20.0,
    };
    s
}

/// The scene is 16x bright before tick 6, then dim: the view darkens by
/// 4 EV, and the exposure it meters to rises by about 3 (the key falls
/// with the light in the dark: fullscreen.wgsl `metered_key`).
fn brightness_at(tick: u64) -> f32 {
    if tick < 6 { 16.0 } else { 1.0 }
}

/// Renders ticks `from..=to` (60 per second) and reads back the last.
fn run(r: &mut Renderer, s: &mut RenderScene, from: u64, to: u64) -> RgbaImage {
    for tick in from..=to {
        dim_light(s, brightness_at(tick));
        s.frame.tick = tick;
        s.frame.tick_rate = 60.0;
        r.render(s, &RenderTarget::Offscreen).expect("render");
    }
    r.read_offscreen().expect("capture")
}

/// [`run`] with the scene's light left as it is.
fn run_as_is(r: &mut Renderer, s: &mut RenderScene, from: u64, to: u64) -> RgbaImage {
    for tick in from..=to {
        s.frame.tick = tick;
        s.frame.tick_rate = 60.0;
        r.render(s, &RenderTarget::Offscreen).expect("render");
    }
    r.read_offscreen().expect("capture")
}

fn mean_luma(img: &RgbaImage) -> f32 {
    let px = img.pixels.as_chunks::<4>().0;
    px.iter()
        .map(|p| 0.2126 * p[0] as f32 + 0.7152 * p[1] as f32 + 0.0722 * p[2] as f32)
        .sum::<f32>()
        / px.len() as f32
}

/// A renderer whose display frames compare byte for byte with another's:
/// a capture first makes the full variant of every lit pipeline the scene
/// meets (a display frame draws with a leaner one until it has compiled in
/// the background, which may differ in its last bit: og_render's
/// `settle_pipelines`), and leaves the display as if it had not been taken.
fn renderer() -> Renderer {
    let mut r = Renderer::new_blocking(&og_render::RenderDesc {
        width: 160,
        height: 90,
        antialias: og_render::Antialias::Off,
        ..registry::default_desc()
    })
    .expect("renderer");
    r.render_capture(&scene(1.0), &RenderTarget::Offscreen)
        .expect("capture");
    r
}

/// A self-lit effect is as bright in the dark as in the light: auto exposure
/// does not scale it, while the exposure the camera is given does. A weight of
/// 1 makes it the scene's own light, which the dark's exposure raises.
#[test]
#[ignore = "requires GPU"]
fn an_effect_is_alike_by_day_and_at_night_and_follows_the_cameras_exposure() {
    let shown = |look: FxLook, brightness: f32, exposure: Exposure| {
        let mut s = scene(brightness);
        s.frame.camera.exposure = exposure;
        // The brighter land of the day would shine over it.
        s.look.post.bloom = None;
        let mesh = s.add_mesh(og_render::shapes::sphere(24, 16));
        let material = s.add_effect_material(EffectMaterial::default());
        s.effects.effect_meshes.push(EffectMesh {
            id: 1,
            mesh,
            material,
            transform: Mat4::from_translation(Vec3::new(-1.0, 2.4, 6.7)),
            life: 0.0,
            seed: 1,
            color: [0.2, 0.2, 0.2, 1.0],
            look,
            layers: 1,
            hue: 0.0,
            facing: Default::default(),
            layer: None,
            time: None,
            dress: None,
        });
        s.effects.beams.push(Beam {
            start: Vec3::new(0.4, 2.4, 6.7),
            end: Vec3::new(1.6, 2.4, 6.7),
            width: 0.8,
            color: [0.2, 0.2, 0.2, 1.0],
            look,
            ..Default::default()
        });
        let mut r = renderer();
        for tick in 0..8 {
            s.frame.tick = tick;
            s.frame.tick_rate = 60.0;
            r.render(&s, &RenderTarget::Offscreen).expect("render");
        }
        let img = r.read_offscreen().expect("capture");
        [52, 108].map(|x| f32::from(img.pixels[(45 * 160 + x) * 4 + 1]))
    };
    let metered = |compensation| Exposure::Auto {
        compensation,
        min_ev: -20.0,
        max_ev: 20.0,
        adapt_speed_up: 0.0,
        adapt_speed_down: 0.0,
    };
    let lamp = FxLook::Emissive {
        opacity: 1.0,
        exposure_weight: 1.0,
    };
    let day = shown(FxLook::SOLID, 4.0, metered(0.0));
    let night = shown(FxLook::SOLID, 0.004, metered(0.0));
    let dimmed = shown(FxLook::SOLID, 4.0, metered(-2.0));
    let fixed = shown(FxLook::SOLID, 4.0, Exposure::Manual { ev: -2.0 });
    let bare = shown(lamp, 0.004, metered(0.0));
    for (i, body) in ["mesh", "beam"].into_iter().enumerate() {
        let [day, night, dimmed, fixed, bare] = [day, night, dimmed, fixed, bare].map(|v| v[i]);
        let seen = format!(
            "{body}: {day} by day, {night} at night, {dimmed} at -2 EV metered, {fixed} fixed, {bare} as the scene's light"
        );
        assert!((day - night).abs() < 3.0, "{seen}");
        assert!(dimmed < 0.7 * day, "{seen}");
        assert!((dimmed - fixed).abs() < 3.0, "{seen}");
        assert!(bare > night + 40.0, "{seen}");
    }
}

/// An effect's light follows the meter only so far: by day it is a lamp like
/// any other, in the dark it lights the ground and does not burn it white, and
/// a darker night yet makes it no brighter.
#[test]
#[ignore = "requires GPU"]
fn an_effects_light_shows_in_the_dark_and_does_not_burn() {
    let ground = |weight: Option<f32>, brightness: f32| {
        let mut s = scene(brightness);
        s.frame.camera.exposure = Exposure::Auto {
            compensation: 0.0,
            min_ev: -20.0,
            max_ev: 20.0,
            adapt_speed_up: 0.0,
            adapt_speed_down: 0.0,
        };
        // The middle of the picture is the ground under the light.
        s.frame.camera.target = Vec3::new(0.0, 0.0, 4.0);
        if let Some(exposure_weight) = weight {
            s.lighting.lights.push(LightDesc {
                position: Vec3::new(0.0, 1.0, 4.0),
                intensity: 0.1,
                range: 6.0,
                exposure_weight,
                ..Default::default()
            });
        }
        let mut r = renderer();
        for tick in 0..8 {
            s.frame.tick = tick;
            s.frame.tick_rate = 60.0;
            r.render(&s, &RenderTarget::Offscreen).expect("render");
        }
        let img = r.read_offscreen().expect("capture");
        f32::from(img.pixels[(45 * 160 + 80) * 4 + 1])
    };
    let day = [None, Some(0.0), Some(1.0)].map(|w| ground(w, 4.0));
    let night = [None, Some(0.0), Some(1.0)].map(|w| ground(w, 0.004));
    let darker = ground(Some(0.0), 0.0004);
    let seen = format!(
        "without, an effect's, a lamp's: {day:?} by day, {night:?} at night; an effect's {darker} in a darker night"
    );
    assert!((day[1] - day[2]).abs() < 3.0, "{seen}");
    assert!(night[1] > night[0] + 30.0, "{seen}");
    assert!(night[1] < 215.0 && night[2] > 240.0, "{seen}");
    assert!((darker - night[1]).abs() < 12.0, "{seen}");
}

/// A lamp that adds less to a pixel than the scene's cutoff is not drawn there,
/// one that adds more is, and a cutoff of 0 draws every lamp.
#[test]
#[ignore = "requires GPU"]
fn a_lamp_fainter_than_the_cutoff_is_not_drawn() {
    let mut r = renderer();
    let mut ground = |lamp: f32, cutoff: f32| {
        let mut s = scene(4.0);
        s.frame.camera.exposure = Exposure::linear(1.0);
        s.frame.camera.target = Vec3::new(0.0, 0.0, 4.0);
        s.lighting.light_cutoff = cutoff;
        s.lighting.lights.push(LightDesc {
            position: Vec3::new(0.0, 1.0, 4.0),
            intensity: lamp,
            range: 6.0,
            ..Default::default()
        });
        let img = run_as_is(&mut r, &mut s, 1, 4);
        f32::from(img.pixels[(45 * 160 + 80) * 4 + 1])
    };
    let none = ground(0.0, 0.0);
    let (all, cut, bright) = (ground(0.1, 0.0), ground(0.1, 0.1), ground(4.0, 0.1));
    let seen =
        format!("without a lamp {none}, a faint one {all}, cut {cut}, a bright one {bright}");
    assert!(all > none + 3.0, "{seen}");
    assert_eq!(cut, none, "{seen}");
    assert!(bright > all + 10.0, "{seen}");
}

/// The same place is drawn brighter by a clear noon than by a room's lamps,
/// each once the eye has adapted to it, and no brighter still by more light
/// than the sun gives.
#[test]
#[ignore = "requires GPU"]
fn a_noon_is_drawn_brighter_than_a_lit_room() {
    let mut r = renderer();
    let mut settled = |brightness: f32| {
        let mut s = scene(brightness);
        s.frame.camera.exposure = Exposure::Auto {
            compensation: 0.0,
            min_ev: -20.0,
            max_ev: 20.0,
            adapt_speed_up: 0.0,
            adapt_speed_down: 0.0,
        };
        mean_luma(&run_as_is(&mut r, &mut s, 1, 8))
    };
    // The sun here is 0.15 of a unit at 1, a clear noon's 3.5.
    let [room, noon, more] = [0.15, 24.0, 96.0].map(&mut settled);
    let seen = format!("a room's light {room}, a noon's {noon}, four times that {more}");
    assert!(noon > room + 20.0, "{seen}");
    assert!((more - noon).abs() < 4.0, "{seen}");
}

/// A window with a light on by night: the glass throws back too little of the
/// moon beside a lamp to be seen, so a white pane is as deep a colour as a
/// black one. By day it throws back the sun's.
#[test]
#[ignore = "requires GPU"]
fn moonlight_does_not_pale_a_lit_window() {
    let panes = |brightness: f32, light: Vec3| {
        let mut s = scene(brightness);
        s.frame.camera.exposure = Exposure::Auto {
            compensation: 0.0,
            min_ev: -30.0,
            max_ev: 30.0,
            adapt_speed_up: 0.0,
            adapt_speed_down: 0.0,
        };
        s.lighting.light.direction_to_light = Vec3::new(0.0, 0.3, 1.0);
        s.atmosphere.window_light = light;
        let mesh = s.add_mesh(og_render::shapes::plane_xy(0.8, 0.8));
        for (x, color) in [(-1.0, 0.8), (1.0, 0.0)] {
            let glass = s.add_standard_material(StandardMaterial {
                color: Vec3::splat(color),
                opacity: 0.9,
                transparent: 1,
                ..Default::default()
            });
            s.add_instance(mesh, glass, Mat4::from_translation(Vec3::new(x, 2.4, 6.7)));
            s.objects.instances.last_mut().unwrap().fx.lit = 1;
        }
        let mut r = renderer();
        for tick in 0..8 {
            s.frame.tick = tick;
            s.frame.tick_rate = 60.0;
            r.render(&s, &RenderTarget::Offscreen).expect("render");
        }
        let img = r.read_offscreen().expect("capture");
        [52, 108].map(|x| f32::from(img.pixels[(45 * 160 + x) * 4 + 2]))
    };
    let amber = Vec3::new(1.4, 0.7, 0.2);
    let night = panes(1e-5, amber);
    let unlit = panes(1e-5, Vec3::ZERO);
    let day = panes(4.0, amber);
    let seen = format!(
        "blue of the white pane and the black one: {night:?} lit at night, {unlit:?} dark, {day:?} by day"
    );
    assert!((night[0] - night[1]).abs() < 8.0, "{seen}");
    assert!(unlit[0] > unlit[1] + 40.0, "{seen}");
    assert!(day[0] > day[1] + 40.0, "{seen}");
}

/// A capture shows an effect's light as play has settled on it, and the same
/// each time: what the effect is scaled by and what the meter makes of it
/// depend on each other, so a capture's frames meter until they agree.
#[test]
#[ignore = "requires GPU"]
fn a_capture_of_an_effect_is_what_play_settles_on() {
    let mut s = scene(0.004);
    s.lighting.lights.push(LightDesc {
        position: Vec3::new(0.0, 1.5, 4.0),
        intensity: 1.0,
        range: 9.0,
        exposure_weight: 0.0,
        ..Default::default()
    });
    let mut r = Renderer::new_blocking(&og_render::RenderDesc {
        width: 160,
        height: 90,
        antialias: og_render::Antialias::Taa,
        ..registry::default_desc()
    })
    .expect("renderer");
    let captured = |r: &mut Renderer, s: &RenderScene| {
        r.render_capture(s, &RenderTarget::Offscreen)
            .expect("capture");
        mean_luma(&r.read_offscreen().expect("the capture"))
    };
    s.frame.tick = 1;
    let first = captured(&mut r, &s);
    let played = mean_luma(&run_as_is(&mut r, &mut s, 2, 200));
    let after = captured(&mut r, &s);
    let seen = format!("captured {first}, played {played}, captured again {after}");
    assert!((first - after).abs() < 0.5, "{seen}");
    assert!((played / after - 1.0).abs() < 0.04, "{seen}");
}

/// Ink is drawn, not lit: an outline, inside a silhouette or round it, is the
/// same by day and in the dark, and follows the camera's own exposure.
#[test]
#[ignore = "requires GPU"]
fn an_outline_is_alike_by_day_and_at_night() {
    for place in [OutlinePlace::Inside, OutlinePlace::Outside] {
        let line = |brightness: f32, compensation: f32| {
            let mut s = scene(brightness);
            // The line's own light alone: none spread from what is round it.
            s.look.post.bloom = None;
            s.look.stylise.material.outline_color = [0.0, 0.1, 0.0];
            // Thin: lines that fill much of the picture set its exposure.
            s.look.stylise.material.outline_width = 2.0;
            s.look.stylise.material.outline_place = place;
            s.frame.camera.exposure = Exposure::Auto {
                compensation,
                min_ev: -20.0,
                max_ev: 20.0,
                adapt_speed_up: 0.0,
                adapt_speed_down: 0.0,
            };
            let img = run_as_is(&mut renderer(), &mut s, 0, 7);
            // The commonest green: the pixels the line covers whole, not
            // those it shares with what lies behind.
            let mut greens = [0u32; 256];
            for p in img.pixels.as_chunks::<4>().0 {
                if p[1] > p[0].max(p[2]).saturating_add(15) {
                    greens[usize::from(p[1])] += 1;
                }
            }
            (0..256).max_by_key(|&g| greens[g]).expect("a green") as f32
        };
        let (day, night, dimmed) = (line(4.0, 0.0), line(0.004, 0.0), line(4.0, -2.0));
        let seen = format!("{place:?}: {day} by day, {night} at night, {dimmed} at -2 EV");
        // The dark takes a little of any colour (post.wgsl `night_vision`).
        assert!(day > 40.0 && (day - night).abs() < 6.0, "{seen}");
        assert!(dimmed < 0.7 * day, "{seen}");
    }
}

/// Depth bands and a fog of war are drawn over the scene, not lit: their
/// colours are the same by day and in the dark, and the ground a team sees is
/// exposed as it is without them, however bright the colour that covers the rest.
#[test]
#[ignore = "requires GPU"]
fn what_covers_the_scene_is_alike_by_day_and_at_night_and_is_not_metered() {
    // Greys: the dark takes a little of any other colour (post.wgsl
    // `night_vision`).
    const DIM: [f32; 3] = [0.1; 3];
    const BRIGHT: [f32; 3] = [1.5; 3];
    let shot = |brightness: f32, cover: &str, color: [f32; 3]| {
        let mut s = scene(brightness);
        s.look.post.bloom = None;
        match cover {
            // The left half of the ground unseen.
            "fog" => {
                s.look.fog_of_war = Some(FogOfWar {
                    min: Vec2::splat(-20.0),
                    cell: 1.0,
                    columns: 40,
                    rows: 40,
                    levels: (0..1600).map(|i| if i % 40 < 20 { 0 } else { 2 }).collect(),
                    plane: SightPlane::Ground,
                    color: Vec3::from(color),
                    explored: 0.35,
                });
            }
            "bands" => {
                s.look.stylise.depth_bands = Some(DepthBands {
                    count: 2,
                    fit: false,
                    near: 0.0,
                    far: 200.0,
                    near_color: color,
                    far_color: color,
                    flatten: 1.0,
                });
            }
            _ => {}
        }
        s.frame.camera.exposure = Exposure::Auto {
            compensation: 0.0,
            min_ev: -20.0,
            max_ev: 20.0,
            adapt_speed_up: 0.0,
            adapt_speed_down: 0.0,
        };
        run_as_is(&mut renderer(), &mut s, 0, 20)
    };
    // The mean of a patch of the ground, left (covered) or right (seen).
    let patch = |img: &RgbaImage, x: std::ops::Range<usize>| {
        let px = img.pixels.as_chunks::<4>().0;
        let mut sum = 0.0;
        for y in 76..86 {
            for x in x.clone() {
                sum += f32::from(px[y * 160 + x][1]);
            }
        }
        sum / (10 * x.len()) as f32
    };
    let (left, right) = (10..30, 130..150);
    for cover in ["fog", "bands"] {
        let (day, night) = (shot(4.0, cover, DIM), shot(0.004, cover, DIM));
        let (day, night) = (patch(&day, left.clone()), patch(&night, left.clone()));
        assert!(
            day > 40.0 && (day - night).abs() < 4.0,
            "{cover}: {day} by day, {night} at night"
        );
    }
    let (open, fogged) = (shot(0.004, "nothing", BRIGHT), shot(0.004, "fog", BRIGHT));
    let (open, fogged) = (patch(&open, right.clone()), patch(&fogged, right));
    assert!(
        open > 10.0 && (open - fogged).abs() < 3.0,
        "the seen ground: {open} without a fog, {fogged} with one"
    );
}

/// An outline is drawn in the very colour it was given, whoever gives it (the
/// style, a material of its own, the scene) and wherever its line lies: a dark
/// ink keeps its hue, and no two inks run into one.
#[test]
#[ignore = "requires GPU"]
fn an_outline_keeps_the_colour_it_was_given() {
    // #141028, and an ink a step of 8 bits from it, in linear light.
    let srgb = |hex: [u8; 3]| {
        hex.map(|v| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        })
    };
    let (ink, near) = ([20u8, 16, 40], [20u8, 17, 44]);
    for place in [OutlinePlace::Inside, OutlinePlace::Outside] {
        for by in ["style", "materials", "scene"] {
            let mut s = scene(4.0);
            s.look.post.bloom = None;
            s.look.post.tonemap = Tonemap::None;
            s.look.post.vignette = None;
            s.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
            s.look.stylise.material.outline_place = place;
            let mut inks = vec![ink];
            match by {
                "style" => {
                    s.look.stylise.material.outline_color = srgb(ink);
                    s.look.stylise.material.outline_width = 4.0;
                }
                "materials" => {
                    // The ground is material 0, the spheres' 1 and the blocks' 2.
                    inks.push(near);
                    for (i, c) in [(1, ink), (2, near)] {
                        let m = StandardMaterial {
                            outlineColor: Vec3::from(srgb(c)),
                            outlineWidth: 4.0,
                            ..Default::default()
                        };
                        assert!(s.set_standard_material(MaterialHandle::from_index(i), m));
                    }
                }
                _ => {
                    let [r, g, b] = srgb(ink);
                    s.look.post.outline = Some(Outline {
                        color: [r, g, b, 1.0],
                        width: 4.0,
                        ..Default::default()
                    });
                }
            }
            let img = run_as_is(&mut renderer(), &mut s, 0, 2);
            for ink in inks {
                let n = img
                    .pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[..3] == ink)
                    .count();
                assert!(n > 40, "{place:?} by the {by}: {n} pixels of {ink:?}");
            }
        }
    }
}

/// A game may set AgX's contrast without exposing its frames again: middle
/// grey keeps its brightness while what lies either side moves apart, and
/// saturation leaves every grey alone.
#[test]
#[ignore = "requires GPU"]
fn agx_contrast_turns_round_middle_grey() {
    let mut r = renderer();
    // Nothing but the background, exposed at 0 EV.
    let mut s = scene(1.0);
    s.flat();
    s.look.post.tonemap = Tonemap::Agx;
    s.frame.camera.target = s.frame.camera.position + Vec3::new(0.0, 10.0, 1.0);
    let mut shown = |colour: Vec3, contrast: f32, saturation: f32| {
        s.look.post.agx = AgxLook {
            contrast,
            saturation,
        };
        s.lighting.environment.background = Background::Color(colour);
        r.render_capture(&s, &RenderTarget::Offscreen)
            .expect("capture");
        let img = r.read_offscreen().expect("the frame");
        let at = (img.height / 2 * img.width + img.width / 2) as usize * 4;
        [0, 1, 2].map(|c| i32::from(img.pixels[at + c]))
    };
    // 0.1252 in linear light is 99 of 255 in sRGB.
    for contrast in [0.5, 1.0, 1.35, 2.0] {
        for saturation in [0.0, 1.0, 2.0] {
            let grey = shown(Vec3::splat(0.18), contrast, saturation);
            assert!(
                grey.iter().all(|c| (c - 99).abs() <= 2),
                "middle grey at {contrast}, {saturation}: {grey:?}"
            );
        }
    }
    let mut range = |contrast| {
        shown(Vec3::splat(0.72), contrast, 1.0)[1] - shown(Vec3::splat(0.045), contrast, 1.0)[1]
    };
    let (soft, hard) = (range(0.8), range(1.6));
    assert!(hard > soft + 20, "two stops either side: {soft}, {hard}");
    let red = Vec3::new(0.3, 0.1, 0.08);
    let chroma = |c: [i32; 3]| c.iter().max().unwrap() - c.iter().min().unwrap();
    let [none, some, more] = [0.0, 1.0, 1.4].map(|s| chroma(shown(red, 1.15, s)));
    assert!(
        none <= 2 && none < some && some < more,
        "{none} {some} {more}"
    );
}

#[test]
#[ignore = "requires GPU"]
fn a_dark_room_reads_within_half_a_second_without_brightening_the_return() {
    let mut r = renderer();
    let mut s = scene(16.0);
    s.frame.camera.exposure = Exposure::default();
    let outside = mean_luma(&run(&mut r, &mut s, 1, 5));
    let inside = mean_luma(&run(&mut r, &mut s, 6, 35));
    dim_light(&mut s, 16.0);
    let back = mean_luma(&run_as_is(&mut r, &mut s, 36, 65));
    r.restore_state(RendererState::default());
    let settled = mean_luma(&run(&mut r, &mut s, 6, 6));
    assert!(inside > 0.6 * settled, "inside {inside}, settled {settled}");
    assert!(back < 1.1 * outside, "back {back}, outside {outside}");
}

/// A sudden light dazzles at once and fades, or shows at once as it will
/// settle: the picture never grows brighter while the eye adapts to it.
#[test]
#[ignore = "requires GPU"]
fn a_sudden_light_never_brightens_as_the_eye_adapts_to_it() {
    // Out of the night, and out of a lit hall.
    for (dark, light) in [(1.0e-4, 256.0), (16.0, 1024.0)] {
        let mut r = renderer();
        let mut s = scene(dark);
        s.frame.camera.exposure = Exposure::default();
        run_as_is(&mut r, &mut s, 1, 5);
        dim_light(&mut s, light);
        let shown: Vec<f32> = (6..=480)
            .map(|tick| mean_luma(&run_as_is(&mut r, &mut s, tick, tick)))
            .collect();
        let (first, settled) = (shown[0], shown[shown.len() - 1]);
        let most = shown.iter().copied().fold(0.0, f32::max);
        assert!(
            most < 1.02 * first.max(settled),
            "{dark} to {light}: first {first}, most {most}, settled {settled}"
        );
        assert!(dark < 1.0 || first > 1.2 * settled, "no glare: {first}");
    }
}

/// A clock set from the day to the night is a cut in time: the night shows at
/// once as it does where no day came before it, and its first frame is a camera
/// cut's, which the day's picture lights none of. To one that runs there,
/// however fast, the eye still adapts.
#[test]
#[ignore = "requires GPU"]
fn a_night_the_clock_is_set_to_shows_as_it_does_alone() {
    let mut s = scene(1.0);
    s.frame.camera.exposure = Exposure::default();
    s.lighting.environment.background = Background::Procedural;
    s.lighting.environment.intensity = 1.0;
    s.look.post.gi = Some(Default::default());
    s.look.post.ssr = Some(Default::default());
    let set = |s: &mut RenderScene, hour: f32, light: f32| {
        let sun = og_render::sun_at_hour(hour, 0.3, 0.0);
        s.lighting.environment.sky.sun_direction = sun;
        s.lighting.light.direction_to_light = sun * sun.y.signum();
        s.lighting.light.intensity = light;
    };
    // The day, then the first frame of the night.
    let fall = |s: &mut RenderScene, cut: bool| {
        let mut r = Renderer::new_blocking(&og_render::RenderDesc {
            width: 160,
            height: 90,
            antialias: og_render::Antialias::Taa,
            ..registry::default_desc()
        })
        .expect("renderer");
        set(s, 10.0, 3.0);
        r.render_capture(s, &RenderTarget::Offscreen)
            .expect("capture");
        let day = run_as_is(&mut r, s, 1, 15);
        set(s, 22.0, 3.0e-6);
        s.frame.camera_cut = cut;
        let night = run_as_is(&mut r, s, 16, 16);
        s.frame.camera_cut = false;
        (r, mean_luma(&day), night)
    };
    let (_, _, cut) = fall(&mut s, true);
    let (mut r, day, first) = fall(&mut s, false);
    let lit = (first.pixels.as_chunks::<4>().0.iter())
        .zip(cut.pixels.as_chunks::<4>().0)
        .filter(|(a, b)| a[1].abs_diff(b[1]) > 8)
        .count();
    let night = mean_luma(&run_as_is(&mut r, &mut s, 17, 30));
    r.restore_state(RendererState::default());
    let alone = mean_luma(&run_as_is(&mut r, &mut s, 31, 45));
    assert!(
        alone > 4.0 && alone < 0.8 * day,
        "{day} by day, {alone} alone"
    );
    assert!(
        (night / alone - 1.0).abs() < 0.05,
        "{night} after the day, {alone} alone"
    );
    assert!(lit < 30, "{lit} pixels are not a camera cut's");
    // Five hours in two seconds.
    r.restore_state(RendererState::default());
    set(&mut s, 17.0, 3.0);
    run_as_is(&mut r, &mut s, 46, 60);
    for tick in 61..=180 {
        set(&mut s, 17.0 + (tick - 60) as f32 / 24.0, 3.0e-6);
        run_as_is(&mut r, &mut s, tick, tick);
    }
    let dusk = mean_luma(&run_as_is(&mut r, &mut s, 181, 195));
    assert!(dusk < 0.8 * alone, "{dusk} after a dusk, {alone} alone");
}

#[test]
#[ignore = "requires GPU"]
fn adaptation_converges_identically_and_survives_a_restore() {
    // Instant metering of the dim scene: where the adaptation must land.
    let mut instant = scene(1.0);
    instant.frame.camera.exposure = Exposure::Auto {
        compensation: 0.0,
        min_ev: -10.0,
        max_ev: 10.0,
        adapt_speed_up: 0.0,
        adapt_speed_down: 0.0,
    };
    let (mut a, mut b) = (renderer(), renderer());
    let settled = mean_luma(&run(&mut a, &mut instant, 6, 6));
    a.restore_state(RendererState::default());

    // Two runs of the same ticks draw the same frames.
    let (mut sa, mut sb) = (scene(16.0), scene(16.0));
    let bright_a = run(&mut a, &mut sa, 0, 5);
    let bright_b = run(&mut b, &mut sb, 0, 5);
    assert_eq!(
        bright_a.pixels, bright_b.pixels,
        "tick 5 differs between runs"
    );
    let just_a = run(&mut a, &mut sa, 6, 7);
    let just_b = run(&mut b, &mut sb, 6, 7);
    assert_eq!(just_a.pixels, just_b.pixels, "tick 7 differs between runs");
    let saved = a.save_state();
    assert_ne!(saved, RendererState::default(), "a save is named");
    let mid_a = run(&mut a, &mut sa, 8, 16);
    let mid_b = run(&mut b, &mut sb, 8, 16);
    assert_eq!(mid_a.pixels, mid_b.pixels, "tick 16 differs between runs");

    // Just after the view darkened the exposure still suits the bright
    // scene: the frame is far darker than metered; it brightens over time.
    let (just, mid) = (mean_luma(&just_a), mean_luma(&mid_a));
    println!("mean luma: instant {settled:.1}, tick 7 {just:.1}, tick 16 {mid:.1}");
    assert!(
        just < settled * 0.5,
        "tick 7: {just:.1} against {settled:.1}"
    );
    assert!(
        mid > just * 1.5 && mid < settled * 0.95,
        "tick 16: {mid:.1} against just {just:.1}, settled {settled:.1}"
    );

    // About 3 EV at 10 EV/s, eased in: settled within ~1 s (70 ticks).
    let late_a = run(&mut a, &mut sa, 17, 70);
    let late_b = run(&mut b, &mut sb, 17, 70);
    assert_eq!(late_a.pixels, late_b.pixels, "tick 70 differs between runs");
    let late = mean_luma(&late_a);
    assert!(
        (late / settled - 1.0).abs() < 0.02,
        "settled at {late:.2} against the metered {settled:.2}"
    );

    // Restored to tick 7, the same ticks draw the same frames again.
    a.restore_state(saved);
    let again = run(&mut a, &mut sa, 8, 16);
    assert_eq!(
        again.pixels, mid_a.pixels,
        "tick 16 after the restore differs"
    );

    // A state no longer kept starts afresh at the metered exposure.
    a.restore_state(RendererState::default());
    let fresh = mean_luma(&run(&mut a, &mut sa, 10, 10));
    assert!(
        (fresh / settled - 1.0).abs() < 0.02,
        "a fresh start meters at once: {fresh:.2} against {settled:.2}"
    );
}

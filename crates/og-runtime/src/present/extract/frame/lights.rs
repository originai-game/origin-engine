//! The frame's lights.

use super::*;

/// The lights and their cookies.
pub(super) fn lights(world: &World, rs: &mut RenderState, h: &mut Hierarchy) {
    let scene = &mut rs.scene;
    // Lights: the key light (crate::present::key_light: the brightest of
    // the directional lights and og.DayNight's sun and moon, two handing
    // over), then point and spot lights in
    // entity order (deterministic); og-render culls them to the view and
    // keeps at most MAX_LIGHTS.
    let forward = |m: Mat4| {
        m.transform_vector3(og_core::facing::CAMERA_FORWARD)
            .normalize_or_zero()
    };
    let layouts = &rs.draw;
    // The environment's sky is the default one each frame until the key
    // light (the sky's sun) sets it: kept from the last frame, a sky turned
    // off went on lighting the scene and filling its background.
    scene.lighting.environment.sky = og_render::ProceduralSky::default();
    let stage = crate::present::key_light::Layouts {
        directional: layouts.directional.as_ref(),
        day_night: layouts.atmo.day_night(),
        sky: layouts.atmo.sky(),
        season: layouts.atmo.season(),
    };
    // The world draws its sky (RenderSettings.sky, no environment map drawn
    // in its place; both extracted before the lights): the key light is
    // its sun.
    let sky = scene.lighting.background() == og_render::Background::Procedural;
    // Without a key the renderer's default sun, drawn afresh each frame (the
    // cover dims it once).
    scene.lighting.light = og_render::DirectionalLight::default();
    if let Some(key) = crate::present::key_light::key(
        world,
        stage,
        &mut |e| h.world_of(e),
        og_render::DirectionalLight::default(),
        &rs.baked,
        sky,
    ) {
        scene.lighting.light = key.light;
        if let Some(sun) = key.sky {
            scene.lighting.environment.sky = og_render::ProceduralSky {
                sun_direction: sun.direction,
                sun_light: sun.light,
                sky: og_render::Sky {
                    sun_size: sun.size,
                    ..sun.sky
                },
            };
        }
        // One directional light is drawn: the log names the lights
        // whose light is lost (a development build's warning).
        #[cfg(not(feature = "publish"))]
        if !key.left_out.is_empty() {
            let names: Vec<String> = key
                .left_out
                .iter()
                .map(|&e| Entity::from_bits(e).to_string())
                .collect();
            rs.notes.push(format!(
                "og.DirectionalLight: one of the scene's {} directional lights is drawn, the brightest (two within 1.5x of each other blend as they hand over), so the light of {} is not; fade the others out while one shines, or light with og.PointLight, og.SpotLight or og.RectLight",
                key.lights,
                names.join(", "),
            ));
        }
    }
    // Each light with its cookie (PointLight.cookie, SpotLight.cookie).
    let textures = &rs.textures;
    let cookie = |h: u64| super::assets::index_of(h as f64).and_then(|i| textures.get(i).copied());
    // Each with its cookie; a static light whose light its scene's drawn
    // bake holds is left out (LightMobility).
    let baked = &rs.baked;
    let mobility_of = |s: Option<std::borrow::Cow<'_, str>>| {
        let m = s
            .and_then(|name| crate::host::wire::LightMobility::parse(&name).ok())
            .unwrap_or(crate::host::wire::LightMobility::Stationary);
        crate::present::baked::mobility(m)
    };
    let mut locals: Vec<(u64, og_render::LightDesc, Option<og_render::TextureHandle>)> = Vec::new();
    let eye = scene.frame.camera.position;
    if let Some(pl) = &layouts.point {
        let slot = |key| FieldSlot::of(pl, key);
        let (color, intensity, distance, radius) = (
            slot("color"),
            slot("intensity"),
            slot("distance"),
            slot("radius"),
        );
        let (draw_distance, night_only) = (slot("drawDistance"), slot("nightOnly"));
        // How far those of the night are on: asked where the scene has one.
        let mut night = None;
        let (cast_shadow, cookie_slot, mob) =
            (slot("castShadow"), slot("cookie"), slot("mobility"));
        for (e, v) in column_rows(world, pl).iter() {
            if baked.baked_light(e) {
                continue;
            }
            let on = if v.flag(&night_only).unwrap_or(false) {
                let [dusk, dark] = og_ai::windows::DUSK;
                *night.get_or_insert_with(|| {
                    let sun = crate::present::windows::sun(world, layouts, baked, h);
                    ((dusk - sun) / (dusk - dark)).clamp(0.0, 1.0)
                })
            } else {
                1.0
            };
            if on == 0.0 {
                continue;
            }
            let m = h.world_of(e);
            let shown = match v.num(&draw_distance).map_or(0.0, |x| x as f32) {
                far if far > 0.0 => {
                    let away = m.transform_point3(Vec3::ZERO).distance(eye);
                    ((far - away) / (0.2 * far)).clamp(0.0, 1.0)
                }
                _ => 1.0,
            };
            if shown == 0.0 {
                continue;
            }
            let rgb = Vec3::new(
                v.lane(&color, "r").map_or(1.0, |x| x as f32),
                v.lane(&color, "g").map_or(1.0, |x| x as f32),
                v.lane(&color, "b").map_or(1.0, |x| x as f32),
            );
            let c = cookie(v.uint(&cookie_slot).unwrap_or(0));
            locals.push((
                e,
                og_render::LightDesc {
                    kind: og_render::LightKind::Point,
                    position: m.transform_point3(Vec3::ZERO),
                    color: rgb,
                    intensity: on * shown * v.num(&intensity).map_or(10.0, |x| x as f32),
                    range: v.num(&distance).map_or(10.0, |x| x as f32),
                    radius: v.num(&radius).map_or(0.0, |x| x as f32),
                    cast_shadows: v.flag(&cast_shadow).unwrap_or(false),
                    sheltered: false,
                    exposure_weight: 1.0,
                    mobility: mobility_of(v.text(&mob)),
                },
                c,
            ));
        }
    }
    if let Some(sl) = &layouts.spot {
        let slot = |key| FieldSlot::of(sl, key);
        let (color, intensity, distance, radius) = (
            slot("color"),
            slot("intensity"),
            slot("distance"),
            slot("radius"),
        );
        let (angle, penumbra, cast_shadow, cookie_slot, mob) = (
            slot("angle"),
            slot("penumbra"),
            slot("castShadow"),
            slot("cookie"),
            slot("mobility"),
        );
        for (e, v) in column_rows(world, sl).iter() {
            if baked.baked_light(e) {
                continue;
            }
            let m = h.world_of(e);
            let rgb = Vec3::new(
                v.lane(&color, "r").map_or(1.0, |x| x as f32),
                v.lane(&color, "g").map_or(1.0, |x| x as f32),
                v.lane(&color, "b").map_or(1.0, |x| x as f32),
            );
            let c = cookie(v.uint(&cookie_slot).unwrap_or(0));
            locals.push((
                e,
                og_render::LightDesc {
                    kind: og_render::LightKind::Spot {
                        direction: forward(m),
                        angle_degrees: v
                            .num(&angle)
                            .map_or(std::f32::consts::FRAC_PI_6, |x| x as f32)
                            .to_degrees(),
                        penumbra: v.num(&penumbra).map_or(0.0, |x| x as f32),
                    },
                    position: m.transform_point3(Vec3::ZERO),
                    color: rgb,
                    intensity: v.num(&intensity).map_or(10.0, |x| x as f32),
                    range: v.num(&distance).map_or(10.0, |x| x as f32),
                    radius: v.num(&radius).map_or(0.0, |x| x as f32),
                    cast_shadows: v.flag(&cast_shadow).unwrap_or(false),
                    sheltered: false,
                    exposure_weight: 1.0,
                    mobility: mobility_of(v.text(&mob)),
                },
                c,
            ));
        }
    }
    if let Some(rl) = &layouts.rect {
        let slot = |key| FieldSlot::of(rl, key);
        let (color, intensity, width, height) = (
            slot("color"),
            slot("intensity"),
            slot("width"),
            slot("height"),
        );
        let (two_sided, cast_shadow, mob) =
            (slot("twoSided"), slot("castShadow"), slot("mobility"));
        for (e, v) in column_rows(world, rl).iter() {
            if baked.baked_light(e) {
                continue;
            }
            let m = h.world_of(e);
            let rgb = Vec3::new(
                v.lane(&color, "r").map_or(1.0, |x| x as f32),
                v.lane(&color, "g").map_or(1.0, |x| x as f32),
                v.lane(&color, "b").map_or(1.0, |x| x as f32),
            );
            let light = og_render::LightDesc::rect(
                m.transform_point3(Vec3::ZERO),
                m.transform_vector3(Vec3::X)
                    * v.num(&width).map_or(10.0, |x| x as f32).max(0.0)
                    * 0.5,
                m.transform_vector3(Vec3::Y)
                    * v.num(&height).map_or(10.0, |x| x as f32).max(0.0)
                    * 0.5,
                v.flag(&two_sided).unwrap_or(false),
                rgb,
                v.num(&intensity).map_or(1.0, |x| x as f32),
                v.flag(&cast_shadow).unwrap_or(false),
                mobility_of(v.text(&mob)),
            );
            locals.push((e, light, None));
        }
    }
    // A light a cell spawned shines up with its fade (`crate::present::reveal`).
    for (e, light, ..) in &mut locals {
        light.intensity *= rs.reveal.light(*e);
    }
    og_core::sort::sort_by_key(&mut locals, |(e, ..)| Entity::from_bits(*e).index());
    scene.lighting.light_cookies = locals
        .iter()
        .enumerate()
        .filter_map(|(i, (_, _, c))| c.map(|texture| og_render::LightCookie { light: i, texture }))
        .collect();
    scene.lighting.lights = locals.iter().map(|(_, l, ..)| *l).collect();
    // Cookies past RenderCapabilities.maxLightCookies layers are not drawn:
    // the log says which lights shine without theirs.
    let cookies = og_render::cookie_layers(scene);
    if !cookies.left_out.is_empty() {
        let lights: Vec<String> = cookies
            .left_out
            .iter()
            .map(|&i| Entity::from_bits(locals[i].0).to_string())
            .collect();
        rs.notes.push(format!(
            "light cookies: the frame's cookies take {} layers, past RenderCapabilities.maxLightCookies ({}; a SpotLight.cookie takes 1, a PointLight.cookie 6, a texture shared by lights of one kind once); {}: {}",
            cookies.asked,
            og_render::MAX_COOKIE_LAYERS,
            if lights.len() == 1 {
                "this light shines without its cookie"
            } else {
                "these lights shine without theirs"
            },
            lights.join(", ")
        ));
    }
}

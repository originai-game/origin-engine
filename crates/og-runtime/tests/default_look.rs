//! The frame a game gets when it sets nothing is og-render's default frame,
//! so a test frame drawn with og-render's defaults is the frame a game
//! draws. A 3D project's RenderSettings, PostEffects and GlobalIllumination
//! at their IDL defaults (and the profile's initial settings) extract to
//! `RenderScene::default()`'s post stack, camera exposure, environment
//! light, background and quality, and its RenderOptions' antialiasing to
//! `RenderDesc::default()`'s; a 2D project's to `RenderScene::flat` over
//! them and `Antialias::FLAT`. The clouds and the wind alone are the game's:
//! og-render draws none a scene does not give it.
//!
//! Ways this could fail: an IDL default literal, or a profile's initial
//! settings, changed without og-render's default (or the reverse); an
//! extraction fallback for a missing resource that is not the record's
//! default.

use og_render::{RenderDesc, RenderScene};
use og_runtime::{
    Dispatch, Fetch, Hooks, RenderBackend, og_engine_create, og_engine_frame,
    og_engine_write_resource, og_game_game, og_host_begin_bundle, og_load_gltf,
    og_render_box_geometry, og_render_standard_material, og_terrain_create, og_world_insert,
    og_world_spawn, render_desc, set_hooks, set_render_backend,
};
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

/// The clouds of a world that names none ([`Look::clouds`]).
const FAIR: Option<(f32, f32)> = Some((0.4, 0.0));

/// The wind of a world that names none ([`Look::wind`]).
const BREEZE: Option<f32> = Some(3.0);

/// What of a drawn scene the defaults decide.
#[derive(Clone, Debug, PartialEq)]
struct Look {
    post: og_render::PostEffects,
    exposure: og_render::Exposure,
    environment_intensity: f32,
    background: og_render::Background,
    quality: og_render::RenderQuality,
    /// Whether each mesh casts shadows, in the order they were spawned.
    casts: Vec<bool>,
    /// The low clouds' cover and how dark their shadows fall.
    clouds: Option<(f32, f32)>,
    /// Whether the weather lies on its surfaces (og.WeatherState).
    lies: bool,
    /// How fast the wind its vegetation sways in blows.
    wind: Option<f32>,
    /// Whether each sea has a floor its waves shoal over.
    floors: Vec<bool>,
    /// How far each instance's model takes the wind.
    sways: Vec<f32>,
    /// How strong each lamp shines.
    lamps: Vec<f32>,
}

impl Look {
    fn of(scene: &RenderScene) -> Look {
        Look {
            post: scene.look.post,
            exposure: scene.frame.camera.exposure,
            environment_intensity: scene.lighting.environment.intensity,
            // As drawn: og-runtime names the default sky's per-pixel
            // drawing (Background::Procedural) where og-render's default
            // (Background::Sky) resolves to it.
            background: scene.lighting.background(),
            quality: scene.frame.quality,
            casts: (scene.objects.instances.iter())
                .map(|i| i.cast_shadows)
                .collect(),
            clouds: (scene.atmosphere.clouds).map(|c| (c.low.coverage, c.shadows)),
            lies: scene.atmosphere.surface_weather.is_some(),
            wind: scene.atmosphere.wind.map(|w| w.speed),
            floors: (scene.world.water.iter())
                .filter_map(|w| match &w.form {
                    og_render::WaterForm::Sea(sea) => Some(sea.shore.is_some()),
                    _ => None,
                })
                .collect(),
            sways: scene.objects.instances.iter().map(|i| i.sway).collect(),
            lamps: (scene.lighting.lights.iter())
                .filter(|l| l.kind == og_render::LightKind::Point)
                .map(|l| l.intensity)
                .collect(),
        }
    }
}

/// A renderer that keeps the look of the last scene it was handed.
struct Recorder(Rc<RefCell<Option<Look>>>);

impl RenderBackend for Recorder {
    fn tier(&self) -> String {
        "vulkan".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        *self.0.borrow_mut() = Some(Look::of(scene));
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<og_render::RgbaImage> {
        None
    }
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&og_runtime::wire::WireValue::from(v))
}

/// The look an engine created with `options` draws on its second frame,
/// and the renderer description it asks for.
fn drawn(options: Value) -> (Look, RenderDesc) {
    drawn_with(options, None)
}

/// [`drawn`] by a game that writes `resource`'s fields first.
fn drawn_with(options: Value, resource: Option<(&str, Value)>) -> (Look, RenderDesc) {
    drawn_after(options, |engine| {
        if let Some((name, fields)) = resource {
            og_engine_write_resource(engine, name.into(), &wire(fields)).unwrap();
        }
    })
}

/// [`drawn`] by a game that starts with `start`, as a host defers it.
fn drawn_after(options: Value, start: impl FnOnce(u32)) -> (Look, RenderDesc) {
    drawn_from(NoAssets, options, start, |_| true)
}

/// [`drawn_after`] with the files `assets` reads, once a frame is as `shown`
/// asks: a model is decoded by threads every engine of the process shares, in
/// their own time on a busy machine.
fn drawn_from(
    assets: impl Hooks + 'static,
    options: Value,
    start: impl FnOnce(u32),
    shown: impl Fn(&Look) -> bool,
) -> (Look, RenderDesc) {
    set_hooks(Rc::new(assets));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
    let engine = og_engine_create(game, &wire(options)).unwrap();
    start(engine);
    let look = Rc::new(RefCell::new(None));
    set_render_backend(engine, Some(Box::new(Recorder(look.clone())))).unwrap();
    for frame in 0..60_000 {
        if frame >= 2 {
            if look.borrow().as_ref().is_some_and(&shown) {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let answer = og_engine_frame(engine, 1000.0 / 60.0);
        assert!(answer.ok, "{answer:?}");
    }
    let look = look.borrow().clone().expect("a frame was drawn");
    (look, render_desc(engine, RenderDesc::default()))
}

#[test]
fn a_game_that_sets_nothing_draws_og_renders_default_frame() {
    let (look, desc) = drawn(json!({}));
    let mut expected = Look::of(&RenderScene::default());
    expected.clouds = FAIR;
    expected.wind = BREEZE;
    assert_eq!(look, expected);
    assert_eq!(desc.antialias, RenderDesc::default().antialias);
}

#[test]
fn a_2d_game_that_sets_nothing_draws_the_flat_frame() {
    let (look, desc) = drawn(json!({ "project": { "profile": "2d" } }));
    let mut flat = RenderScene::default();
    flat.flat();
    assert_eq!(look, Look::of(&flat));
    assert_eq!(desc.antialias, og_render::Antialias::FLAT);
}

#[test]
fn a_game_that_only_sets_the_bounce_s_strength_keeps_it_on_in_3d_and_off_in_2d() {
    let stronger = || Some(("og.GlobalIllumination", json!({ "intensity": 1.5 })));
    let (look, _) = drawn_with(json!({}), stronger());
    assert_eq!(look.post.gi.map(|gi| gi.intensity), Some(1.5));
    let (look, _) = drawn_with(json!({ "project": { "profile": "2d" } }), stronger());
    assert_eq!(look.post.gi, None);
}

#[test]
fn rain_wets_the_lens_of_a_lifelike_3d_frame_alone() {
    let lens = |options, resource| drawn_with(options, resource).0.post.lens_rain;
    assert_eq!(
        lens(json!({}), None),
        Some(og_render::LensRain { amount: 1.0 })
    );
    let off = json!({ "enabled": false });
    assert_eq!(lens(json!({}), Some(("og.LensRain", off))), None);
    let toon = json!({ "toon": true });
    assert_eq!(lens(json!({}), Some(("og.MaterialStyle", toon))), None);
    let flat = json!({ "project": { "profile": "2d" } });
    assert_eq!(lens(flat, None), None);
}

#[test]
fn a_drawn_sky_has_fair_clouds_by_day_until_a_game_names_them() {
    let clouds = |options, writes: &[(&str, Value)]| {
        let (look, _) = drawn_after(options, |engine| {
            for (name, fields) in writes {
                og_engine_write_resource(engine, (*name).into(), &wire(fields.clone())).unwrap();
            }
        });
        look.clouds
    };
    let at = |hour: f64| {
        let clock = json!({ "enabled": true, "speed": 0, "start": hour });
        ("og.DayNight", clock)
    };
    let flat = json!({ "project": { "profile": "2d" } });
    assert_eq!(clouds(json!({}), &[]), FAIR);
    assert_eq!(clouds(json!({}), &[at(12.0)]), FAIR);
    assert_eq!(clouds(json!({}), &[at(0.0)]), None);
    let named = |fields: Value| ("og.Clouds", fields);
    let night = clouds(json!({}), &[at(0.0), named(json!({ "lowCoverage": 0.6 }))]);
    assert_eq!(night, Some((0.6, 1.0)));
    let off = named(json!({ "enabled": false }));
    assert_eq!(clouds(json!({}), &[off]), None);
    let plain = ("og.RenderSettings", json!({ "sky": false }));
    assert_eq!(clouds(json!({}), &[plain]), None);
    // A toon world's are its own, and shade it.
    let restyled = |fields: Value| ("og.MaterialStyle", fields);
    let toon = restyled(json!({ "toon": true }));
    assert_eq!(clouds(json!({}), &[toon]), Some((0.3, 0.8)));
    let flat_faced = restyled(json!({ "flatShading": true }));
    assert_eq!(clouds(json!({}), &[flat_faced]), None);
    assert_eq!(clouds(flat, &[]), None);
}

#[test]
fn a_lamp_of_the_night_shines_once_the_sun_is_down_and_a_plain_one_always() {
    let lamps = |clock: Option<Value>| {
        let (look, _) = drawn_after(json!({}), |engine| {
            if let Some(clock) = clock {
                og_engine_write_resource(engine, "og.DayNight".into(), &wire(clock)).unwrap();
            }
            for fields in [
                json!({ "intensity": 7 }),
                json!({ "intensity": 3, "nightOnly": true }),
            ] {
                let e = og_world_spawn(engine, None).unwrap() as f64;
                og_world_insert(engine, e, "og.PointLight".into(), Some(&wire(fields))).unwrap();
            }
        });
        look.lamps
    };
    let at = |hour: f64| Some(json!({ "enabled": true, "speed": 0, "start": hour }));
    assert_eq!(lamps(None), [7.0], "a world without a clock has its sun up");
    assert_eq!(lamps(at(12.0)), [7.0]);
    assert_eq!(lamps(at(0.0)), [7.0, 3.0]);
}

#[test]
fn weather_lies_on_a_lifelike_3d_world_alone_and_only_once_it_falls() {
    let soaked = |options: Value, writes: &[(&str, Value)]| {
        let (look, _) = drawn_after(options, |engine| {
            for (name, fields) in writes {
                og_engine_write_resource(engine, (*name).into(), &wire(fields.clone())).unwrap();
            }
        });
        look.lies
    };
    let weather = |fields: Value| ("og.Weather", fields);
    let rain = || weather(json!({ "kind": "rain" }));
    let flat = || json!({ "project": { "profile": "2d" } });
    assert!(soaked(json!({}), &[rain()]));
    assert!(soaked(json!({}), &[weather(json!({ "kind": "snow" }))]));
    assert!(soaked(json!({}), &[weather(json!({ "lightning": 600 }))]));
    assert!(!soaked(json!({}), &[]));
    assert!(!soaked(json!({}), &[weather(json!({ "kind": "fog" }))]));
    let off = json!({ "kind": "rain", "settles": false });
    assert!(!soaked(json!({}), &[weather(off)]));
    let toon = ("og.MaterialStyle", json!({ "toon": true }));
    assert!(!soaked(json!({}), &[rain(), toon]));
    assert!(!soaked(flat(), &[rain()]));
}

#[test]
fn a_breeze_blows_over_a_lifelike_3d_world_alone_until_a_game_stills_it() {
    let wind = |options: Value, writes: &[(&str, Value)]| {
        let (look, _) = drawn_after(options, |engine| {
            for (name, fields) in writes {
                og_engine_write_resource(engine, (*name).into(), &wire(fields.clone())).unwrap();
            }
        });
        look.wind
    };
    let flat = || json!({ "project": { "profile": "2d" } });
    let turned = || {
        (
            "og.Wind",
            json!({ "direction": { "x": 0, "y": 0, "z": 1 } }),
        )
    };
    assert_eq!(wind(json!({}), &[]), BREEZE);
    assert_eq!(wind(json!({}), &[turned()]), BREEZE);
    assert_eq!(wind(json!({}), &[("og.Wind", json!({ "speed": 0 }))]), None);
    let restyled = |fields: Value| ("og.MaterialStyle", fields);
    assert_eq!(
        wind(json!({}), &[restyled(json!({ "toon": true }))]),
        BREEZE
    );
    let flat_faced = restyled(json!({ "flatShading": true }));
    assert_eq!(wind(json!({}), &[flat_faced]), None);
    assert_eq!(wind(flat(), &[]), None);
    assert_eq!(wind(flat(), &[turned()]), None);
}

#[test]
fn a_sea_lies_on_the_terrain_that_reaches_under_it_unless_told_not_to() {
    let floor = |level: f64, sea: Value| {
        let (look, _) = drawn_after(json!({}), |engine| {
            let land = json!({
                "size": { "x": 8, "y": 8 }, "columns": 3, "rows": 3,
                "heights": [-2.0, -2.0, -2.0, 0.0, 0.0, 0.0, 2.0, 2.0, 2.0],
            });
            let data = og_terrain_create(engine, Some(&wire(land))).unwrap().data;
            let spawn = |y: f64, components: &[(&str, Value)]| {
                let at = json!({ "position": { "x": 0, "y": y, "z": 0 } });
                let e = og_world_spawn(engine, Some(&wire(at))).unwrap() as f64;
                for (name, fields) in components {
                    og_world_insert(engine, e, (*name).into(), Some(&wire(fields.clone())))
                        .unwrap();
                }
            };
            spawn(0.0, &[("og.Terrain", json!({ "data": data }))]);
            spawn(level, &[("og.Water", json!({})), ("og.Sea", sea)]);
        });
        look.floors
    };
    assert_eq!(floor(0.0, json!({})), [true]);
    // The ground's lowest point is 2 m down.
    assert_eq!(floor(-1.9, json!({})), [true]);
    assert_eq!(floor(-2.1, json!({})), [false]);
    assert_eq!(floor(0.0, json!({ "shoals": false })), [false]);
}

#[test]
fn a_mesh_casts_shadows_unless_told_not_to_or_light_passes_its_material() {
    let glass = json!({ "transparent": true, "opacity": 0.3 });
    let leaf = json!({ "transparent": true, "alphaTest": 0.5 });
    let meshes = [
        (json!({}), json!({}), true),
        (json!({}), json!({ "castShadow": false }), false),
        (glass, json!({}), false),
        (leaf, json!({}), true),
        (json!({ "transmission": 1.0 }), json!({}), false),
        (json!({ "unlit": true }), json!({}), false),
    ];
    let (look, _) = drawn_after(json!({}), |engine| {
        for (material, mesh, _) in &meshes {
            let geometry = og_render_box_geometry(engine, None).unwrap() as f64;
            let material =
                og_render_standard_material(engine, Some(&wire(material.clone()))).unwrap() as f64;
            let mut mesh = mesh.clone();
            mesh["geometry"] = json!(geometry);
            mesh["material"] = json!(material);
            let e = og_world_spawn(engine, Some(&wire(json!({})))).unwrap() as f64;
            og_world_insert(engine, e, "og.Mesh".into(), Some(&wire(mesh))).unwrap();
        }
    });
    let expected: Vec<bool> = meshes.iter().map(|m| m.2).collect();
    assert_eq!(look.casts, expected);
}

#[test]
fn a_grown_plant_sways_in_a_lifelike_or_toon_3d_world_and_nothing_else_does_until_asked() {
    let root = std::path::PathBuf::from(env!("CARGO_TARGET_TMPDIR"))
        .join(format!("default-sway-{}", std::process::id()));
    crate::init_project(&root);
    std::fs::create_dir_all(root.join("content")).unwrap();
    let plant = "{name:'fern',input:{kind:'plant',desc:{kind:'fern'}}}";
    let wall = "{name:'wall',input:{kind:'part',desc:{geometry:{kind:'boxGeometry',desc:{}}}}}";
    for (file, items) in [
        ("fern", plant.to_string()),
        ("wall", wall.to_string()),
        ("overgrown", format!("{wall},{plant}")),
    ] {
        std::fs::write(
            root.join(format!("content/{file}.ts")),
            format!("import {{file}} from '@origingame/engine/author';export default file.model({{kind:'geometry',desc:{{conform:'off',items:[{items}]}}}});"),
        )
        .unwrap();
    }
    let cooked = og_cook::cook_project(&root, &og_cook::CookOptions::default()).unwrap();
    assert!(cooked.ok(), "{:?}", cooked.errors());
    let sway = |profile: &str, model: &str, fields: Value, style: Option<(&str, Value)>| {
        let options = json!({ "root": root, "project": { "profile": profile } });
        let (look, _) = drawn_from(
            super::fetched::Fetched::default(),
            options,
            |engine| {
                if let Some((name, fields)) = style {
                    og_engine_write_resource(engine, name.into(), &wire(fields)).unwrap();
                }
                let mut fields = fields;
                fields["asset"] =
                    json!(og_load_gltf(engine, format!("base/{model}"), None).unwrap());
                let e = og_world_spawn(engine, Some(&wire(json!({})))).unwrap() as f64;
                og_world_insert(engine, e, "og.Model".into(), Some(&wire(fields))).unwrap();
            },
            |look| !look.sways.is_empty(),
        );
        assert!(!look.sways.is_empty(), "{model} is drawn");
        assert!(look.sways.iter().all(|&s| s == look.sways[0]));
        look.sways[0]
    };
    let unset = || json!({});
    assert_eq!(sway("3d", "fern", unset(), None), 1.0);
    assert_eq!(sway("3d", "fern", json!({ "sway": 0 }), None), 0.0);
    // A hard surface stands still, also with a plant on it.
    assert_eq!(sway("3d", "wall", unset(), None), 0.0);
    assert_eq!(sway("3d", "overgrown", unset(), None), 0.0);
    assert_eq!(sway("3d", "wall", json!({ "sway": 0.5 }), None), 0.5);
    // A toon world is as alive; any other stylised picture moves only what
    // its game moves.
    let toon = Some(("og.MaterialStyle", json!({ "toon": true })));
    assert_eq!(sway("3d", "fern", unset(), toon), 1.0);
    let flat_faced = || Some(("og.MaterialStyle", json!({ "flatShading": true })));
    assert_eq!(sway("3d", "fern", unset(), flat_faced()), 0.0);
    assert_eq!(sway("3d", "fern", json!({ "sway": 1 }), flat_faced()), 1.0);
    assert_eq!(sway("2d", "fern", unset(), None), 0.0);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn the_road_blurs_behind_a_fast_vehicle_alone_and_only_with_the_camera_along() {
    // A vehicle at `speed` along +x, and a camera that starts 8 m behind it:
    // it follows, or stands.
    let blur = |options: Value, writes: &[(&str, Value)], speed: f64, follows: bool| {
        set_hooks(Rc::new(NoAssets));
        og_host_begin_bundle();
        let game = og_game_game(Some(&wire(json!({ "seed": 1 }))));
        let engine = og_engine_create(game, &wire(options)).unwrap();
        for (name, fields) in writes {
            og_engine_write_resource(engine, (*name).into(), &wire(fields.clone())).unwrap();
        }
        let car = og_world_spawn(engine, None).unwrap() as f64;
        for (name, fields) in [
            ("og.RigidBody", json!({ "gravityScale": 0 })),
            ("og.Collider", json!({ "shape": "box" })),
            (
                "og.Velocity",
                json!({ "linear": { "x": speed, "y": 0, "z": 0 } }),
            ),
            ("og.Vehicle", json!({ "aeroDrag": 0 })),
        ] {
            og_world_insert(engine, car, name.into(), Some(&wire(fields))).unwrap();
        }
        let behind = json!({ "x": -8, "y": 2, "z": 0 });
        if follows {
            let shot = og_world_spawn(engine, None).unwrap() as f64;
            let follow =
                json!({ "follow": car, "followOffset": behind, "smoothTime": 0, "lookAt": car });
            og_world_insert(engine, shot, "og.VirtualCamera".into(), Some(&wire(follow))).unwrap();
        } else {
            let camera = json!({ "position": behind });
            og_engine_write_resource(engine, "og.Camera".into(), &wire(camera)).unwrap();
        }
        let look = Rc::new(RefCell::new(None));
        set_render_backend(engine, Some(Box::new(Recorder(look.clone())))).unwrap();
        for _ in 0..6 {
            assert!(og_engine_frame(engine, 1000.0 / 60.0).ok);
        }
        let look: Look = look.borrow().clone().unwrap();
        look.post.motion_blur.map(|m| m.shutter)
    };
    let d3 = || json!({});
    let post = |fields: Value| ("og.PostEffects", fields);
    let full = blur(d3(), &[], 36.0, true).expect("blurred");
    assert!((full - 0.25).abs() < 0.01, "{full}");
    let half = blur(d3(), &[], 22.0, true).expect("blurred");
    assert!(half > 0.02 && half < 0.2, "{half}");
    // Slow, and let go by a camera that stands.
    assert_eq!(blur(d3(), &[], 10.0, true), None);
    assert_eq!(blur(d3(), &[], 36.0, false), None);
    // Written off, and written on at any speed.
    assert_eq!(
        blur(d3(), &[post(json!({ "motionBlur": false }))], 36.0, true),
        None
    );
    assert_eq!(
        blur(
            d3(),
            &[post(json!({ "motionBlurShutter": 0.4 }))],
            0.0,
            false
        ),
        Some(0.4)
    );
    let low = ("og.RenderSettings", json!({ "effectsQuality": "low" }));
    assert_eq!(blur(d3(), &[low], 36.0, true), None);
    let toon = ("og.MaterialStyle", json!({ "toon": true }));
    assert_eq!(blur(d3(), &[toon], 36.0, true), None);
}

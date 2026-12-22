//! A weather declared in numbers stands in a kind's place: an
//! og.WeatherForm on an entity, given to og.Weather.form, is drawn and
//! simulated as a kind is, and og.atmosphere.weatherForm answers a kind's
//! numbers.
//!
//! Two engines run two seconds of a heavy rain: one by og.Weather.kind, one
//! by an entity holding og.atmosphere.weatherForm("rain"). Then the second's
//! numbers change under it.
//!
//! Ways this could fail: the form is not read (the weather stays clear) or
//! is read by the tick and not by the renderer; a kind's numbers as
//! og.atmosphere.weatherForm answers them are not the kind (a field left
//! out of the record, a deck named by the wrong kind of cloud), so the
//! facts, the ground, the fog or the clouds differ; og.Weather tells a
//! drawn form as a kind; a changed form is not followed.

use og_render::{RenderScene, RgbaImage};
use og_runtime::wire::{ToJson, WireValue};
use og_runtime::{
    Dispatch, Fetch, Hooks, RenderBackend, og_atmosphere_weather_form, og_engine_create,
    og_engine_frame, og_engine_write_resource, og_game_game, og_host_begin_bundle,
    og_world_get_tick, og_world_insert, og_world_resource, og_world_set, og_world_spawn, set_hooks,
    set_render_backend,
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

/// A renderer that draws nothing and keeps the weather of the last scene
/// it was given: its fog and its clouds. Whose the fog's patches are
/// (`FogPatches::id`) only tells the renderer they are last frame's: a form's
/// and a kind's differ in it and look the same.
struct Sees(Rc<RefCell<String>>);

impl RenderBackend for Sees {
    fn tier(&self) -> String {
        "vulkan".into()
    }
    fn size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn render(&mut self, scene: &RenderScene) -> Result<(), String> {
        let mut fog = scene.atmosphere.fog;
        for patches in fog.iter_mut().flat_map(|fog| &mut fog.patches) {
            patches.id = 0;
        }
        *self.0.borrow_mut() = format!(
            "{:?} {:?} {}",
            fog,
            scene.atmosphere.clouds,
            scene.effects.particles.len()
        );
        Ok(())
    }
    fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
        None
    }
}

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

fn engine() -> (u32, Rc<RefCell<String>>) {
    set_hooks(Rc::new(NoAssets));
    og_host_begin_bundle();
    let game = og_game_game(Some(&wire(json!({ "seed": 3 }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();
    let seen = Rc::new(RefCell::new(String::new()));
    set_render_backend(engine, Some(Box::new(Sees(seen.clone())))).unwrap();
    og_engine_write_resource(engine, "og.WeatherState".into(), &wire(json!({}))).unwrap();
    (engine, seen)
}

fn ticks(engine: u32, n: u32) {
    let goal = og_world_get_tick(engine) + n;
    while og_world_get_tick(engine) < goal {
        let answer = og_engine_frame(engine, 1000.0 / 60.0);
        assert!(answer.ok, "{answer:?}");
    }
}

fn resource(engine: u32, name: &str) -> Value {
    og_world_resource(engine, name.into()).unwrap().to_json()
}

/// og.Weather's drawn facts and og.WeatherState's ground.
fn drawn(engine: u32) -> Vec<Value> {
    let weather = resource(engine, "og.Weather");
    let state = resource(engine, "og.WeatherState");
    [
        "drawnIntensity",
        "drawnCover",
        "drawnVisibility",
        "drawnPrecipitation",
        "drawnWind",
        "drawnGust",
        "drawnLightning",
    ]
    .iter()
    .map(|k| weather[*k].clone())
    .chain(["wetness", "puddles"].iter().map(|k| state[*k].clone()))
    .collect()
}

#[test]
fn a_declared_weather_stands_in_a_kinds_place() {
    let (by_kind, kind_seen) = engine();
    let weather = json!({ "kind": "rain", "intensity": 1.5, "change": 0.5 });
    og_engine_write_resource(by_kind, "og.Weather".into(), &wire(weather)).unwrap();
    ticks(by_kind, 120);

    let (by_form, form_seen) = engine();
    let rain = og_atmosphere_weather_form("rain".into()).to_json();
    let form = og_world_spawn(by_form, None).unwrap();
    og_world_insert(
        by_form,
        form as f64,
        "og.WeatherForm".into(),
        Some(&wire(rain.clone())),
    )
    .unwrap();
    let weather = json!({ "form": form, "intensity": 1.5, "change": 0.5 });
    og_engine_write_resource(by_form, "og.Weather".into(), &wire(weather)).unwrap();
    ticks(by_form, 120);

    // The same facts, the same ground, the same fog and clouds drawn.
    let facts = drawn(by_kind);
    assert!(facts[3].as_f64().unwrap() > 8.0, "{facts:?}");
    assert!(facts[7].as_f64().unwrap() > 0.0, "{facts:?}");
    assert_eq!(drawn(by_form), facts);
    assert!(
        kind_seen.borrow().contains("Some("),
        "{}",
        kind_seen.borrow()
    );
    assert_eq!(*form_seen.borrow(), *kind_seen.borrow());

    // og.Weather tells which is drawn.
    assert_eq!(resource(by_kind, "og.Weather")["drawnKind"], "rain");
    assert_eq!(resource(by_kind, "og.Weather")["drawnForm"], 0);
    assert_eq!(resource(by_form, "og.Weather")["drawnKind"], "clear");
    assert_eq!(resource(by_form, "og.Weather")["drawnForm"], form);

    // The form's numbers changed: the same weather, followed.
    let mut heavier = rain;
    heavier["precipitation"] = json!(8.0);
    og_world_set(
        by_form,
        form as f64,
        "og.WeatherForm".into(),
        &wire(heavier),
    )
    .unwrap();
    ticks(by_form, 120);
    let now = resource(by_form, "og.Weather");
    assert!(
        (now["drawnPrecipitation"].as_f64().unwrap() - 18.0).abs() < 0.01,
        "{now}"
    );
    assert_eq!(now["drawnForm"], form);
    assert_eq!(now["fadingForm"], 0);
}

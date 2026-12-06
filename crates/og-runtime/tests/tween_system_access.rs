//! Regression test: starting tweens on built-in visual (`og.PointLight`) and
//! non-visual engine (`og.AudioSource`) components from inside a running
//! system must not crash with `AccessDenied`; `og.PointLight` runs in the
//! visual bucket immediately and `og.AudioSource` is granted at the next tick
//! boundary and advances cleanly to completion.

use og_runtime::wire::WireValue;
use og_runtime::{
    Dispatch, Fetch, Hooks, og_engine_advance, og_engine_create, og_game_game,
    og_host_begin_bundle, og_system_define_system, og_tween_active, og_tween_to, og_world_find,
    og_world_get, og_world_get_tick, og_world_insert, og_world_spawn, set_hooks,
};
use serde_json::{Value, json};
use std::cell::RefCell;
use std::rc::Rc;

const START_TWEENS: u32 = 1;

#[derive(Default)]
struct State {
    light_tween: u64,
    audio_tween: u64,
}

struct TweenHooks(Rc<RefCell<State>>);

fn wire(v: Value) -> Vec<u8> {
    og_runtime::wire::encode_value(&WireValue::from(v))
}

impl Hooks for TweenHooks {
    fn dispatch(&self, call: &Dispatch) -> Result<Value, String> {
        if call.kind != 0 || call.id != START_TWEENS {
            return Ok(Value::Null);
        }
        let w = call.engine;
        if og_world_get_tick(w) != 0 {
            return Ok(Value::Null);
        }
        let target = og_world_find(w, "lamp_speaker".into())
            .ok_or_else(|| "lamp_speaker not found".to_string())?;
        let light_desc = wire(json!({
            "entity": target,
            "component": { "kind": "component", "name": "og.PointLight" },
            "field": "intensity",
            "to": 2.0,
            "duration": 0.1,
            "ease": "none",
        }));
        let audio_desc = wire(json!({
            "entity": target,
            "component": { "kind": "component", "name": "og.AudioSource" },
            "field": "volume",
            "to": 0.25,
            "duration": 0.1,
            "ease": "none",
        }));
        let light_h = og_tween_to(w, Some(&light_desc))?;
        let audio_h = og_tween_to(w, Some(&audio_desc))?;
        let mut st = self.0.borrow_mut();
        st.light_tween = light_h;
        st.audio_tween = audio_h;
        Ok(Value::Null)
    }

    fn read_asset(&self, path: &str) -> Fetch<Vec<u8>> {
        Fetch::Failed(format!("{path}: no assets in this test"))
    }
}

fn read_number(engine: u32, entity: f64, component: &str, field: &str) -> f64 {
    let WireValue::Object(map) = og_world_get(engine, entity, component.into()).unwrap() else {
        panic!("expected {component} object");
    };
    match map[field] {
        WireValue::Number(n) => n,
        ref other => panic!("expected numeric {component}.{field}, got {other:?}"),
    }
}

#[test]
fn system_started_tweens_on_point_light_and_audio_source_complete_without_access_denied() {
    let state = Rc::new(RefCell::new(State::default()));
    set_hooks(Rc::new(TweenHooks(state.clone())));

    og_host_begin_bundle();
    let sys = og_system_define_system("StartTweens".into(), &wire(json!({})), START_TWEENS);
    let game = og_game_game(Some(&wire(json!({
        "seed": 11,
        "systems": [sys],
    }))));
    let engine = og_engine_create(game, &wire(json!({}))).unwrap();

    let entity =
        og_world_spawn(engine, Some(&wire(json!({ "name": "lamp_speaker" })))).unwrap() as f64;
    og_world_insert(
        engine,
        entity,
        "og.PointLight".into(),
        Some(&wire(json!({ "intensity": 10.0 }))),
    )
    .unwrap();
    og_world_insert(
        engine,
        entity,
        "og.AudioSource".into(),
        Some(&wire(json!({ "volume": 1.0 }))),
    )
    .unwrap();

    // Advance 8 ticks (default 60Hz => 0.1s is 6 ticks): tick 0 starts both
    // tweens from inside StartTweens; og.PointLight updates immediately in
    // og.tween.visual, and og.AudioSource is granted at the tick boundary
    // before tick 1 and runs in og.tween.custom to completion.
    let adv = og_engine_advance(engine, 8);
    assert!(adv.ok, "advance failed: {adv:?}");

    let st = state.borrow();
    assert_ne!(st.light_tween, 0);
    assert_ne!(st.audio_tween, 0);
    assert!(!og_tween_active(engine, st.light_tween as f64));
    assert!(!og_tween_active(engine, st.audio_tween as f64));

    let intensity = read_number(engine, entity, "og.PointLight", "intensity");
    let volume = read_number(engine, entity, "og.AudioSource", "volume");
    assert!(
        (intensity - 2.0).abs() < 1e-4,
        "expected og.PointLight.intensity == 2.0, got {intensity}"
    );
    assert!(
        (volume - 0.25).abs() < 1e-4,
        "expected og.AudioSource.volume == 0.25, got {volume}"
    );
}

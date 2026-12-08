//! Default engine pack shapes, shared art references, input glyph bindings, and UI SFX tables.

use crate::pack::{FrameLayer, FrameMode, NineSlice, Sound, Sounds};
use serde_json::{Map, Value, json};
use std::collections::BTreeMap;

/// The shared shapes and UI particle masks as typed [`NineSlice`] entries.
pub(super) fn shapes_map() -> BTreeMap<String, NineSlice> {
    let mut out = BTreeMap::new();
    let simple = |src: String, slice: f32, width: Option<f32>, fill: bool, tint: bool| NineSlice {
        src,
        slice: [slice; 4],
        width: width.map(|w| [w; 4]),
        fill,
        tile: false,
        tint,
        size: None,
        mode: FrameMode::Nine,
        layer: FrameLayer::Under,
        content_inset: [0.0; 4],
        fill_inset: [0.0; 4],
        center_width: None,
    };
    for (name, slice, width) in [
        ("disc", 0.0, None),
        ("ring", 0.0, None),
        ("cross", 0.0, None),
        ("cross-rim", 0.0, None),
        ("cross-arm", 0.0, None),
        ("tile", 24.0, Some(6.0)),
        ("plate-cut", 24.0, Some(6.0)),
        ("panel-cut", 48.0, Some(12.0)),
        ("chip-cut", 24.0, Some(6.0)),
    ] {
        out.insert(
            name.to_owned(),
            simple(
                format!("@styles/shared/shapes/{name}.svg"),
                slice,
                width,
                true,
                true,
            ),
        );
    }
    out.insert(
        "capsule-ring".into(),
        simple(
            "@styles/shared/shapes/capsule-ring.svg".into(),
            63.0,
            Some(20.0),
            false,
            true,
        ),
    );
    out.insert(
        "celebrate-crest".into(),
        simple(
            "@styles/shared/fx/reward-crest.svg".into(),
            0.0,
            None,
            true,
            false,
        ),
    );
    out.insert(
        "glow".into(),
        simple(
            "@styles/shared/art/glow.png".into(),
            0.0,
            None,
            true,
            true,
        ),
    );
    for name in [
        "sparkle", "glint", "shard", "coin", "ray", "ring", "impact", "shock", "streak", "star",
        "wisp", "slash", "puff", "crystal", "flame", "bolt", "glow", "flare", "rune", "splash",
        "drop", "bubble", "leaf", "petal", "feather", "snow", "rock", "claw", "pierce", "muzzle",
        "pillar", "wave", "chevron", "hex", "beam", "crack", "ice", "bubbles",
    ] {
        out.insert(
            format!("fx-{name}"),
            simple(
                format!("@styles/shared/fx/{name}.png"),
                0.0,
                None,
                true,
                true,
            ),
        );
    }
    out
}

/// JSON view of [`shapes_map`] for `default/pack.json`.
pub(super) fn shapes() -> Value {
    let mut out = Map::new();
    for (name, img) in shapes_map() {
        let mut obj = Map::new();
        obj.insert("src".into(), json!(img.src));
        obj.insert("slice".into(), json!(img.slice[0]));
        if let Some(w) = img.width {
            obj.insert("width".into(), json!(w[0]));
        }
        if !img.fill {
            obj.insert("fill".into(), json!(false));
        }
        if img.tint {
            obj.insert("tint".into(), json!(true));
        }
        out.insert(name, Value::Object(obj));
    }
    Value::Object(out)
}

/// Input prompt glyphs (`templates/styles/shared/glyphs/`), keyed by og-input glyph names.
pub(super) fn icons_map() -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let mut put = |name: String, file: &str| {
        out.insert(name, format!("@styles/shared/glyphs/{file}.svg"));
    };
    for code in og_api::input::KEY_CODES {
        let lower = code.to_ascii_lowercase();
        let file = match *code {
            c if c.starts_with("Key") => format!("key-{}", &lower[3..]),
            c if c.starts_with("Digit") => format!("key-{}", &c[5..]),
            c if c.starts_with("Numpad") && c[6..].parse::<u8>().is_ok() => {
                format!("key-{}", &c[6..])
            }
            "ShiftLeft" | "ShiftRight" => "key-shift".into(),
            "ControlLeft" | "ControlRight" => "key-ctrl".into(),
            "AltLeft" | "AltRight" => "key-alt".into(),
            "MetaLeft" | "MetaRight" => "key-meta-win".into(),
            "NumpadSubtract" => "key-minus".into(),
            "NumpadDivide" => "key-slash".into(),
            "NumpadDecimal" => "key-period".into(),
            "NumpadEnter" => "key-enter".into(),
            "NumpadEqual" => "key-equal".into(),
            _ => format!("key-{lower}"),
        };
        put(format!("key.{lower}"), &file);
    }
    for (name, file) in [
        ("key.command", "key-meta-mac"),
        ("key.wasd", "key-wasd"),
        ("key.arrows", "key-arrows"),
        ("mouse.left", "mouse-left"),
        ("mouse.middle", "mouse-middle"),
        ("mouse.right", "mouse-right"),
        ("mouse.move", "mouse-move"),
        ("mouse.wheel", "mouse-wheel"),
        ("touch.tap", "touch-tap"),
        ("xbox.a", "face-a"),
        ("xbox.b", "face-b"),
        ("xbox.x", "face-x"),
        ("xbox.y", "face-y"),
        ("xbox.lb", "bumper-lb"),
        ("xbox.rb", "bumper-rb"),
        ("xbox.lt", "trigger-lt"),
        ("xbox.rt", "trigger-rt"),
        ("xbox.view", "view"),
        ("xbox.menu", "menu"),
        ("ps.cross", "ps-cross"),
        ("ps.circle", "ps-circle"),
        ("ps.square", "ps-square"),
        ("ps.triangle", "ps-triangle"),
        ("ps.l1", "bumper-l1"),
        ("ps.r1", "bumper-r1"),
        ("ps.l2", "trigger-l2"),
        ("ps.r2", "trigger-r2"),
        ("ps.create", "ps-create"),
        ("ps.options", "menu"),
        ("switch.a", "face-a"),
        ("switch.b", "face-b"),
        ("switch.x", "face-x"),
        ("switch.y", "face-y"),
        ("switch.l", "bumper-l"),
        ("switch.r", "bumper-r"),
        ("switch.zl", "trigger-zl"),
        ("switch.zr", "trigger-zr"),
        ("switch.minus", "minus"),
        ("switch.plus", "plus"),
        ("pad.south", "pad-south"),
        ("pad.east", "pad-east"),
        ("pad.west", "pad-west"),
        ("pad.north", "pad-north"),
        ("pad.l1", "bumper-l1"),
        ("pad.r1", "bumper-r1"),
        ("pad.l2", "trigger-l2"),
        ("pad.r2", "trigger-r2"),
        ("pad.select", "view"),
        ("pad.start", "menu"),
    ] {
        put(name.into(), file);
    }
    for family in ["xbox", "ps", "switch", "pad"] {
        for (name, file) in [
            ("dpad", "dpad"),
            ("dpadUp", "dpad-up"),
            ("dpadDown", "dpad-down"),
            ("dpadLeft", "dpad-left"),
            ("dpadRight", "dpad-right"),
            ("stickL", "stick-l"),
            ("stickR", "stick-r"),
            ("ls", "stick-l-press"),
            ("rs", "stick-r-press"),
            ("home", "home"),
        ] {
            put(format!("{family}.{name}"), file);
        }
    }
    out
}

/// JSON view of [`icons_map`] for `default/pack.json`.
pub(super) fn icons() -> Value {
    Value::Object(
        icons_map()
            .into_iter()
            .map(|(k, v)| (k, Value::String(v)))
            .collect(),
    )
}

/// Default UI interaction sounds (`@styles/shared/sfx/default/`).
pub(super) fn sounds_map() -> Sounds {
    const SFX: &str = "@styles/shared/sfx/default";
    let sound = |clip: &str, volume: [f32; 2], pitch: [f32; 2]| Sound {
        clips: vec![format!("{SFX}/{clip}.ogg")],
        volume,
        pitch,
    };
    let jitter = [0.98, 1.02];
    let unit = [1.0, 1.0];
    let mut out = Sounds::new();
    for (event, clip, volume, pitch) in [
        ("press", "tap", [0.45, 0.5], [0.96, 1.04]),
        ("select", "tab", [0.5, 0.5], jitter),
        ("confirm", "confirm", [0.5, 0.5], unit),
        ("cancel", "back", [0.5, 0.5], unit),
        ("back", "back", [0.5, 0.5], unit),
        ("open", "open", [0.45, 0.45], unit),
        ("close", "close", [0.45, 0.45], unit),
        ("error", "error", [0.5, 0.5], unit),
        ("reward", "reward", [0.5, 0.5], unit),
        ("toggle", "toggle", [0.5, 0.5], jitter),
        ("tab", "tab", [0.5, 0.5], jitter),
        ("levelup", "levelup", [0.5, 0.5], unit),
        ("purchase", "purchase", [0.5, 0.5], unit),
        ("countdown", "countdown", [0.5, 0.5], unit),
        ("tick", "tick", [0.35, 0.35], [0.97, 1.03]),
        ("step", "step", [0.4, 0.4], jitter),
        ("swipe", "swipe", [0.45, 0.45], jitter),
        ("notify", "notify", [0.5, 0.5], unit),
        ("unlock", "unlock", [0.55, 0.55], unit),
        ("hover", "tap", [0.12, 0.12], [1.18, 1.26]),
        ("focus", "tap", [0.26, 0.26], [1.08, 1.14]),
    ] {
        out.insert(event.into(), sound(clip, volume, pitch));
    }
    out
}

/// JSON view of [`sounds_map`] for `default/pack.json`.
pub(super) fn sounds() -> Value {
    let mut out = Map::new();
    for (event, s) in sounds_map() {
        let mut obj = Map::new();
        obj.insert("clips".into(), json!(s.clips));
        if (s.volume[0] - s.volume[1]).abs() < 1e-6 {
            obj.insert("volume".into(), json!(s.volume[0]));
        } else {
            obj.insert("volume".into(), json!(s.volume));
        }
        if (s.pitch[0] - 1.0).abs() > 1e-6 || (s.pitch[1] - 1.0).abs() > 1e-6 {
            obj.insert("pitch".into(), json!(s.pitch));
        }
        out.insert(event, Value::Object(obj));
    }
    Value::Object(out)
}

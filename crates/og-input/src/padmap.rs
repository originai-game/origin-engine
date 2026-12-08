//! Gamepad mappings: what a host's raw pad is in the standard layout.
//!
//! A host sends each pad raw ([`RawPad`]): its buttons, axes and hat in the
//! order its driver lists them, with its SDL GUID and the [`PadLayout`]
//! that order follows. og-input alone turns it into the W3C standard layout
//! og.Gamepad holds ([`map`]), through mappings in SDL_GameControllerDB's
//! syntax: the community database (third_party/SDL_GameControllerDB) for
//! desktop drivers, and og's own lines for the browser's non-standard pads
//! and Windows.Gaming.Input. A pad no line names reads its raw order as the
//! standard one, which is right for most pads and close for the rest.
//!
//! The SDL syntax as read here: `guid,name,` then `element:source` pairs.
//! Elements are SDL's (`a` `b` `x` `y` `back` `guide` `start` `leftstick`
//! `rightstick` `leftshoulder` `rightshoulder` `dpup` `dpdown` `dpleft`
//! `dpright` `leftx` `lefty` `rightx` `righty` `lefttrigger`
//! `righttrigger`; the rest name nothing in the standard layout and are
//! skipped), optionally `+` or `-` for half an axis. Sources are `bN`, `aN`
//! with an optional `+` or `-` half and `~` to invert, and `h0.D` (hat 0,
//! direction 1 up, 2 right, 4 down, 8 left). `platform:`, `crc:`, `hint:`
//! and `sdk…` fields are the database's and select or annotate lines.
//! og's own lines use `platform:Web` (the browser's raw order, its hat as
//! two axes) and `platform:XInput`, and a GUID whose product is 0000 names
//! every product of its vendor.

use crate::event::{GAMEPAD_BUTTONS, GamepadState};
use crate::glyph::Device;
pub use og_api::input::{PadLayout, RAW_AXES, RAW_BUTTONS, RawPad};
use std::borrow::Cow;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Half {
    Full,
    Positive,
    Negative,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Source {
    Button(u8),
    Axis { index: u8, half: Half, invert: bool },
    Hat(u8),
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Target {
    /// A standard button (GAMEPAD_BUTTONS index, never the triggers).
    Button(u8),
    /// Left x, y, right x, y, or a half of one.
    Axis(u8, Half),
    /// The left or right trigger: its value and its button.
    Trigger(u8),
}

/// One pad's mapping: which raw input gives each standard one.
#[derive(Clone, Debug, PartialEq)]
pub struct Mapping {
    /// The database's name for the pad.
    pub name: Cow<'static, str>,
    entries: Cow<'static, [(Source, Target)]>,
}

fn target(element: &str) -> Option<Option<Target>> {
    let (half, e) = match element.as_bytes().first() {
        Some(b'+') => (Half::Positive, &element[1..]),
        Some(b'-') => (Half::Negative, &element[1..]),
        _ => (Half::Full, element),
    };
    let axis = ["leftx", "lefty", "rightx", "righty"]
        .iter()
        .position(|n| *n == e);
    if let Some(i) = axis {
        return Some(Some(Target::Axis(i as u8, half)));
    }
    if half != Half::Full {
        return None;
    }
    const BUTTONS: [(&str, u8); 15] = [
        ("a", 0),
        ("b", 1),
        ("x", 2),
        ("y", 3),
        ("leftshoulder", 4),
        ("rightshoulder", 5),
        ("back", 8),
        ("start", 9),
        ("leftstick", 10),
        ("rightstick", 11),
        ("dpup", 12),
        ("dpdown", 13),
        ("dpleft", 14),
        ("dpright", 15),
        ("guide", 16),
    ];
    Some(match e {
        "lefttrigger" => Some(Target::Trigger(0)),
        "righttrigger" => Some(Target::Trigger(1)),
        _ => BUTTONS
            .iter()
            .find(|(n, _)| *n == e)
            .map(|(_, i)| Target::Button(*i)),
    })
}

fn source(s: &str) -> Option<Source> {
    let number = |t: &str| t.parse::<u8>().ok();
    if let Some(n) = s.strip_prefix('b') {
        return number(n).map(Source::Button);
    }
    if let Some(h) = s.strip_prefix("h0.") {
        return number(h)
            .filter(|d| [1, 2, 4, 8].contains(d))
            .map(Source::Hat);
    }
    let (half, rest) = match s.as_bytes().first() {
        Some(b'+') => (Half::Positive, &s[1..]),
        Some(b'-') => (Half::Negative, &s[1..]),
        _ => (Half::Full, s),
    };
    let (rest, invert) = match rest.strip_suffix('~') {
        Some(r) => (r, true),
        None => (rest, false),
    };
    let index = number(rest.strip_prefix('a')?)?;
    Some(Source::Axis {
        index,
        half,
        invert,
    })
}

/// One database line: its GUID, its platform (`None` for a phone's, which
/// no og host runs on) and its mapping. SDL's own `xinput` line (a name in
/// place of a GUID, the layout og's `platform:XInput` line gives), a hat
/// past 0 or a source this reads no other way is `Err`.
pub fn parse_line(line: &str) -> Result<([u8; 16], Option<PadLayout>, Mapping), String> {
    let mut fields = line.split(',');
    let guid_text = fields.next().unwrap_or("");
    let mut guid = [0u8; 16];
    if guid_text.len() != 32 {
        return Err(format!("'{guid_text}' is not a 32-digit GUID"));
    }
    for (i, b) in guid.iter_mut().enumerate() {
        *b = u8::from_str_radix(&guid_text[2 * i..2 * i + 2], 16)
            .map_err(|_| format!("'{guid_text}' is not a GUID"))?;
    }
    let name = fields.next().unwrap_or("").to_owned();
    let mut platform = None;
    let mut entries = Vec::new();
    for f in fields.filter(|f| !f.is_empty()) {
        let (k, v) = f
            .split_once(':')
            .ok_or_else(|| format!("'{f}' is not element:source"))?;
        match k {
            // No og host runs on the database's phones: their lines name no layout.
            "platform" if v == "Android" || v == "iOS" => platform = None,
            "platform" => {
                platform =
                    Some(PadLayout::from_platform(v).ok_or_else(|| format!("platform '{v}'"))?);
            }
            "crc" | "hint" => {}
            _ if k.starts_with("sdk") => {}
            _ => {
                let t = target(k).ok_or_else(|| format!("element '{k}'"))?;
                let s = source(v).ok_or_else(|| format!("source '{v}' of {k}"))?;
                if let Some(t) = t {
                    entries.push((s, t));
                }
            }
        }
    }
    Ok((
        guid,
        platform,
        Mapping {
            name: Cow::Owned(name),
            entries: Cow::Owned(entries),
        },
    ))
}

include!(concat!(env!("OUT_DIR"), "/padmap_db.rs"));

/// A GUID with its CRC and version cleared: how SDL matches a pad whose
/// firmware differs from the line's.
fn loose(g: [u8; 16]) -> [u8; 16] {
    let mut g = g;
    g[2] = 0;
    g[3] = 0;
    g[12] = 0;
    g[13] = 0;
    g
}

fn layout_code(layout: PadLayout) -> u8 {
    match layout {
        PadLayout::Standard => 0,
        PadLayout::Web => 1,
        PadLayout::Linux => 2,
        PadLayout::Windows => 3,
        PadLayout::Mac => 4,
        PadLayout::XInput => 5,
    }
}

fn lookup(layout: PadLayout, guid: [u8; 16]) -> Option<&'static Mapping> {
    let key = (layout_code(layout), guid);
    STATIC_INDEX
        .binary_search_by_key(&key, |(k, _)| *k)
        .ok()
        .map(|pos| &STATIC_MAPPINGS[STATIC_INDEX[pos].1 as usize])
}

/// The mapping a raw pad reads through: its exact GUID, then without its
/// CRC and version, then (og's lines) its vendor's; `None` reads its raw
/// order as the standard one.
pub fn mapping(raw: &RawPad) -> Option<&'static Mapping> {
    if raw.layout == PadLayout::Standard {
        return None;
    }
    let mut vendor = loose(raw.guid);
    vendor[8] = 0;
    vendor[9] = 0;
    if raw.layout == PadLayout::XInput {
        vendor = [0; 16];
    }
    [raw.guid, loose(raw.guid), vendor]
        .iter()
        .find_map(|g| lookup(raw.layout, *g))
}

/// A pad's family: by its vendor (Microsoft, Sony, Nintendo), else by the
/// name its mapping gives, else a generic pad.
pub fn family(raw: &RawPad, mapping: Option<&Mapping>) -> Device {
    match raw.vendor() {
        0x045e => return Device::Xbox,
        0x054c => return Device::PlayStation,
        0x057e => return Device::Switch,
        _ => {}
    }
    if raw.layout == PadLayout::XInput {
        return Device::Xbox;
    }
    let name = mapping.map(|m| m.name.to_lowercase()).unwrap_or_default();
    let has = |words: &[&str]| words.iter().any(|w| name.contains(w));
    if has(&["xbox", "xinput", "x-box"]) {
        Device::Xbox
    } else if has(&["playstation", "dualshock", "dualsense", "ps3", "ps4", "ps5"]) {
        Device::PlayStation
    } else if has(&["switch", "pro controller", "joy-con", "nintendo"]) {
        Device::Switch
    } else {
        Device::Gamepad
    }
}

/// A raw pad in the standard layout og.Gamepad holds.
pub fn map(raw: &RawPad) -> GamepadState {
    let m = mapping(raw);
    let mut out = GamepadState {
        pad: raw.pad,
        connected: raw.connected,
        device: family(raw, m),
        ..GamepadState::default()
    };
    if !raw.connected {
        return out;
    }
    let read = |s: Source| match s {
        Source::Button(i) => raw.buttons.get(i as usize).copied().unwrap_or(0.0),
        Source::Hat(d) => f32::from(u8::from(raw.hat & d != 0)),
        Source::Axis {
            index,
            half,
            invert,
        } => {
            let v = raw.axes.get(index as usize).copied().unwrap_or(0.0);
            let v = if invert { -v } else { v };
            match half {
                Half::Full => v,
                Half::Positive => v.max(0.0),
                Half::Negative => (-v).max(0.0),
            }
        }
    };
    let mut set = |s: Source, t: Target| {
        let v = read(s);
        match t {
            Target::Button(i) => {
                if v > 0.5 {
                    out.buttons |= 1 << i;
                }
            }
            Target::Axis(i, half) => {
                let a = &mut out.axes[i as usize];
                match half {
                    Half::Full => *a = v,
                    Half::Positive => *a += v.abs(),
                    Half::Negative => *a -= v.abs(),
                }
            }
            Target::Trigger(i) => {
                // A whole axis rests at -1: it reads 0 to 1 across its range.
                let v = match s {
                    Source::Axis {
                        half: Half::Full, ..
                    } => (v + 1.0) / 2.0,
                    _ => v,
                };
                let v = v.clamp(0.0, 1.0);
                out.triggers[i as usize] = v;
                if v > 0.5 {
                    out.buttons |= 1 << (6 + i);
                }
            }
        }
    };
    match m {
        Some(m) => {
            for (s, t) in m.entries.iter() {
                set(*s, *t);
            }
        }
        None => {
            for i in 0..GAMEPAD_BUTTONS.len() as u8 {
                let t = match i {
                    6 | 7 => Target::Trigger(i - 6),
                    _ => Target::Button(i),
                };
                set(Source::Button(i), t);
            }
            for i in 0..4u8 {
                let s = Source::Axis {
                    index: i,
                    half: Half::Full,
                    invert: false,
                };
                set(s, Target::Axis(i, Half::Full));
            }
        }
    }
    for a in &mut out.axes {
        *a = a.clamp(-1.0, 1.0);
    }
    out
}

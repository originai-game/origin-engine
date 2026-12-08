//! Compiles `OG_LINES` and (on non-wasm32 targets) `third_party/SDL_GameControllerDB/gamecontrollerdb.txt`
//! into a sorted static lookup table in `$OUT_DIR/padmap_db.rs`.
//!
//! Skips Android and iOS lines at build time, eliminates the 581 KiB text embed,
//! and avoids runtime string parsing / `HashMap` construction on startup.

use std::collections::BTreeMap;
use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::Path;

const OG_LINES: &str = "\
030000005e0400000000000000000000,Xbox Controller,a:b0,b:b1,x:b2,y:b3,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b6,start:b7,guide:b8,leftstick:b9,rightstick:b10,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
030000004c050000c405000000000000,PS4 Controller,a:b0,b:b1,x:b3,y:b2,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b8,start:b9,guide:b10,leftstick:b11,rightstick:b12,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
030000004c050000cc09000000000000,PS4 Controller,a:b0,b:b1,x:b3,y:b2,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b8,start:b9,guide:b10,leftstick:b11,rightstick:b12,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
030000004c050000a00b000000000000,PS4 Controller,a:b0,b:b1,x:b3,y:b2,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b8,start:b9,guide:b10,leftstick:b11,rightstick:b12,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
030000004c050000e60c000000000000,PS5 Controller,a:b0,b:b1,x:b3,y:b2,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b8,start:b9,guide:b10,leftstick:b11,rightstick:b12,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
030000004c050000f20d000000000000,PS5 Controller,a:b0,b:b1,x:b3,y:b2,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b8,start:b9,guide:b10,leftstick:b11,rightstick:b12,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
030000007e0500000000000000000000,Nintendo Switch Pro Controller,a:b0,b:b1,x:b2,y:b3,leftshoulder:b4,rightshoulder:b5,lefttrigger:b6,righttrigger:b7,back:b8,start:b9,leftstick:b10,rightstick:b11,dpup:b12,dpdown:b13,dpleft:b14,dpright:b15,guide:b16,leftx:a0,lefty:a1,rightx:a2,righty:a3,platform:Web,
030000006d0400000000000000000000,Logitech Gamepad,a:b0,b:b1,x:b2,y:b3,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b6,start:b7,guide:b8,leftstick:b9,rightstick:b10,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
030000006f0e00000000000000000000,PDP Xbox Controller,a:b0,b:b1,x:b2,y:b3,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b6,start:b7,guide:b8,leftstick:b9,rightstick:b10,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
03000000c62400000000000000000000,PowerA Xbox Controller,a:b0,b:b1,x:b2,y:b3,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b6,start:b7,guide:b8,leftstick:b9,rightstick:b10,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
03000000c82d00000000000000000000,8BitDo Xbox Controller,a:b0,b:b1,x:b2,y:b3,leftshoulder:b4,rightshoulder:b5,lefttrigger:a2,righttrigger:a5,back:b6,start:b7,guide:b8,leftstick:b9,rightstick:b10,dpup:-a7,dpdown:+a7,dpleft:-a6,dpright:+a6,leftx:a0,lefty:a1,rightx:a3,righty:a4,platform:Web,
00000000000000000000000000000000,Xbox Controller,a:b1,b:b2,x:b0,y:b3,leftshoulder:b4,rightshoulder:b5,back:b6,start:b7,leftstick:b8,rightstick:b9,dpup:b10,dpright:b11,dpdown:b12,dpleft:b13,leftx:a0,lefty:a1~,rightx:a2,lefttrigger:a3,righttrigger:a4,righty:a5~,platform:XInput,
";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Half {
    Full,
    Positive,
    Negative,
}

#[derive(Clone, Copy)]
enum Source {
    Button(u8),
    Axis { index: u8, half: Half, invert: bool },
    Hat(u8),
}

#[derive(Clone, Copy)]
enum Target {
    Button(u8),
    Axis(u8, Half),
    Trigger(u8),
}

fn layout_code(platform: &str) -> Option<u8> {
    match platform {
        "Web" => Some(1),
        "Linux" => Some(2),
        "Windows" => Some(3),
        "Mac OS X" => Some(4),
        "XInput" => Some(5),
        _ => None,
    }
}

fn target(element: &str) -> Option<Option<Target>> {
    let (half, e) = match element.as_bytes().first() {
        Some(b'+') => (Half::Positive, &element[1..]),
        Some(b'-') => (Half::Negative, &element[1..]),
        _ => (Half::Full, element),
    };
    if let Some(i) = ["leftx", "lefty", "rightx", "righty"]
        .iter()
        .position(|n| *n == e)
    {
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

fn loose(mut g: [u8; 16]) -> [u8; 16] {
    g[2] = 0;
    g[3] = 0;
    g[12] = 0;
    g[13] = 0;
    g
}

type ParsedMapping = ([u8; 16], u8, String, Vec<(Source, Target)>);

fn parse_line(line: &str) -> Option<ParsedMapping> {
    let mut fields = line.split(',');
    let guid_text = fields.next()?;
    if guid_text.len() != 32 {
        return None;
    }
    let mut guid = [0u8; 16];
    for (i, b) in guid.iter_mut().enumerate() {
        *b = u8::from_str_radix(&guid_text[2 * i..2 * i + 2], 16).ok()?;
    }
    let name = fields.next()?.to_owned();
    let mut layout = None;
    let mut entries = Vec::new();
    for f in fields.filter(|f| !f.is_empty()) {
        let (k, v) = f.split_once(':')?;
        match k {
            "platform" if v == "Android" || v == "iOS" => return None,
            "platform" => layout = Some(layout_code(v)?),
            "crc" | "hint" => {}
            _ if k.starts_with("sdk") => {}
            _ => {
                let t = target(k)?;
                let s = source(v)?;
                if let Some(t) = t {
                    entries.push((s, t));
                }
            }
        }
    }
    Some((guid, layout?, name, entries))
}

fn fmt_half(h: Half) -> &'static str {
    match h {
        Half::Full => "Half::Full",
        Half::Positive => "Half::Positive",
        Half::Negative => "Half::Negative",
    }
}

fn fmt_source(s: Source) -> String {
    match s {
        Source::Button(i) => format!("Source::Button({i})"),
        Source::Hat(d) => format!("Source::Hat({d})"),
        Source::Axis {
            index,
            half,
            invert,
        } => format!(
            "Source::Axis {{ index: {index}, half: {}, invert: {invert} }}",
            fmt_half(half)
        ),
    }
}

fn fmt_target(t: Target) -> String {
    match t {
        Target::Button(i) => format!("Target::Button({i})"),
        Target::Axis(i, h) => format!("Target::Axis({i}, {})", fmt_half(h)),
        Target::Trigger(i) => format!("Target::Trigger({i})"),
    }
}

fn main() {
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let manifest_dir = env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR");
    let db_path = Path::new(&manifest_dir)
        .join("../../third_party/SDL_GameControllerDB/gamecontrollerdb.txt");
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", db_path.display());

    let sdl_text = if target_arch == "wasm32" {
        String::new()
    } else {
        fs::read_to_string(&db_path).expect("read SDL_GameControllerDB/gamecontrollerdb.txt")
    };

    let mut mappings: Vec<(String, Vec<(Source, Target)>)> = Vec::new();
    let mut index: BTreeMap<(u8, [u8; 16]), u32> = BTreeMap::new();

    for line in OG_LINES.lines().chain(sdl_text.lines()) {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((guid, layout, name, entries)) = parse_line(line) else {
            continue;
        };
        let exact_key = (layout, guid);
        let loose_key = (layout, loose(guid));
        let need_exact = !index.contains_key(&exact_key);
        let need_loose = !index.contains_key(&loose_key);
        if !need_exact && !need_loose {
            continue;
        }
        let idx = mappings.len() as u32;
        mappings.push((name, entries));
        if need_exact {
            index.insert(exact_key, idx);
        }
        if need_loose {
            index.insert(loose_key, idx);
        }
    }

    let mut out = String::with_capacity(mappings.len() * 128 + index.len() * 48);
    out.push_str("static STATIC_MAPPINGS: &[Mapping] = &[\n");
    for (name, entries) in &mappings {
        let _ = write!(
            out,
            "    Mapping {{ name: std::borrow::Cow::Borrowed({name:?}), entries: std::borrow::Cow::Borrowed(&["
        );
        for (k, (s, t)) in entries.iter().enumerate() {
            if k > 0 {
                out.push_str(", ");
            }
            let _ = write!(out, "({}, {})", fmt_source(*s), fmt_target(*t));
        }
        out.push_str("]) },\n");
    }
    out.push_str("];\n\n");

    out.push_str("static STATIC_INDEX: &[((u8, [u8; 16]), u32)] = &[\n");
    for ((layout, guid), idx) in &index {
        let _ = writeln!(out, "    (({layout}, {guid:?}), {idx}),");
    }
    out.push_str("];\n");

    let out_dir = env::var("OUT_DIR").expect("OUT_DIR");
    fs::write(Path::new(&out_dir).join("padmap_db.rs"), out).expect("write padmap_db.rs");
}

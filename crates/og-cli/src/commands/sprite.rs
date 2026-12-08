//! `og inspect sprite <file>`: measurements of an animated sprite source
//! (an animated GIF, WebP or APNG, a still image) or of a flipbook sheet
//! built from them, for the agent deciding whether a generated animation
//! is usable: frame count and delays, each frame's drawn bounds and
//! centroid and their drift from the first frame, the loop seam (the last
//! frame's difference from the first beside the frame-to-frame steps) and
//! the alpha edge fringe and the texels near the key still drawn (pockets
//! the border does not reach, `--holes` keys them). Numbers only; no thresholds (`og-cook`'s
//! `cook::animated` defines each).

use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_cook::cook::animated::{self, Border, Inspection, Key};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectSpriteReq {
    /// Input sprite file (`.gif`, `.webp`, `.png`, or `content/sheet.ts`).
    pub input: String,
    /// Chroma-key mode: `"auto"`, `"off"`, or `"#rrggbb"`.
    #[serde(default)]
    pub key: Option<String>,
    /// Keying color tolerance in `0.0..=0.5` (default 0.1).
    #[serde(default)]
    pub tolerance: Option<f32>,
    /// Key interior color pockets in addition to border-connected pixels.
    #[serde(default)]
    pub holes: bool,
    /// Optional PNG path to write the keyed frame strip.
    #[serde(default)]
    pub out: Option<String>,
}

pub struct InspectSpriteAction;

impl Action for InspectSpriteAction {
    type Req = InspectSpriteReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.sprite";
    const CLI_PATH: &'static str = "inspect sprite";
    const SUMMARY: &'static str = "Measure sprite frames, alpha and loop seams";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "input",
        required: true,
        variadic: false,
    }];

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: InspectSpriteReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let tolerance = req.tolerance.unwrap_or(0.1);
        if !(0.0..=0.5).contains(&tolerance) {
            return Err(OgCliError::new(
                "CLI_INVALID_ARGS",
                "--tolerance is 0 to 0.5",
            ));
        }
        let key = match req.key.as_deref() {
            None => None,
            Some("auto") => Some(Key::Auto),
            Some("off") => Some(Key::Off),
            Some(h) => Some(Key::Colour(animated::parse_hex(h).ok_or_else(|| {
                OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("--key {h}: auto, off or #rrggbb"),
                )
            })?)),
        };
        let file = ctx.resolve_caller_path(&req.input);
        let out_path = req.out.as_deref().map(|o| ctx.resolve_caller_path(o));
        let report = if file.extension().is_some_and(|e| e == "ts") {
            let built =
                animated::build_file(&file).map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
            if let Some(ref out) = out_path {
                std::fs::write(out, &built.png).map_err(|e| {
                    OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", out.display()))
                })?;
            }
            animated::inspect_built(&built)
        } else {
            let bytes = std::fs::read(&file)
                .map_err(|e| OgCliError::new("CLI_IO_ERROR", format!("{}: {e}", file.display())))?;
            let anim =
                animated::decode(&bytes).map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
            let key = key.unwrap_or(
                match animated::border(&anim.frames[0].rgba, anim.width, anim.height) {
                    Border::Flat { share, .. } if share >= 0.5 => Key::Auto,
                    _ => Key::Off,
                },
            );
            let report = animated::inspect(&anim, key, tolerance, req.holes)
                .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
            if let Some(ref out) = out_path {
                strip(
                    &anim,
                    report.keyed,
                    tolerance,
                    req.holes,
                    &out.to_string_lossy(),
                )
                .map_err(|e| OgCliError::new("CLI_IO_ERROR", e))?;
            }
            report
        };
        let mut result = to_json(&report, tolerance);
        result["ok"] = json!(true);
        let mut images = Vec::new();
        if let Some(ref out_str) = req.out {
            result["out"] = json!(out_str);
            if let Some(ref p) = out_path
                && p.extension().is_some_and(|e| e == "png")
            {
                images.push(p.clone());
            }
        }
        let human = text(&req.input, &report, tolerance);
        Ok(ActionOutput::new(result)
            .with_human(human)
            .with_images(images))
    }
}

/// The frames side by side, keyed as they were measured.
fn strip(
    anim: &animated::Animation,
    keyed: Option<[u8; 3]>,
    tolerance: f32,
    holes: bool,
    out: &str,
) -> Result<(), String> {
    let (w, h) = (anim.width, anim.height);
    let mut img = image::RgbaImage::new(w * anim.frames.len() as u32, h);
    for (i, f) in anim.frames.iter().enumerate() {
        let mut rgba = f.rgba.clone();
        if let Some(k) = keyed {
            animated::key_frame(&mut rgba, w, h, k, tolerance, holes);
        }
        let frame = image::RgbaImage::from_raw(w, h, rgba).expect("a frame's size");
        image::imageops::replace(&mut img, &frame, i64::from(w) * i as i64, 0);
    }
    img.save(out).map_err(|e| format!("{out}: {e}"))
}

fn colour(c: [u8; 3]) -> String {
    format!("#{:02x}{:02x}{:02x}", c[0], c[1], c[2])
}

fn text(name: &str, r: &Inspection, tolerance: f32) -> String {
    let mut s = format!(
        "{name}: {} {}x{}, {} frame(s), {:.3} s\n",
        r.format,
        r.width,
        r.height,
        r.frames.len(),
        r.duration()
    );
    if r.clamped > 0 {
        s += &format!(
            "  delays: {} of 10 ms or less, shown as 100 ms\n",
            r.clamped
        );
    }
    s += &match r.border {
        Border::Transparent => "  border: transparent".to_string(),
        Border::Flat { colour: c, share } => {
            format!("  border: {} over {:.1}%", colour(c), share * 100.0)
        }
    };
    s += &match r.keyed {
        Some(k) => format!("; measured with {} keyed at {tolerance}\n", colour(k)),
        None => "; measured as is\n".into(),
    };
    s += &format!("  alpha: {} level(s)\n", r.alpha_levels);
    s += "  frame  delay  bounds x0 y0 x1 y1   centroid x y     drift: centroid  bounds l t r b\n";
    for (i, f) in r.frames.iter().enumerate() {
        let bounds = f.shape.map_or("(empty)".to_string(), |sh| {
            let [a, b, c, d] = sh.bounds;
            format!("{a} {b} {c} {d}")
        });
        let centroid = f.shape.map_or("-".to_string(), |sh| {
            format!("{:.1} {:.1}", sh.centroid[0], sh.centroid[1])
        });
        let cd = f
            .centroid_drift
            .map_or("-".into(), |d| format!("{:+.1} {:+.1}", d[0], d[1]));
        let bd = f.bounds_drift.map_or("-".into(), |d| {
            format!("{:+} {:+} {:+} {:+}", d[0], d[1], d[2], d[3])
        });
        let dup = f
            .duplicate_of
            .map_or(String::new(), |j| format!("  = frame {j}"));
        s += &format!(
            "  {i:<5}  {:.3}  {bounds:<19}  {centroid:<15}  {cd:<15}  {bd}{dup}\n",
            f.delay
        );
    }
    let [l, t, rr, b] = r.max_bounds_drift;
    s += &format!(
        "  drift (largest): centroid {:.1} {:.1} px; bounds l {l} t {t} r {rr} b {b} px\n",
        r.max_centroid_drift[0], r.max_centroid_drift[1]
    );
    s += &format!(
        "  loop seam: {:.4} last to first; steps {:.4} mean, {:.4} largest\n",
        r.seam, r.step_mean, r.step_max
    );
    s += &format!(
        "  fringe: {} edge texel(s), {} partial; step to interior {:.3}",
        r.fringe.edge, r.fringe.partial, r.fringe.step
    );
    if let Some(d) = r.fringe.to_background {
        s += &format!("; distance to the background {d:.3}");
    }
    s.push('\n');
    if let Some(n) = r.near_key {
        s += &format!("  near the key, still drawn: {n} texel(s) within {tolerance} of it\n");
    }
    s
}

/// An f32 as the f64 of its shortest decimal (0.05, not 0.05000000074505806).
fn n(v: f32) -> f64 {
    format!("{v}").parse().expect("a float's text")
}

fn to_json(r: &Inspection, tolerance: f32) -> serde_json::Value {
    json!({
        "format": r.format,
        "width": r.width,
        "height": r.height,
        "duration": n(r.duration()),
        "clampedDelays": r.clamped,
        "border": match r.border {
            Border::Transparent => json!({ "transparent": true }),
            Border::Flat { colour: c, share } => json!({ "colour": colour(c), "share": n(share) }),
        },
        "keyed": r.keyed.map(|k| json!({ "colour": colour(k), "tolerance": n(tolerance) })),
        "alphaLevels": r.alpha_levels,
        "frames": r.frames.iter().map(|f| json!({
            "delay": n(f.delay),
            "bounds": f.shape.map(|s| s.bounds),
            "centroid": f.shape.map(|s| s.centroid.map(n)),
            "coverage": f.shape.map(|s| n(s.coverage)),
            "centroidDrift": f.centroid_drift.map(|d| d.map(n)),
            "boundsDrift": f.bounds_drift,
            "duplicateOf": f.duplicate_of,
        })).collect::<Vec<_>>(),
        "maxCentroidDrift": r.max_centroid_drift.map(n),
        "maxBoundsDrift": r.max_bounds_drift,
        "seam": n(r.seam),
        "stepMean": n(r.step_mean),
        "stepMax": n(r.step_max),
        "fringe": {
            "edge": r.fringe.edge,
            "partial": r.fringe.partial,
            "step": n(r.fringe.step),
            "toBackground": r.fringe.to_background.map(n),
        },
        "nearKey": r.near_key,
    })
}

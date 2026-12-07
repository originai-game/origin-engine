//! OKLCH perceptual palette generator, alpha-aware WCAG contrast solver, and
//! foreground ink solving for default and compiled themes.

use super::*;
use serde_json::json;

/// A colour in OKLCH: lightness (`0..1`), chroma (`0..0.4`), hue in degrees (`0..360`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

/// How the perceptual palette engine scales neutral tint and accent vibrancy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum ColorVariant {
    /// Balanced studio chrome: refined saturation, restrained neutral tint.
    #[default]
    Tonal,
    /// Expressive game palette: punchier accents and richer tinted surfaces.
    Vibrant,
    /// Faithful to the author's seed hue & chroma (warm wood, parchment, dusk violet).
    Fidelity,
    /// Restrained editorial/ink palette: quiet neutral tint and calmer accent chroma.
    Muted,
}

impl ColorVariant {
    pub fn parse(s: &str) -> Self {
        match s {
            "vibrant" => Self::Vibrant,
            "fidelity" => Self::Fidelity,
            "muted" => Self::Muted,
            _ => Self::Tonal,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Tonal => "tonal",
            Self::Vibrant => "vibrant",
            Self::Fidelity => "fidelity",
            Self::Muted => "muted",
        }
    }
}

/// Structured input to the Rust OKLCH perceptual palette generator.
#[derive(Clone, Debug, Default)]
pub struct PaletteSpec {
    pub primary: Option<String>,
    pub accent: Option<String>,
    pub neutral: Option<String>,
    pub danger: Option<String>,
    pub warn: Option<String>,
    pub success: Option<String>,
    pub info: Option<String>,
    pub team: Option<String>,
    pub hud: Option<String>,
    pub variant: ColorVariant,
    /// Optional explicit neutral chroma cap for surfaces (overrides variant default).
    pub neutral_chroma: Option<f32>,
}

/// `text` (any CSS colour that depends on nothing) in OKLCH.
pub fn lch(text: &str) -> Result<Lch, String> {
    let c = og_css::color::parse_str(text)
        .ok()
        .and_then(|c| c.literal())
        .ok_or_else(|| format!("{text}: not a colour"))?;
    let lin = c.rgb.map(srgb_byte_to_linear);
    let [l, a, b] = rune_motion::linear_to_oklab(lin[0], lin[1], lin[2]);
    let h = og_core::math::atan2(b, a).to_degrees();
    Ok(Lch {
        l,
        c: (a * a + b * b).sqrt(),
        h: if h < 0.0 { h + 360.0 } else { h },
    })
}

fn srgb_byte_to_linear(v: u8) -> f32 {
    let v = v as f32 / 255.0;
    if v <= 0.04045 {
        v / 12.92
    } else {
        og_core::math::pow((v + 0.055) / 1.055, 2.4)
    }
}

/// Converts OKLCH `(l, c, h_deg)` directly to gamut-mapped sRGB8 `[r, g, b]`
/// using `rune_motion::oklab_to_linear` and CSS Color 4 chroma binary search
/// (zero string formatting or CSS re-parsing).
pub fn lch_to_srgb8(c: Lch) -> [u8; 3] {
    let l = c.l.clamp(0.0, 1.0);
    if l <= 0.0 {
        return [0, 0, 0];
    }
    if l >= 1.0 {
        return [255, 255, 255];
    }
    let ch = c.c.max(0.0);
    let h_rad = c.h.rem_euclid(360.0).to_radians();
    let cos_h = og_core::math::cos(h_rad);
    let sin_h = og_core::math::sin(h_rad);

    let in_gamut = |lin: [f32; 3]| {
        lin[0] >= -1e-5
            && lin[0] <= 1.0 + 1e-5
            && lin[1] >= -1e-5
            && lin[1] <= 1.0 + 1e-5
            && lin[2] >= -1e-5
            && lin[2] <= 1.0 + 1e-5
    };

    let lin0 = rune_motion::oklab_to_linear([l, ch * cos_h, ch * sin_h]);
    let lin = if in_gamut(lin0) {
        lin0
    } else {
        // CSS Color 4 gamut mapping: binary search chroma in OKLCH at constant L and H.
        let mut lo = 0.0f32;
        let mut hi = ch;
        let mut best = rune_motion::oklab_to_linear([l, 0.0, 0.0]);
        for _ in 0..18 {
            let mid = 0.5 * (lo + hi);
            let cand = rune_motion::oklab_to_linear([l, mid * cos_h, mid * sin_h]);
            if in_gamut(cand) {
                best = cand;
                lo = mid;
            } else {
                hi = mid;
            }
        }
        best
    };

    lin.map(|v| (og_core::color::linear_to_srgb(v.clamp(0.0, 1.0)) * 255.0).round() as u8)
}

/// `c` as `#rrggbb`, mapped into sRGB directly in OKLCH (zero CSS string roundtrip).
pub fn hex(c: Lch) -> String {
    let rgb = lch_to_srgb8(c);
    format!("#{:02x}{:02x}{:02x}", rgb[0], rgb[1], rgb[2])
}

/// `c` with `alpha` (`0..1`) as `#rrggbb` (if opaque) or `#rrggbbaa`.
pub fn hexa(c: Lch, alpha: f32) -> String {
    let base = hex(c);
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    if a == 255 {
        base
    } else {
        format!("{base}{a:02x}")
    }
}

/// Attach `alpha` (`0..1`) to an existing `#rrggbb` hex string.
pub fn with_alpha(base_hex: &str, alpha: f32) -> String {
    let h = base_hex.trim_start_matches('#');
    let rgb = &h[..6.min(h.len())];
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
    if a == 255 {
        format!("#{rgb}")
    } else {
        format!("#{rgb}{a:02x}")
    }
}

/// Parse `#rrggbb` or `#rrggbbaa` (or any CSS literal colour) into `[r, g, b, a]` in `0..1`.
pub fn parse_rgba(text: &str) -> Option<[f32; 4]> {
    let h = text.trim();
    if let Some(hex_str) = h.strip_prefix('#') {
        let byte = |i: usize| u8::from_str_radix(hex_str.get(i..i + 2)?, 16).ok();
        if hex_str.len() == 6 {
            return Some([
                byte(0)? as f32 / 255.0,
                byte(2)? as f32 / 255.0,
                byte(4)? as f32 / 255.0,
                1.0,
            ]);
        } else if hex_str.len() == 8 {
            return Some([
                byte(0)? as f32 / 255.0,
                byte(2)? as f32 / 255.0,
                byte(4)? as f32 / 255.0,
                byte(6)? as f32 / 255.0,
            ]);
        }
    }
    let c = og_css::color::parse_str(h).ok()?.literal()?;
    Some([
        c.rgb[0] as f32 / 255.0,
        c.rgb[1] as f32 / 255.0,
        c.rgb[2] as f32 / 255.0,
        c.alpha.clamp(0.0, 1.0),
    ])
}

/// Composite translucent `top` over opaque `below` in sRGB (matching standard UI
/// alpha blending) and return the resulting opaque `#rrggbb`.
pub fn composite_over(top: &str, below: &str) -> String {
    let Some([tr, tg, tb, ta]) = parse_rgba(top) else {
        return below.to_owned();
    };
    if ta >= 0.999 {
        let r = (tr * 255.0).round().clamp(0.0, 255.0) as u8;
        let g = (tg * 255.0).round().clamp(0.0, 255.0) as u8;
        let b = (tb * 255.0).round().clamp(0.0, 255.0) as u8;
        return format!("#{r:02x}{g:02x}{b:02x}");
    }
    let [br, bg, bb, _] = parse_rgba(below).unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let inv = 1.0 - ta;
    let r = ((tr * ta + br * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
    let g = ((tg * ta + bg * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
    let b = ((tb * ta + bb * inv) * 255.0).round().clamp(0.0, 255.0) as u8;
    format!("#{r:02x}{g:02x}{b:02x}")
}

/// The WCAG relative luminance of `#rrggbb` (or CSS colour; opaque channels).
pub(super) fn luminance(hex_str: &str) -> f32 {
    let [r, g, b, _] = parse_rgba(hex_str).unwrap_or([0.0, 0.0, 0.0, 1.0]);
    let lin = |v: f32| {
        if v <= 0.04045 {
            v / 12.92
        } else {
            og_core::math::pow((v + 0.055) / 1.055, 2.4)
        }
    };
    0.2126 * lin(r) + 0.7152 * lin(g) + 0.0722 * lin(b)
}

/// The WCAG contrast ratio of two opaque colours.
pub fn contrast(a: &str, b: &str) -> f32 {
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

/// Move `start` in OKLCH lightness (preserving hue and keeping subtle tinted
/// chroma character) until it holds `ratio` against every opaque colour in
/// `grounds`. If hitting the lightness limit still falls short due to high
/// chroma clipping, gently desaturate until `ratio` holds.
pub fn solve_ink(start: Lch, grounds: &[String], ratio: f32, prefer_light: bool) -> (String, f32) {
    let worst = |ink: &str| {
        grounds
            .iter()
            .map(|g| contrast(ink, g))
            .fold(f32::MAX, f32::min)
    };
    let initial = hex(start);
    let initial_w = worst(&initial);
    if initial_w >= ratio {
        return (initial, initial_w);
    }

    let mut best = (initial, initial_w);
    // Try preferred direction first (lighter in dark mode, darker in light mode),
    // then opposite direction if the preferred side cannot reach `ratio`.
    for up in [prefer_light, !prefer_light] {
        let step = if up { 0.008 } else { -0.008 };
        let mut c = start;
        loop {
            let candidate = hex(c);
            let w = worst(&candidate);
            if w > best.1 {
                best = (candidate.clone(), w);
            }
            if w >= ratio {
                return (candidate, w);
            }
            let next_l = c.l + step;
            if !(0.0..=1.0).contains(&next_l) {
                break;
            }
            c.l = next_l;
        }
        // If lightness hit the extreme (0 or 1) with high chroma, gently reduce
        // chroma while preserving hue tint until contrast is met.
        let extreme_l = if up { 0.99 } else { 0.08 };
        for scale in [0.75f32, 0.5, 0.25, 0.1, 0.0] {
            let candidate = hex(Lch {
                l: extreme_l,
                c: start.c * scale,
                h: start.h,
            });
            let w = worst(&candidate);
            if w > best.1 {
                best = (candidate.clone(), w);
            }
            if w >= ratio {
                return (candidate, w);
            }
        }
    }
    best
}

/// Choose a crisp foreground ink on top of `fill` (composited over `underlay`
/// if translucent), preserving a subtle tint of `hue_hint` while guaranteeing
/// at least `ratio` contrast (prefers crisp white when white reaches `ratio`
/// on rich saturated fills, else dark tinted ink).
pub fn solve_on_fill(fill: &str, underlay: &str, hue_hint: Lch, ratio: f32) -> String {
    let eff = composite_over(fill, underlay);
    let white = "#ffffff".to_owned();
    let dark_tint = hex(Lch {
        l: 0.14,
        c: hue_hint.c.min(0.03),
        h: hue_hint.h,
    });
    let cw = contrast(&white, &eff);
    let cd = contrast(&dark_tint, &eff);
    if cw >= ratio && (luminance(&eff) < 0.22 || cw >= cd) {
        return white;
    }
    if cd >= ratio {
        return dark_tint;
    }
    let black = "#05070c".to_owned();
    if contrast(&black, &eff) >= cw {
        black
    } else {
        white
    }
}

/// Choose a foreground ink (`#ffffff`, dark tint, or `#05070c`) and contrast-locked
/// gradient stop pair `(hi, lo)` so `fg` holds at least `ratio` contrast against
/// BOTH `hi` and `lo` (composited over `underlay`).
fn solve_gradient_fg(
    hi_lch: Lch,
    lo_lch: Lch,
    underlay: &str,
    hue_hint: Lch,
    ratio: f32,
) -> (String, String, String) {
    let delta = (hi_lch.l - lo_lch.l).clamp(0.06, 0.12);
    let hi_0 = hex(hi_lch);
    let lo_0 = hex(lo_lch);
    let white = "#ffffff".to_owned();
    let dark_tint = hex(Lch {
        l: 0.14,
        c: hue_hint.c.min(0.03),
        h: hue_hint.h,
    });
    let black = "#05070c".to_owned();
    let worst = |fg: &str, hi: &str, lo: &str| {
        contrast(fg, &composite_over(hi, underlay)).min(contrast(fg, &composite_over(lo, underlay)))
    };
    let cw = worst(&white, &hi_0, &lo_0);
    let cd = worst(&dark_tint, &hi_0, &lo_0);
    let cb = worst(&black, &hi_0, &lo_0);
    if cw >= ratio && (luminance(&composite_over(&hi_0, underlay)) < 0.22 || cw >= cb) {
        return (hi_0, lo_0, white);
    }
    if cd >= ratio {
        return (hi_0, lo_0, dark_tint);
    }
    if cb >= ratio {
        return (hi_0, lo_0, black);
    }
    let use_white = cw >= cb;
    let fg = if use_white { white } else { black };
    let (hi, lo) = solve_gradient_for_fg(hi_lch, lo_lch, &fg, underlay, ratio, delta);
    (hi, lo, fg)
}

/// Nudge a gradient stop pair `(hi_lch, lo_lch)` so an already-chosen `fg`
/// achieves at least `ratio` contrast against BOTH stops (composited over `underlay`).
fn solve_gradient_for_fg(
    mut hi_lch: Lch,
    mut lo_lch: Lch,
    fg: &str,
    underlay: &str,
    ratio: f32,
    delta: f32,
) -> (String, String) {
    let fg_is_light = luminance(fg) >= 0.25;
    let delta = delta.clamp(0.05, 0.12);
    let worst = |hi: &str, lo: &str| {
        contrast(fg, &composite_over(hi, underlay)).min(contrast(fg, &composite_over(lo, underlay)))
    };
    for _ in 0..80 {
        let hi = hex(hi_lch);
        let lo = hex(lo_lch);
        if worst(&hi, &lo) >= ratio {
            return (hi, lo);
        }
        if fg_is_light {
            hi_lch.l = (hi_lch.l - 0.01).max(0.14);
            lo_lch.l = (hi_lch.l - delta).max(0.08);
        } else {
            lo_lch.l = (lo_lch.l + 0.01).min(0.92);
            hi_lch.l = (lo_lch.l + delta).min(0.97);
        }
    }
    // Extreme chroma fallback at lightness boundary: gently taper chroma until contrast holds.
    for scale in [0.85f32, 0.7, 0.55, 0.4, 0.25, 0.1, 0.0] {
        let hi = hex(Lch {
            c: hi_lch.c * scale,
            ..hi_lch
        });
        let lo = hex(Lch {
            c: lo_lch.c * scale,
            ..lo_lch
        });
        if worst(&hi, &lo) >= ratio {
            return (hi, lo);
        }
    }
    (hex(hi_lch), hex(lo_lch))
}

/// Generate a complete, contrast-verified perceptual OKLCH palette, dark or
/// light (`dark`), from `PaletteSpec` (replaces fragile 1,400-char CSS `clamp` formulas and the
/// hard `<= 0.04` neutral chroma cap).
pub fn generate_palette(spec: &PaletteSpec, dark: bool) -> Map<String, Value> {
    let parse_or = |opt: &Option<String>, fallback: &str| {
        opt.as_deref()
            .and_then(|s| lch(s).ok())
            .unwrap_or_else(|| lch(fallback).expect("valid default seed"))
    };

    let primary_seed = parse_or(&spec.primary, if dark { "#4f8cff" } else { "#2563eb" });
    let accent_seed = spec
        .accent
        .as_deref()
        .and_then(|s| lch(s).ok())
        .unwrap_or(primary_seed);
    let neutral_seed = spec
        .neutral
        .as_deref()
        .and_then(|s| lch(s).ok())
        .unwrap_or_else(|| {
            if primary_seed.c > 0.025 {
                Lch {
                    l: 0.45,
                    c: (primary_seed.c * 0.22).min(0.045),
                    h: primary_seed.h,
                }
            } else {
                Lch {
                    l: 0.35,
                    c: 0.032,
                    h: 262.0,
                }
            }
        });
    let danger_seed = parse_or(&spec.danger, if dark { "#e11d48" } else { "#dc2626" });
    let warn_seed = parse_or(&spec.warn, if dark { "#f59e0b" } else { "#d97706" });
    let success_seed = parse_or(&spec.success, if dark { "#22c55e" } else { "#16a34a" });
    let info_seed = parse_or(&spec.info, if dark { "#38bdf8" } else { "#0284c7" });
    let team_seed = parse_or(&spec.team, "#3b82f6");
    let hud_seed = spec
        .hud
        .as_deref()
        .and_then(|s| lch(s).ok())
        .unwrap_or_else(|| {
            if accent_seed.c > 0.03 {
                accent_seed
            } else {
                lch(if dark { "#38e8ff" } else { "#0ea5e9" }).unwrap()
            }
        });

    // Variant controls neutral surface richness & accent chroma boost.
    let (default_ncap, accent_boost) = match spec.variant {
        ColorVariant::Tonal => (0.055f32, 1.0f32),
        ColorVariant::Vibrant => (0.090f32, 1.18f32),
        ColorVariant::Fidelity => (0.120f32, 1.05f32),
        ColorVariant::Muted => (0.032f32, 0.85f32),
    };
    let ncap = spec.neutral_chroma.unwrap_or(default_ncap).clamp(0.0, 0.35);
    let nc = neutral_seed.c.min(ncap);
    let nh = neutral_seed.h;
    let n_at = |l: f32, c_scale: f32| {
        hex(Lch {
            l,
            c: (nc * c_scale).min(0.35),
            h: nh,
        })
    };
    let n_alpha = |l: f32, c_scale: f32, a: f32| {
        hexa(
            Lch {
                l,
                c: (nc * c_scale).min(0.35),
                h: nh,
            },
            a,
        )
    };

    let mut out = Map::new();
    let mut put = |k: &str, v: String| {
        out.insert(k.to_owned(), Value::String(v));
    };

    // 1. Neutral elevation ladder (distinct light-mode separation + deep midnight dark mode).
    let (
        bg,
        bg_subtle,
        surface,
        surface_raised,
        surface_hover,
        layer1,
        layer2,
        layer3,
        layer4,
        tile,
        tile_pressed,
        well,
        track,
        border,
        border_muted,
        border_strong,
        well_rim,
    ) = if dark {
        (
            n_at(0.145, 0.90),
            n_at(0.175, 0.95),
            n_at(0.205, 1.00),
            n_at(0.272, 1.00),
            n_at(0.320, 1.00),
            n_at(0.205, 1.00),
            n_at(0.238, 1.00),
            n_at(0.272, 1.00),
            n_at(0.305, 1.00),
            n_at(0.178, 0.95),
            n_at(0.138, 0.90),
            n_alpha(0.132, 0.95, 0.92),
            n_at(0.305, 0.90),
            n_at(0.365, 0.95),
            n_at(0.275, 0.90),
            n_at(0.475, 0.95),
            n_at(0.580, 0.85),
        )
    } else {
        (
            n_at(0.935, 0.55),
            n_at(0.905, 0.65),
            n_at(0.974, 0.35),
            n_at(0.996, 0.12),
            n_at(0.920, 0.60),
            n_at(0.974, 0.35),
            n_at(0.948, 0.50),
            n_at(0.916, 0.62),
            n_at(0.882, 0.70),
            n_at(0.920, 0.60),
            n_at(0.878, 0.68),
            n_alpha(0.916, 0.62, 0.96),
            n_at(0.840, 0.65),
            n_at(0.848, 0.65),
            n_at(0.902, 0.55),
            n_at(0.715, 0.72),
            n_at(0.560, 0.70),
        )
    };

    // Real composited grounds list for contrast verification.
    let well_over_raised = composite_over(&well, &surface_raised);
    let well_over_mid = composite_over(&well, "#808080");
    let grounds = vec![
        bg.clone(),
        bg_subtle.clone(),
        surface.clone(),
        surface_raised.clone(),
        surface_hover.clone(),
        layer1.clone(),
        layer2.clone(),
        layer3.clone(),
        layer4.clone(),
        well_over_raised.clone(),
        well_over_mid.clone(),
    ];

    put("bg", bg.clone());
    put("bg-subtle", bg_subtle.clone());
    put("layer-1", layer1);
    put("layer-2", layer2);
    put("layer-3", layer3.clone());
    put("layer-4", layer4.clone());
    put("tile", tile.clone());
    put("tile-pressed", tile_pressed.clone());
    put("well", well.clone());
    put("track", track);
    put("border", border);
    put("border-muted", border_muted);
    put("border-strong", border_strong);
    put("well-rim", well_rim);

    // 2. Neutral inks (subtle neutral hue character preserved, guaranteed contrast).
    let ink_c = nc.min(0.030);
    let (fg, _) = solve_ink(
        Lch {
            l: if dark { 0.965 } else { 0.195 },
            c: ink_c * 0.6,
            h: nh,
        },
        &grounds,
        7.0,
        dark,
    );
    let (fg_muted, _) = solve_ink(
        Lch {
            l: if dark { 0.815 } else { 0.365 },
            c: ink_c,
            h: nh,
        },
        &grounds,
        4.6,
        dark,
    );
    let (fg_subtle, _) = solve_ink(
        Lch {
            l: if dark { 0.705 } else { 0.450 },
            c: ink_c,
            h: nh,
        },
        &[
            bg.clone(),
            bg_subtle.clone(),
            surface.clone(),
            surface_raised.clone(),
        ],
        4.55,
        dark,
    );
    let fg_inverse = hex(Lch {
        l: if dark { 0.16 } else { 0.98 },
        c: ink_c * 0.5,
        h: nh,
    });
    put("fg", fg.clone());
    put("fg-muted", fg_muted.clone());
    put("fg-subtle", fg_subtle);
    put("fg-inverse", fg_inverse);

    // Interactive washes, glass & raised control surfaces.
    if dark {
        put("hover", "#ffffff12".into());
        put("pressed", "#0000003d".into());
        put("fill", n_alpha(0.68, 0.5, 0.16));
        put("fill-strong", n_alpha(0.68, 0.5, 0.28));
        put("thumb", n_at(0.45, 0.65));
        put("knob", "#ffffff".into());
        put("stick", n_at(0.92, 0.35));
        // Where a HUD ground fades into the scene (`hud-fade`) and a strip's ends (`hud-edge`):
        // over a dark page the ground may vanish, since its light ink reads on the scene's shade.
        put("hud-fade", n_alpha(0.195, 1.0, 0.0));
        put("hud-edge", n_alpha(0.195, 1.0, 0.5));
        put("material-thin", n_alpha(0.24, 0.9, 0.42));
        put("material-regular", n_alpha(0.19, 0.9, 0.70));
        put("material-thick", n_alpha(0.15, 0.9, 0.86));
        put("material-edge", "#ffffff1c".into());
        put("material-control", "#ffffff24".into());
        put("material-control-hover", "#ffffff14".into());
        put("scrim", n_alpha(0.09, 0.8, 0.62));
        put("scrim-heavy", n_alpha(0.08, 0.8, 0.76));
        put("hud", n_alpha(0.19, 0.95, 0.82));
        put("key-hi", n_at(0.32, 0.85));
        put("key-lo", n_at(0.24, 0.85));
        put("key-fg", fg.clone());
        put("edge-hi", n_at(0.74, 0.55));
        put("edge-lo", n_at(0.29, 0.6));
    } else {
        put("hover", n_alpha(0.26, 0.5, 0.07));
        put("pressed", n_alpha(0.26, 0.5, 0.14));
        put("fill", n_alpha(0.48, 0.5, 0.12));
        put("fill-strong", n_alpha(0.48, 0.5, 0.20));
        put("thumb", "#ffffff".into());
        put("knob", "#ffffff".into());
        put("stick", n_at(0.36, 0.65));
        // Over a light page dark ink needs ground to its ends, so the fade keeps a light veil.
        put("hud-fade", n_alpha(0.962, 0.40, 0.62));
        put("hud-edge", n_alpha(0.975, 0.30, 0.86));
        put("material-thin", n_alpha(0.99, 0.15, 0.48));
        put("material-regular", n_alpha(0.98, 0.25, 0.72));
        put("material-thick", n_alpha(0.97, 0.30, 0.88));
        put("material-edge", n_alpha(0.20, 0.5, 0.09));
        put("material-control", n_alpha(0.48, 0.5, 0.15));
        put("material-control-hover", n_alpha(0.48, 0.5, 0.09));
        put("scrim", n_alpha(0.14, 0.6, 0.42));
        put("scrim-heavy", n_alpha(0.14, 0.6, 0.62));
        put("hud", n_alpha(0.975, 0.30, 0.88));
        put("key-hi", n_at(0.965, 0.35));
        put("key-lo", n_at(0.905, 0.55));
        put("key-fg", fg.clone());
        put("edge-hi", n_at(0.99, 0.2));
        put("edge-lo", n_at(0.62, 0.7));
    }

    // 3. Primary / Accent full tonal ramp (rich depth, never flat blinding white!).
    let p_c = (primary_seed.c * accent_boost).clamp(0.0, 0.28);
    let a_c = (accent_seed.c * accent_boost).clamp(0.0, 0.28);
    // Ink-safe primary accent on all grounds (>= 5.2:1 safety margin):
    let accent_start = Lch {
        l: if dark {
            primary_seed.l.clamp(0.72, 0.85)
        } else {
            primary_seed.l.clamp(0.38, 0.50)
        },
        c: p_c,
        h: primary_seed.h,
    };
    let (accent, _) = solve_ink(accent_start, &grounds, 5.2, dark);
    let accent_lch = lch(&accent).unwrap_or(accent_start);
    let accent_fg = solve_on_fill(&accent, &surface, accent_lch, 4.55);
    let accent_hover = hex(Lch {
        l: (accent_lch.l + if dark { 0.06 } else { 0.05 }).clamp(0.15, 0.94),
        c: accent_lch.c,
        h: accent_lch.h,
    });
    let accent_active = hex(Lch {
        l: (accent_lch.l - 0.07).clamp(0.12, 0.88),
        c: accent_lch.c,
        h: accent_lch.h,
    });
    // Rich gradient fill ramp (`accent-hi` -> `accent-lo`) for primary buttons & hero CTAs,
    // contrast-locked to `accent-fg` so BOTH stops and `accent` itself always meet WCAG >= 4.55:1.
    let (accent_hi_lch, accent_lo_lch) = if dark {
        let fill_c = p_c.max(if primary_seed.c > 0.02 { 0.14 } else { 0.0 });
        let hi_l = (accent_lch.l + 0.05).clamp(0.64, 0.92);
        let lo_l = (hi_l - 0.10).max(0.50);
        (
            Lch {
                l: hi_l,
                c: fill_c,
                h: primary_seed.h,
            },
            Lch {
                l: lo_l,
                c: (fill_c * 1.04).min(0.28),
                h: primary_seed.h,
            },
        )
    } else {
        let hi_l = primary_seed.l.clamp(0.42, 0.56);
        let lo_l = (hi_l - 0.08).max(0.28);
        (
            Lch {
                l: hi_l,
                c: p_c,
                h: primary_seed.h,
            },
            Lch {
                l: lo_l,
                c: p_c,
                h: primary_seed.h,
            },
        )
    };
    let (accent_hi, accent_lo) = solve_gradient_for_fg(
        accent_hi_lch,
        accent_lo_lch,
        &accent_fg,
        &surface,
        4.55,
        0.09,
    );

    let (accent_ink, _) = solve_ink(
        Lch {
            l: if dark {
                accent_seed.l.clamp(0.74, 0.86)
            } else {
                accent_seed.l.clamp(0.36, 0.48)
            },
            c: a_c,
            h: accent_seed.h,
        },
        &grounds,
        5.2,
        dark,
    );
    let (focus, _) = solve_ink(
        Lch {
            l: if dark { 0.74 } else { 0.52 },
            c: a_c.max(0.14),
            h: accent_seed.h,
        },
        &[bg.clone(), surface_raised.clone()],
        3.2,
        dark,
    );

    put("accent", accent.clone());
    put("accent-fg", accent_fg);
    put("accent-hi", accent_hi);
    put("accent-lo", accent_lo);
    // The gilt edge of what is chosen: the accent's own metal.
    put(
        "accent-edge-hi",
        hex(Lch {
            l: if dark { 0.95 } else { 0.90 },
            c: p_c * 0.5,
            h: primary_seed.h,
        }),
    );
    put(
        "accent-edge-lo",
        hex(Lch {
            l: if dark { 0.46 } else { 0.42 },
            c: p_c * 0.8,
            h: primary_seed.h,
        }),
    );
    put("accent-hover", accent_hover);
    put("accent-active", accent_active);
    put(
        "accent-soft",
        with_alpha(&accent, if dark { 0.14 } else { 0.08 }),
    );
    put(
        "accent-surface",
        with_alpha(&accent, if dark { 0.18 } else { 0.12 }),
    );
    put(
        "accent-border",
        with_alpha(&accent, if dark { 0.42 } else { 0.34 }),
    );
    put("accent-ink", accent_ink);
    put("focus", focus);
    put(
        "shadow",
        if dark {
            "#000000".into()
        } else {
            n_at(0.16, 0.65)
        },
    );

    // 4. Status tonal ramps (danger, warn, success, info).
    let mut emit_status =
        |name: &str, seed: Lch, dark_hi_l: f32, dark_lo_l: f32| -> (String, String) {
            let sc = (seed.c * accent_boost).clamp(0.10, 0.26);
            let (ink, _) = solve_ink(
                Lch {
                    l: if dark { 0.77 } else { 0.38 },
                    c: sc,
                    h: seed.h,
                },
                &grounds,
                5.8,
                dark,
            );
            let fg_on = solve_on_fill(&ink, &surface, seed, 4.55);
            let (hi_lch, lo_lch) = if dark {
                (
                    Lch {
                        l: dark_hi_l,
                        c: sc.max(0.18),
                        h: seed.h,
                    },
                    Lch {
                        l: dark_lo_l,
                        c: sc.max(0.18),
                        h: seed.h,
                    },
                )
            } else {
                (
                    Lch {
                        l: 0.52,
                        c: sc.max(0.16),
                        h: seed.h,
                    },
                    Lch {
                        l: 0.44,
                        c: sc.max(0.16),
                        h: seed.h,
                    },
                )
            };
            let (hi, lo, danger_fill_fg) = if name == "danger" {
                let (h, l, dfg) = solve_gradient_fg(hi_lch, lo_lch, &surface, seed, 4.55);
                (h, l, Some(dfg))
            } else {
                let (h, l) = solve_gradient_for_fg(hi_lch, lo_lch, &fg_on, &surface, 4.55, 0.09);
                (h, l, None)
            };
            put(name, ink.clone());
            put(&format!("{name}-fg"), fg_on.clone());
            put(&format!("{name}-hi"), hi);
            put(&format!("{name}-lo"), lo);
            if let Some(dfg) = danger_fill_fg {
                put("danger-fill-fg", dfg);
            }
            put(
                &format!("{name}-surface"),
                with_alpha(&ink, if dark { 0.18 } else { 0.12 }),
            );
            put(
                &format!("{name}-border"),
                with_alpha(&ink, if dark { 0.42 } else { 0.36 }),
            );
            (ink, fg_on)
        };

    // Serious crimson danger in dark mode (hi=0.54, lo=0.45 -> crisp white text, non-pastel!)
    let (danger_col, danger_fg_col) = emit_status("danger", danger_seed, 0.54, 0.45);
    let (warn_col, warn_fg_col) = emit_status("warn", warn_seed, 0.72, 0.62);
    let (success_col, success_fg_col) = emit_status("success", success_seed, 0.62, 0.52);
    let (info_col, info_fg_col) = emit_status("info", info_seed, 0.64, 0.54);

    // 5. Award metals (gold, silver, bronze) — full contrast-verified ramps.
    let mut emit_metal = |name: &str, l_light: f32, l_dark: f32, c: f32, h: f32| {
        let base_lch = Lch {
            l: if dark { l_dark } else { l_light },
            c,
            h,
        };
        let (col, _) = solve_ink(base_lch, &grounds, 4.6, dark);
        let col_lch = lch(&col).unwrap_or(base_lch);
        let fg_on = solve_on_fill(&col, &surface, col_lch, 4.55);
        let hi = hex(Lch {
            l: (col_lch.l + if dark { 0.10 } else { 0.12 }).clamp(0.2, 0.96),
            c: (col_lch.c * 0.9).min(0.18),
            h: col_lch.h,
        });
        put(name, col.clone());
        put(&format!("{name}-fg"), fg_on);
        put(&format!("{name}-hi"), hi);
        put(
            &format!("{name}-surface"),
            with_alpha(&col, if dark { 0.18 } else { 0.14 }),
        );
        put(
            &format!("{name}-border"),
            with_alpha(&col, if dark { 0.40 } else { 0.36 }),
        );
    };
    emit_metal("gold", 0.48, 0.85, 0.14, 82.0);
    emit_metal("silver", 0.45, 0.86, 0.018, 252.0);
    emit_metal("bronze", 0.46, 0.76, 0.11, 52.0);

    // Vivid theme-harmonized fill roles for bars, badges and boss health.
    let gold_fill = hex(Lch {
        l: 0.80,
        c: (0.17 * accent_boost).clamp(0.14, 0.22),
        h: 82.0,
    });
    put("gold-fill", gold_fill);

    let boss_c = (danger_seed.c * accent_boost).clamp(0.18, 0.26);
    let boss_hi = hex(Lch {
        l: 0.56,
        c: boss_c,
        h: danger_seed.h,
    });
    let boss_lo = hex(Lch {
        l: 0.42,
        c: boss_c,
        h: danger_seed.h,
    });
    put("boss-hi", boss_hi.clone());
    put("boss-lo", boss_lo);
    put(
        "boss-fill-fg",
        solve_on_fill(&boss_hi, &surface, danger_seed, 4.55),
    );

    // 6. Rarity & game resource roles.
    let xp_lch = Lch {
        l: if dark { 0.78 } else { 0.42 },
        c: 0.19,
        h: 304.0,
    };
    let (xp, _) = solve_ink(xp_lch, &grounds, 5.2, dark);
    let xp_fg = solve_on_fill(&xp, &surface, xp_lch, 4.55);
    put("xp", xp.clone());
    put("epic", xp.clone());
    put("epic-fg", xp_fg);
    put(
        "epic-hi",
        hex(Lch {
            l: if dark { 0.86 } else { 0.54 },
            c: 0.15,
            h: 304.0,
        }),
    );
    let common = fg_muted;
    let common_fg = solve_on_fill(
        &common,
        &surface,
        Lch {
            l: 0.5,
            c: 0.01,
            h: nh,
        },
        4.55,
    );
    put("common", common);
    put("common-fg", common_fg);
    put("uncommon", success_col);
    put("uncommon-fg", success_fg_col);
    put("rare", info_col);
    put("rare-fg", info_fg_col);
    put("legendary", warn_col);
    put("legendary-fg", warn_fg_col);
    put("mythic", danger_col);
    put("mythic-fg", danger_fg_col);
    let health_c = (success_seed.c * accent_boost).clamp(0.14, 0.24);
    put(
        "health",
        hex(Lch {
            l: if dark { 0.54 } else { 0.48 },
            c: health_c,
            h: success_seed.h,
        }),
    );
    put(
        "health-hi",
        hex(Lch {
            l: 0.64,
            c: health_c,
            h: success_seed.h,
        }),
    );
    put(
        "health-lo",
        hex(Lch {
            l: 0.44,
            c: health_c,
            h: success_seed.h,
        }),
    );
    let mana_h = if (210.0..=275.0).contains(&info_seed.h) {
        info_seed.h
    } else {
        252.0
    };
    let mana_c = (info_seed.c * accent_boost).clamp(0.15, 0.24);
    put(
        "mana",
        hex(Lch {
            l: if dark { 0.54 } else { 0.46 },
            c: mana_c,
            h: mana_h,
        }),
    );
    put(
        "mana-hi",
        hex(Lch {
            l: 0.66,
            c: mana_c,
            h: mana_h,
        }),
    );
    put(
        "mana-lo",
        hex(Lch {
            l: 0.44,
            c: mana_c,
            h: mana_h,
        }),
    );

    // 7. Okabe-Ito 8-team colour-vision-safe palette (replaces 1,400-char CSS clamp hacks!).
    const OKABE_HUES: [f32; 6] = [256.0, 28.0, 174.0, 74.0, 304.0, 344.0];
    let mut start_idx = 0usize;
    let mut best_dist = 360.0f32;
    for (idx, &h) in OKABE_HUES.iter().enumerate() {
        let d = (team_seed.h - h).abs();
        let d = d.min(360.0 - d);
        if d < best_dist {
            best_dist = d;
            start_idx = idx;
        }
    }
    for i in 0..6 {
        let h = OKABE_HUES[(start_idx + i) % 6];
        let base_l = if dark {
            if i % 2 == 0 { 0.78 } else { 0.86 }
        } else if i % 2 == 0 {
            0.44
        } else {
            0.38
        };
        let (team_col, _) = solve_ink(
            Lch {
                l: base_l,
                c: 0.18,
                h,
            },
            &grounds,
            4.6,
            dark,
        );
        put(&format!("team{}", i + 1), team_col);
    }
    let (t7, _) = solve_ink(
        Lch {
            l: if dark { 0.80 } else { 0.40 },
            c: 0.12,
            h: 62.0,
        },
        &grounds,
        4.6,
        dark,
    );
    let (t8, _) = solve_ink(
        Lch {
            l: if dark { 0.82 } else { 0.42 },
            c: 0.11,
            h: 152.0,
        },
        &grounds,
        4.6,
        dark,
    );
    put("team7", t7);
    put("team8", t8);

    // 8. Combat HUD roles (driven by `hud_seed` + luminous fills + contrast-verified `-ink` & `-fg` pairs).
    let hud_c = (hud_seed.c * accent_boost).clamp(0.06, 0.28);
    let hud_accent = hex(Lch {
        l: if dark {
            hud_seed.l.clamp(0.68, 0.84)
        } else {
            hud_seed.l.clamp(0.42, 0.56)
        },
        c: hud_c,
        h: hud_seed.h,
    });
    let hud_accent_lch = lch(&hud_accent).unwrap_or(hud_seed);
    let hud_accent_fg = solve_on_fill(&hud_accent, &surface, hud_accent_lch, 4.55);
    let (hud_accent_ink, _) = solve_ink(
        Lch {
            l: if dark { 0.78 } else { 0.40 },
            c: hud_c,
            h: hud_seed.h,
        },
        &grounds,
        4.6,
        dark,
    );
    put("hud-accent", hud_accent.clone());
    put("hud-accent-fg", hud_accent_fg);
    put(
        "hud-accent-hi",
        hex(Lch {
            l: (hud_accent_lch.l + 0.08).clamp(0.25, 0.94),
            c: hud_c,
            h: hud_seed.h,
        }),
    );
    put(
        "hud-accent-lo",
        hex(Lch {
            l: (hud_accent_lch.l - 0.10).clamp(0.20, 0.84),
            c: hud_c,
            h: hud_seed.h,
        }),
    );
    put("hud-accent-ink", hud_accent_ink);
    put(
        "hud-accent-surface",
        with_alpha(&hud_accent, if dark { 0.20 } else { 0.14 }),
    );
    put(
        "hud-accent-border",
        with_alpha(&hud_accent, if dark { 0.48 } else { 0.38 }),
    );

    let hud_roles = [
        ("foe", "#ff4d5e"),
        ("ally", "#4fd8ff"),
        ("boon", "#55e39a"),
        ("fever", "#ff3d8a"),
        ("late", "#ff8c46"),
    ];
    for (name, raw) in hud_roles {
        let c = lch(raw).unwrap();
        put(name, raw.to_owned());
        if matches!(name, "foe" | "boon" | "fever") {
            put(&format!("{name}-fg"), solve_on_fill(raw, &surface, c, 4.55));
        }
        let (ink, _) = solve_ink(c, &grounds, 4.6, dark);
        put(&format!("{name}-ink"), ink);
    }
    put("critical", "#dc2638".into());
    put("critical-fg", "#ffffff".into());
    put("minimap", n_alpha(0.18, 0.8, 0.62));
    put(
        "minimap-edge",
        with_alpha(&hud_accent, if dark { 0.24 } else { 0.22 }),
    );
    put("slot-selected-edge", with_alpha(&accent, 0.82));

    // 9. Stage roles (cinematic dark backdrops over live scenes).
    put("stage", n_at(0.12, 0.85));
    put("stage-surface", n_at(0.19, 0.90));
    put("stage-raised", n_at(0.24, 0.90));
    put("stage-border", n_at(0.32, 0.90));
    put("stage-fg", n_at(0.96, 0.25));
    put("stage-muted", n_at(0.81, 0.35));
    put("stage-danger", "#ff858d".into());

    // 10. Emitted FX (HDR-ready luminous OKLCH), theme-harmonized toned game icons, and rhythm chart tiers.
    let icon_c = |base: f32| (base * accent_boost).clamp(0.06, 0.24);
    put(
        "icon-gold",
        hex(Lch {
            l: 0.81,
            c: icon_c(0.15),
            h: 82.0,
        }),
    );
    put(
        "icon-red",
        hex(Lch {
            l: 0.56,
            c: icon_c(0.19),
            h: danger_seed.h,
        }),
    );
    put(
        "icon-blue",
        hex(Lch {
            l: 0.62,
            c: icon_c(0.15),
            h: mana_h,
        }),
    );
    put(
        "icon-green",
        hex(Lch {
            l: 0.68,
            c: icon_c(0.16),
            h: success_seed.h,
        }),
    );
    put(
        "icon-purple",
        hex(Lch {
            l: 0.60,
            c: icon_c(0.17),
            h: xp_lch.h,
        }),
    );
    put(
        "icon-orange",
        hex(Lch {
            l: 0.70,
            c: icon_c(0.16),
            h: warn_seed.h,
        }),
    );
    put("icon-steel", n_at(0.73, 0.35));
    put(
        "icon-wood",
        hex(Lch {
            l: 0.52,
            c: icon_c(0.09),
            h: 52.0,
        }),
    );
    put(
        "icon-glass",
        hex(Lch {
            l: 0.90,
            c: 0.024,
            h: info_seed.h,
        }),
    );
    put("icon-outline", n_at(0.10, 0.80));
    put("icon-shadow", n_alpha(0.06, 0.80, 0.45));
    put("icon-shade", n_alpha(0.08, 0.60, 0.28));
    put("icon-gloss", "#ffffff38".into());
    put("icon-mark", n_at(0.95, 0.30));

    put(
        "fx-gold",
        hex(Lch {
            l: 0.86,
            c: (0.17 * accent_boost).clamp(0.14, 0.22),
            h: 84.0,
        }),
    );
    put(
        "fx-spark",
        hex(Lch {
            l: 0.95,
            c: 0.07,
            h: 92.0,
        }),
    );
    put("fx-common", n_at(0.90, 0.28));
    put(
        "fx-uncommon",
        hex(Lch {
            l: 0.84,
            c: (0.17 * accent_boost).clamp(0.14, 0.22),
            h: success_seed.h,
        }),
    );
    put(
        "fx-rare",
        hex(Lch {
            l: 0.82,
            c: (0.16 * accent_boost).clamp(0.13, 0.22),
            h: info_seed.h,
        }),
    );
    put(
        "fx-epic",
        hex(Lch {
            l: 0.78,
            c: (0.19 * accent_boost).clamp(0.15, 0.24),
            h: xp_lch.h,
        }),
    );
    put(
        "fx-legendary",
        hex(Lch {
            l: 0.86,
            c: (0.17 * accent_boost).clamp(0.14, 0.22),
            h: warn_seed.h,
        }),
    );
    put(
        "fx-mythic",
        hex(Lch {
            l: 0.74,
            c: (0.21 * accent_boost).clamp(0.16, 0.26),
            h: danger_seed.h,
        }),
    );
    put("fx-sheen", "#ffffffcc".into());

    for (k, v) in [
        ("chart-easy", "#15803d"),
        ("chart-normal", "#0369a1"),
        ("chart-hard", "#b45309"),
        ("chart-expert", "#be185d"),
        ("chart-master", "#6d28d9"),
        ("chart-easy-fg", "#ffffff"),
        ("chart-normal-fg", "#ffffff"),
        ("chart-hard-fg", "#ffffff"),
        ("chart-expert-fg", "#ffffff"),
        ("chart-master-fg", "#ffffff"),
    ] {
        put(k, v.to_owned());
    }

    // 11. Stage inks: the status, rarity and team inks as the dark tone solves
    // them, so type over the scene keeps its meaning's colour in a light palette.
    let dark_tone = (!dark).then(|| generate_palette(spec, true));
    for name in STAGE_INKS {
        let ink = dark_tone.as_ref().unwrap_or(&out).get(name).cloned();
        if let Some(ink) = ink {
            out.insert(format!("stage-{name}"), ink);
        }
    }

    out
}

/// The ink roles that have a `stage-` twin: the role as the dark tone solves
/// it, whatever the palette's tone.
pub const STAGE_INKS: [&str; 18] = [
    "success",
    "warn",
    "info",
    "gold",
    "common",
    "uncommon",
    "rare",
    "epic",
    "legendary",
    "mythic",
    "team1",
    "team2",
    "team3",
    "team4",
    "team5",
    "team6",
    "team7",
    "team8",
];

/// Derive both the contrast-verified base palette and its `prefers-contrast: more`
/// ink overrides from structured seed pairs, variant, neutral chroma cap, and tone.
pub fn palette_from_seeds(
    seeds: &[(String, String)],
    variant: ColorVariant,
    neutral_chroma: Option<f32>,
    dark: bool,
) -> (Map<String, Value>, Map<String, Value>) {
    let get = |name: &str| {
        seeds
            .iter()
            .rev()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.trim())
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
    };
    let spec = PaletteSpec {
        primary: get("primary"),
        accent: get("accent"),
        neutral: get("neutral"),
        danger: get("danger"),
        warn: get("warn"),
        success: get("success"),
        info: get("info"),
        team: get("team"),
        hud: get("hud"),
        variant,
        neutral_chroma,
    };
    let palette = generate_palette(&spec, dark);
    let mut colors = palette.clone();
    solve_pairs(&palette, dark, &mut colors);
    let mut more = Map::new();
    solve_inks(&colors, &[], dark, &mut more, true);
    (colors, more)
}

/// The palette, dark or light (`dark`), from `--seed-*` CSS (used by
/// `Pack::new` and `design::colors` whenever a game or pack supplies seed
/// overrides).
pub fn palette_from_seed_css(seeds_css: &str, dark: bool) -> Map<String, Value> {
    let t = crate::tokens::Tokens::parse(seeds_css);
    {
        let get = |name: &str| {
            t.get(&format!("--seed-{name}"))
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
        };
        let spec = PaletteSpec {
            primary: get("primary"),
            accent: get("accent"),
            neutral: get("neutral"),
            danger: get("danger"),
            warn: get("warn"),
            success: get("success"),
            info: get("info"),
            team: get("team"),
            hud: get("hud"),
            variant: get("variant")
                .as_deref()
                .map(ColorVariant::parse)
                .unwrap_or_default(),
            neutral_chroma: get("neutral-chroma").and_then(|s| s.parse::<f32>().ok()),
        };
        generate_palette(&spec, dark)
    }
}

/// The ink roles the solver holds on every ground, with their ratio.
pub const INKS: [(&str, f32); 28] = [
    ("fg", 4.5),
    ("fg-muted", 4.5),
    ("fg-subtle", 3.0),
    ("accent", 4.5),
    ("accent-ink", 4.5),
    ("danger", 4.5),
    ("warn", 4.5),
    ("success", 4.5),
    ("info", 4.5),
    ("gold", 4.5),
    ("gold-hi", 3.0),
    ("silver", 4.5),
    ("bronze", 4.5),
    ("xp", 4.5),
    ("common", 4.5),
    ("uncommon", 4.5),
    ("rare", 4.5),
    ("epic", 4.5),
    ("legendary", 4.5),
    ("mythic", 4.5),
    ("hud-accent-ink", 4.5),
    ("foe-ink", 4.5),
    ("ally-ink", 4.5),
    ("boon-ink", 4.5),
    ("fever-ink", 4.5),
    ("late-ink", 4.5),
    ("team1", 4.5),
    ("epic-hi", 3.0),
];

/// Each ink role ([`INKS`]) held at its ratio on every ground of the
/// palette (with translucent surfaces properly composited over their real
/// underlay instead of stripping alpha!). Preserves subtle tinted ink
/// character while guaranteeing >= 4.5:1 (body) / >= 3:1 (large).
pub(super) fn solve_inks(
    design: &Map<String, Value>,
    art: &[String],
    dark: bool,
    colors: &mut Map<String, Value>,
    more: bool,
) {
    const OPAQUE_SURFACES: [&str; 8] = [
        "bg",
        "bg-subtle",
        "surface",
        "surface-raised",
        "layer-1",
        "layer-2",
        "layer-3",
        "layer-4",
    ];
    const TRANSLUCENT_SURFACES: [&str; 5] =
        ["glass-hi", "glass-lo", "plate-hi", "plate-lo", "well"];

    for (role, ratio) in INKS {
        let ratio = match (more, ratio >= 4.5) {
            (false, _) => ratio,
            (true, true) => 7.0,
            (true, false) => 4.5,
        };
        let get = |k: &str| {
            colors
                .get(k)
                .or_else(|| design.get(k))
                .and_then(Value::as_str)
        };
        let Some(have) = get(role) else {
            continue;
        };
        let bg = get("bg")
            .unwrap_or(if dark { "#090d16" } else { "#eaeff7" })
            .to_owned();
        let mut grounds = art.to_vec();
        for s in OPAQUE_SURFACES.into_iter().chain(TRANSLUCENT_SURFACES) {
            if let Some(g) = get(s) {
                grounds.push(composite_over(g, &bg));
            }
        }
        let effective_have = composite_over(have, &bg);
        let Ok(start) = lch(&effective_have) else {
            continue;
        };
        let worst_start = grounds
            .iter()
            .map(|g| contrast(&effective_have, g))
            .fold(f32::MAX, f32::min);
        if worst_start < ratio {
            let (solved, _) = solve_ink(start, &grounds, ratio, dark);
            colors.insert(role.to_owned(), json!(solved));
        }
    }
}

/// The high-contrast inks (`solve_inks` with `more`) as the pack's
/// `contrast` layer, over any it had.
pub(super) fn set_more(pack: &mut Map<String, Value>, more: Map<String, Value>) {
    if more.is_empty() {
        return;
    }
    let c = pack
        .entry("contrast")
        .or_insert_with(|| json!({}))
        .as_object_mut()
        .and_then(|c| {
            c.entry("colors")
                .or_insert_with(|| json!({}))
                .as_object_mut()
        });
    if let Some(c) = c {
        c.extend(more);
    }
}

/// Each `<role>-fg` on its own fill (`text-accent-fg` on `bg-accent`): held at
/// 4.5:1 with alpha-aware compositing over the palette's surface underlay.
pub(super) fn solve_pairs(
    design: &Map<String, Value>,
    dark: bool,
    colors: &mut Map<String, Value>,
) {
    let pairs: Vec<String> = design
        .keys()
        .filter(|k| {
            k.strip_suffix("-fg")
                .is_some_and(|g| design.contains_key(g))
        })
        .cloned()
        .collect();
    for role in pairs {
        let ground = &role[..role.len() - 3];
        let get = |k: &str| {
            colors
                .get(k)
                .or_else(|| design.get(k))
                .and_then(Value::as_str)
        };
        let (Some(have), Some(fill)) = (get(&role), get(ground)) else {
            continue;
        };
        let underlay = get("surface").unwrap_or(if dark { "#131b2c" } else { "#f6f8fc" });
        let eff_fill = composite_over(fill, underlay);
        let eff_have = composite_over(have, &eff_fill);
        if contrast(&eff_have, &eff_fill) < 4.5 {
            let hint = lch(&eff_fill).unwrap_or(Lch {
                l: 0.5,
                c: 0.0,
                h: 0.0,
            });
            let fixed = solve_on_fill(&eff_fill, underlay, hint, 4.55);
            colors.insert(role, json!(fixed));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hud_seed_uncapped_neutral_chroma_and_harmonized_roles() {
        let base = generate_palette(
            &PaletteSpec {
                primary: Some("#36f1ff".into()),
                neutral: Some("#1c2cc8".into()),
                hud: Some("#ff40a0".into()),
                danger: Some("#ff2e4c".into()),
                success: Some("#28d984".into()),
                info: Some("#22aaff".into()),
                variant: ColorVariant::Vibrant,
                neutral_chroma: Some(0.24),
                ..PaletteSpec::default()
            },
            true,
        );
        let alt_hud = generate_palette(
            &PaletteSpec {
                primary: Some("#36f1ff".into()),
                neutral: Some("#1c2cc8".into()),
                hud: Some("#38e870".into()),
                danger: Some("#ff8822".into()),
                success: Some("#88e022".into()),
                info: Some("#5566ff".into()),
                variant: ColorVariant::Vibrant,
                neutral_chroma: Some(0.02),
                ..PaletteSpec::default()
            },
            true,
        );

        // `hud` seed drives `hud-accent` and `minimap-edge` independently of `primary`.
        let hud_a = base["hud-accent"].as_str().unwrap();
        let hud_b = alt_hud["hud-accent"].as_str().unwrap();
        assert_ne!(hud_a, hud_b);
        assert_ne!(
            base["minimap-edge"].as_str().unwrap(),
            alt_hud["minimap-edge"].as_str().unwrap()
        );
        for key in [
            "hud-accent",
            "hud-accent-fg",
            "hud-accent-hi",
            "hud-accent-lo",
            "hud-accent-ink",
            "hud-accent-surface",
            "hud-accent-border",
            "health",
            "health-hi",
            "health-lo",
            "mana",
            "mana-hi",
            "mana-lo",
        ] {
            assert!(base.contains_key(key), "missing palette key `{key}`");
        }

        // Uncapped neutralChroma > 0.14 yields visibly richer neutral surface chroma than 0.02.
        let rich_c = lch(base["layer-2"].as_str().unwrap()).unwrap().c;
        let low_c = lch(alt_hud["layer-2"].as_str().unwrap()).unwrap().c;
        assert!(
            rich_c > 0.14 && rich_c > low_c * 3.0,
            "expected uncapped neutral surface chroma > 0.14 (got rich={rich_c}, low={low_c})"
        );

        // Game bar & icon & FX roles follow their theme seeds rather than static hexes.
        assert_ne!(base["boss-hi"], alt_hud["boss-hi"]);
        assert_ne!(base["health"], alt_hud["health"]);
        assert_ne!(base["mana"], alt_hud["mana"]);
        assert_ne!(base["icon-red"], alt_hud["icon-red"]);
        assert_ne!(base["fx-mythic"], alt_hud["fx-mythic"]);
    }
}

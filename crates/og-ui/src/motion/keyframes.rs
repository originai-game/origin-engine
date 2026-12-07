//! Built-in keyframe animations (`animate-*`) and cubic-bezier sampling.

use super::*;
#[cfg(feature = "source")]
use og_core::reflect::source::schemars::JsonSchema;
use serde::{Deserialize, Serialize};

fn default_one() -> f32 {
    1.0
}

/// One stop of an authored multi-stop keyframe animation (`PackInput::keyframes`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "source", derive(JsonSchema))]
#[cfg_attr(
    feature = "source",
    schemars(crate = "og_core::reflect::source::schemars")
)]
#[serde(deny_unknown_fields)]
pub struct KeyframeStop {
    /// Progress along the cycle (`0.0..=1.0`).
    pub at: f32,
    #[serde(default)]
    pub tx: f32,
    #[serde(default)]
    pub ty: f32,
    #[serde(default = "default_one")]
    pub sx: f32,
    #[serde(default = "default_one")]
    pub sy: f32,
    /// Rotation in radians.
    #[serde(default)]
    pub rot: f32,
    #[serde(default = "default_one")]
    pub opacity: f32,
    #[serde(default)]
    pub glow: f32,
}

impl Default for KeyframeStop {
    fn default() -> Self {
        Self {
            at: 0.0,
            tx: 0.0,
            ty: 0.0,
            sx: 1.0,
            sy: 1.0,
            rot: 0.0,
            opacity: 1.0,
            glow: 0.0,
        }
    }
}

/// A built-in or pack-defined keyframe animation (`animate-*`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Keyframes {
    /// Tailwind's: one turn clockwise.
    Spin,
    /// Tailwind's: scales to 2× and fades out.
    Ping,
    /// Tailwind's: fades to half opacity and back.
    Pulse,
    /// Tailwind's: jumps up a quarter of its height and lands.
    Bounce,
    /// Ours: in from opacity 0 at 0.9× on a spring.
    Pop,
    /// Ours: in from opacity 0 at 1.4×.
    Stamp,
    /// Ours: in from opacity 0 at 0.2×, overshoots to 1.25× and settles.
    Zoom,
    /// Ours: fades to transparent without moving, then stays out.
    FadeOut,
    /// Ours: from 1.15× back to its size.
    Beat,
    /// Ours: settles from 1.4×, then rises 48 px and fades out, and stays
    /// out (a floating number).
    Float,
    /// Ours: sweeps across from -100% to 420% of its width.
    Shimmer,
    /// Ours: in from opacity 0, rising from 12 px below (a list's row).
    Rise,
    /// Ours: gathers to 1.08× over its first 40% (eased in, the charge),
    /// jumps to 1.15× and settles back to its size (the burst's pop).
    Charge,
    /// Ours: swells to 1.08× and back once (a control that became ready).
    Nudge,
    /// Ours: swells to 1.05× and back, forever (a call to action waiting
    /// on a tap: a claimable reward, a recommended button).
    Breathe,
    /// Ours: damped horizontal shake (hit reaction, denied input, low-ammo).
    Shake,
    /// Ours: brief opacity flash that decays to 0 and stays out (damage / hit flash overlay).
    Flash,
    /// Ours: one-shot hit-flash cue that brightens fill/border/ink toward white and recovers.
    CueFlash,
    /// Ours: brief kickback and springy recovery (shot / strike feedback).
    Recoil,
    /// Ours: bursts in from 0.4× past its size, is thrown up (and to the
    /// left at -1, the right at 1) and falls back under gravity, shrinking
    /// and fading as it falls, and stays out (a hit's number).
    Toss(i8),
    /// Pack-authored multi-stop keyframe track by table index.
    Custom(u32),
}

/// `animate-*` and how it is timed (the class resolver's presets, or
/// `animation-*`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loop {
    pub keyframes: Keyframes,
    /// Seconds per iteration.
    pub duration: f32,
    /// Seconds before it starts; it holds its first pose meanwhile.
    pub delay: f32,
    /// Cubic Bézier over each keyframe segment; `Bounce` keeps its own.
    pub ease: [f32; 4],
    /// `None` repeats forever.
    pub iterations: Option<u32>,
    /// Theme-driven peak amplitude (`scale-*` for Breathe/Float/Beat,
    /// `opacity-flash` for Flash); 0 uses the keyframe's default.
    pub peak: f32,
    /// Ping-pong direction (`animate-alternate`): odd iterations play in reverse.
    pub alternate: bool,
}

impl Loop {
    /// One-shot juice cue preset for the `cue` host prop (`shake`, `flash`,
    /// `recoil`, `beat`, `nudge`, `stamp`, `pop`).
    pub fn cue(name: &str) -> Option<Loop> {
        let ease_out = [0.16, 1.0, 0.3, 1.0];
        let ease_snap = [0.22, 1.0, 0.36, 1.0];
        let (keyframes, duration, ease) = match name {
            "shake" => (Keyframes::Shake, 0.28, ease_snap),
            "flash" => (Keyframes::CueFlash, 0.18, ease_out),
            "recoil" => (Keyframes::Recoil, 0.20, ease_snap),
            "beat" => (Keyframes::Beat, 0.22, ease_snap),
            "nudge" => (Keyframes::Nudge, 0.26, [0.25, 0.1, 0.25, 1.0]),
            "stamp" => (Keyframes::Stamp, 0.24, ease_out),
            "pop" => (Keyframes::Pop, 0.22, ease_out),
            _ => return None,
        };
        Some(Loop {
            keyframes,
            duration,
            delay: 0.0,
            ease,
            iterations: Some(1),
            peak: 0.0,
            alternate: false,
        })
    }
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub(super) fn bezier(e: [f32; 4], x: f32) -> f32 {
    Easing::cubic(e[0], e[1], e[2], e[3]).eval(x.clamp(0.0, 1.0))
}

/// The keyframes' pose `elapsed` seconds after they started, over `s`:
/// whether they still play, and whether they hold a pose at all. Reduced
/// motion keeps the opacity and drops the movement.
pub(super) fn pose(
    lp: &Loop,
    elapsed: f64,
    s: &mut Skin,
    size: [f32; 2],
    reduced: bool,
    custom: &[Vec<KeyframeStop>],
) -> (bool, bool) {
    use Keyframes as K;
    let e = (elapsed - lp.delay as f64).max(0.0);
    let n = e / lp.duration.max(1e-3) as f64;
    let (raw_p, iter_idx, playing) = match lp.iterations {
        Some(k) if n >= k as f64 => (1.0, k.saturating_sub(1), false),
        _ => (n.fract() as f32, n.floor().max(0.0) as u32, true),
    };
    let p = if lp.alternate && (iter_idx & 1) == 1 {
        1.0 - raw_p
    } else {
        raw_p
    };
    // Pops, stamps, beats, shakes and recoils end where they rest;
    // floats and flashes stay faded out.
    if !playing && !matches!(lp.keyframes, K::Float | K::Flash | K::FadeOut | K::Toss(_)) {
        return (false, false);
    }
    let ez = |x: f32| bezier(lp.ease, x);
    let mut scale_x = 1.0f32;
    let mut scale_y = 1.0f32;
    let mut scale = 1.0f32;
    let mut shift = [0.0f32; 2];
    let mut turn = 0.0f32;
    let o = &mut s.opacity;
    let mut custom_opacity_changes = false;
    match lp.keyframes {
        K::Spin => turn = std::f32::consts::TAU * ez(p),
        K::Ping => {
            let q = ez((p / 0.75).min(1.0));
            scale = 1.0 + q;
            *o *= 1.0 - q;
        }
        K::Pulse => {
            let q = ez(if p < 0.5 { p * 2.0 } else { 2.0 - p * 2.0 });
            *o *= lerp(1.0, 0.5, q);
        }
        K::Bounce => {
            let q = if p < 0.5 {
                1.0 - bezier([0.8, 0.0, 1.0, 1.0], p * 2.0)
            } else {
                bezier([0.0, 0.0, 0.2, 1.0], p * 2.0 - 1.0)
            };
            shift[1] = -0.25 * size[1] * q;
        }
        K::Pop => {
            let q = ez(p);
            *o *= q.clamp(0.0, 1.0);
            scale = lerp(0.9, 1.0, q);
        }
        K::Stamp => {
            let q = ez(p);
            *o *= q;
            scale = lerp(1.4, 1.0, q);
        }
        K::Zoom => {
            *o *= ez((p / 0.2).min(1.0));
            scale = if p < 0.55 {
                lerp(0.2, 1.25, ez(p / 0.55))
            } else {
                lerp(1.25, 1.0, ez((p - 0.55) / 0.45))
            };
        }
        K::FadeOut => *o *= 1.0 - ez(p),
        K::Beat => {
            let peak = if lp.peak > 0.0 { lp.peak } else { 1.15 };
            scale = lerp(peak, 1.0, ez(p));
        }
        K::Float => {
            if p < 0.2 {
                let peak = if lp.peak > 0.0 { lp.peak } else { 1.4 };
                scale = lerp(peak, 1.0, ez(p / 0.2));
            } else {
                let q = ez((p - 0.2) / 0.8);
                shift[1] = -48.0 * q;
                *o *= 1.0 - q;
            }
        }
        K::Shimmer => shift[0] = size[0] * lerp(-1.0, 4.2, ez(p)),
        K::Nudge => scale = 1.0 + 0.08 * og_core::math::sin(std::f32::consts::PI * ez(p)),
        K::Breathe => {
            let peak = if lp.peak > 0.0 { lp.peak } else { 1.05 };
            scale = 1.0 + (peak - 1.0) * og_core::math::sin(std::f32::consts::PI * ez(p));
        }
        K::Rise => {
            let q = ez(p);
            *o *= q.clamp(0.0, 1.0);
            shift[1] = lerp(12.0, 0.0, q);
        }
        K::Charge => {
            scale = if p < 0.4 {
                let q = p / 0.4;
                lerp(1.0, 1.08, q * q)
            } else {
                lerp(1.15, 1.0, ez((p - 0.4) / 0.6))
            }
        }
        K::Shake => {
            let damp = (1.0 - p).max(0.0);
            shift[0] = 6.0 * damp * og_core::math::sin(p * 3.0 * std::f32::consts::TAU);
        }
        K::Flash => {
            let peak = if lp.peak > 0.0 { lp.peak } else { 0.6 };
            *o *= lerp(peak, 0.0, ez(p));
        }
        K::CueFlash => {
            let f = (1.0 - ez(p)).clamp(0.0, 1.0);
            let boost = f * 0.72;
            let flash_rgb = |c: &mut Rgba| {
                if c[3] > 0.0 {
                    c[0] = lerp(c[0], 1.0, boost);
                    c[1] = lerp(c[1], 1.0, boost);
                    c[2] = lerp(c[2], 1.0, boost);
                }
            };
            flash_rgb(&mut s.fill);
            if let Some(g) = &mut s.gradient {
                let n = usize::from(g.count).min(g.stops.len());
                for (_, col) in &mut g.stops[..n] {
                    flash_rgb(col);
                }
            }
            flash_rgb(&mut s.border_color);
            flash_rgb(&mut s.border_side);
            for col in &mut s.border_colors {
                flash_rgb(col);
            }
            flash_rgb(&mut s.ink);
            scale = 1.0 + 0.03 * f;
        }
        K::Toss(side) => {
            // The burst: in from small, past its size, back to it.
            let peak = if lp.peak > 0.0 { lp.peak } else { 1.5 };
            scale = if p < 0.1 {
                lerp(0.4, peak, p / 0.1)
            } else if p < 0.24 {
                lerp(peak, 1.0, ez((p - 0.1) / 0.14))
            } else {
                // It shrinks as it falls away.
                lerp(1.0, 0.82, ((p - 0.6) / 0.4).max(0.0))
            };
            *o *= (p / 0.06).min(1.0) * (1.0 - ((p - 0.68) / 0.32).clamp(0.0, 1.0));
            // The throw: it leaves upward at TOSS_UP px an animation and
            // gravity takes TOSS_FALL px back over it, so it tops out
            // before half way and ends below where it began; sideways at
            // a steady drift.
            const TOSS_UP: f32 = 260.0;
            const TOSS_FALL: f32 = 300.0;
            const TOSS_SIDE: f32 = 56.0;
            shift[1] = -TOSS_UP * p + TOSS_FALL * p * p;
            shift[0] = f32::from(side) * TOSS_SIDE * p;
        }
        K::Recoil => {
            if p < 0.25 {
                let q = ez(p / 0.25);
                scale = lerp(1.0, 0.92, q);
                shift[1] = lerp(0.0, 3.0, q);
            } else {
                let q = ez((p - 0.25) / 0.75);
                scale = lerp(0.92, 1.0, q);
                shift[1] = lerp(3.0, 0.0, q);
            }
        }
        K::Custom(idx) => {
            if let Some(stops) = custom.get(idx as usize)
                && !stops.is_empty()
            {
                let mut a = stops[0];
                let mut b = *stops.last().unwrap();
                for win in stops.windows(2) {
                    if p >= win[0].at && p <= win[1].at {
                        a = win[0];
                        b = win[1];
                        break;
                    }
                }
                if p <= stops[0].at {
                    a = stops[0];
                    b = stops[0];
                } else if p >= stops.last().unwrap().at {
                    a = *stops.last().unwrap();
                    b = a;
                }
                let span = (b.at - a.at).max(1e-6);
                let q = if (b.at - a.at).abs() <= 1e-6 {
                    0.0
                } else {
                    ez(((p - a.at) / span).clamp(0.0, 1.0))
                };
                shift[0] = lerp(a.tx, b.tx, q);
                shift[1] = lerp(a.ty, b.ty, q);
                scale_x = lerp(a.sx, b.sx, q);
                scale_y = lerp(a.sy, b.sy, q);
                turn = lerp(a.rot, b.rot, q);
                let op = lerp(a.opacity, b.opacity, q).clamp(0.0, 1.0);
                *o *= op;
                s.glow = (s.glow + lerp(a.glow, b.glow, q)).clamp(0.0, og_draw::paint::GLOW_MAX);
                custom_opacity_changes = stops
                    .iter()
                    .any(|st| (st.opacity - 1.0).abs() > 1e-3 || st.glow > 0.0);
            }
        }
    }
    if !reduced {
        let t = &mut s.transform;
        t.scale = [t.scale[0] * scale * scale_x, t.scale[1] * scale * scale_y];
        t.translate = [t.translate[0] + shift[0], t.translate[1] + shift[1]];
        t.rotate += turn;
        (playing, true)
    } else {
        // Under reduced motion, transform-only animations do nothing and
        // must not force continuous every-frame repaints.
        let opacity_only = custom_opacity_changes
            || matches!(
                lp.keyframes,
                K::Ping
                    | K::Pulse
                    | K::Pop
                    | K::Stamp
                    | K::Zoom
                    | K::FadeOut
                    | K::Float
                    | K::Toss(_)
                    | K::Rise
                    | K::Flash
                    | K::CueFlash
            );
        (playing && opacity_only, opacity_only)
    }
}

//! An eyeball's colour: the white, an iris of a person's own and its pupil,
//! laid out as the eyes' part has its uvs, the pupil in the middle.
use og_core::color::linear_to_srgb_f64;
use og_core::math::double::{atan2, exp, hypot};
use og_core::rng::Rng;
use std::f64::consts::TAU;

/// The radius of the iris in uv, and how deep it lies under the top of the
/// cornea, in its radii.
pub const IRIS: f64 = 0.165;
pub const IRIS_DEPTH: f64 = 0.35;
/// The texture's side.
pub const EYE_TEXELS: u32 = 512;

/// The pupil's radius, as a share of the iris's.
const PUPIL: f64 = 0.35;
/// Fibres round the iris.
const FIBRES: usize = 150;
/// The white, and what its rim turns to, linear.
const WHITE: [f64; 3] = [0.67, 0.6, 0.54];
const RIM: [f64; 3] = [0.6, 0.42, 0.34];
/// Irises: how many of the palest-skinned people have each, whether it is
/// brown, and its linear colour. Deep skin goes with the brown ones.
const IRISES: [(f64, bool, [f64; 3]); 6] = [
    (0.2, true, [0.045, 0.018, 0.008]),
    (0.3, true, [0.085, 0.038, 0.017]),
    (0.15, false, [0.105, 0.068, 0.032]),
    (0.1, false, [0.09, 0.105, 0.058]),
    (0.17, false, [0.085, 0.125, 0.17]),
    (0.08, false, [0.13, 0.15, 0.165]),
];
/// The skin tone from which on every iris is brown.
const BROWN: f64 = 0.6;

fn smooth(from: f64, to: f64, x: f64) -> f64 {
    let x = ((x - from) / (to - from)).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn mix(a: [f64; 3], b: [f64; 3], by: f64) -> [f64; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * by)
}

/// Whether the iris `rng` gives a person of skin tone `tone` is brown, and its
/// linear colour.
fn iris(rng: &mut Rng, tone: f64) -> (bool, [f64; 3]) {
    // Pale eyes thin out from ordinary fair skin on.
    let pale = 1.0 - smooth(0.2, BROWN, tone);
    let shares = IRISES.map(|(share, brown, _)| if brown { share } else { share * pale });
    let mut at = rng.next_f64() * shares.iter().sum::<f64>();
    let of = shares.iter().position(|s| {
        at -= s;
        at < 0.0
    });
    let light = rng.range(0.75, 1.2);
    let (_, brown, colour) = IRISES[of.unwrap_or(0)];
    (brown, colour.map(|x| x * light))
}

/// Paints the eyes of a person of skin tone `tone` (as `Skin::tone`), a square
/// of [`EYE_TEXELS`] RGBA8 sRGB, first row at the top.
pub fn eye(seed: u32, tone: f64) -> Vec<u8> {
    let mut rng = Rng::new(seed);
    let (brown, colour) = iris(&mut rng, tone);
    // How far a pale iris's middle is lighter and warmer: brown hides it.
    let glow = if brown { 0.0 } else { 1.0 };
    // Each fibre's lightness, and how far out the ring round the pupil goes.
    let mut round =
        |low: f64, high: f64| -> Vec<f64> { (0..FIBRES).map(|_| rng.range(low, high)).collect() };
    let (outer, inner) = (round(0.55, 1.45), round(0.6, 1.4));
    let reach = round(0.5, 0.68);
    let texel = |x: u32, y: u32| -> [f64; 3] {
        let at = |i: u32| (f64::from(i) + 0.5) / f64::from(EYE_TEXELS) - 0.5;
        let (u, v) = (at(x), at(y));
        let from = hypot(u, v);
        let r = from / IRIS;
        let white = mix(WHITE, RIM, smooth(0.2, 0.5, from));
        if r > 1.1 {
            return white;
        }
        let turn = (atan2(v, u) / TAU).rem_euclid(1.0) * FIBRES as f64;
        let (k, part) = (turn as usize % FIBRES, smooth(0.0, 1.0, turn.fract()));
        let near = |of: &[f64]| of[k] + (of[(k + 1) % FIBRES] - of[k]) * part;
        // Its edge is a dark ring.
        let middle = 1.0 - smooth(-0.08, 0.08, r - near(&reach));
        let fibre = near(&outer) * (1.0 - middle) + near(&inner) * middle;
        let warm = mix(colour, [0.2, 0.09, 0.03], 0.35 * middle * glow);
        let edge = 1.0 - 0.8 * exp(-((1.0 - r) / 0.12) * ((1.0 - r) / 0.12));
        let own = warm.map(|c| c * fibre * (1.0 + 0.5 * middle * glow) * edge);
        let own = mix([0.002; 3], own, smooth(PUPIL - 0.03, PUPIL + 0.03, r));
        mix(own, white, smooth(0.94, 1.08, r))
    };
    (0..EYE_TEXELS)
        .flat_map(|y| (0..EYE_TEXELS).map(move |x| (x, y)))
        .flat_map(|(x, y)| {
            let [r, g, b] =
                texel(x, y).map(|c| (linear_to_srgb_f64(c.clamp(0.0, 1.0)) * 255.0).round() as u8);
            [r, g, b, 255]
        })
        .collect()
}

//! A person's own skin, painted over the head's and the body's uv layouts:
//! colour, relief and finish.
//!
//! Skin is lit pigment. What light loses crossing it is a sum, in the
//! logarithm of colour, of melanin, blood and shade; the model carries how
//! those three and the relief vary over one real face, without her tone,
//! brows or hair. A person is that variation about a tone of their own, with
//! marks, lines and hair no other seed repeats.
mod body;
mod hair;
mod marks;
mod plane;

use super::Model;
use glam::{DVec2, DVec3, Vec3};
pub use hair::Hairline;
pub(super) use hair::strokes;
use og_core::math::double::{exp, ln, pow};
use og_core::noise::perlin2;
use og_core::rng::Rng;
use plane::{Plane, Regions};

/// One plane of a measured face: a value is `zero + step * byte`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Layer {
    pub bytes: Vec<u8>,
    pub step: f64,
    pub zero: f64,
}

impl Layer {
    /// The texels along one side of the square, if it is one that halves.
    pub(super) fn side(&self) -> Option<usize> {
        let side = self.bytes.len().isqrt();
        (side * side == self.bytes.len() && side.is_power_of_two()).then_some(side)
    }

    fn plane(&self) -> Plane {
        Plane {
            side: self.bytes.len().isqrt(),
            values: self
                .bytes
                .iter()
                .map(|&b| (self.zero + self.step * f64::from(b)) as f32)
                .collect(),
        }
    }
}

/// How a real face's skin varies about its own middle.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Donor {
    pub melanin: Layer,
    pub blood: Layer,
    /// What neither pigment explains: folds, nostrils, the lids' edge.
    pub shade: Layer,
    /// Metres off the shape.
    pub relief: Layer,
}

/// Whose skin to paint.
#[derive(Clone, Debug, PartialEq)]
pub struct Skin {
    /// 0 the palest to 1 the deepest.
    pub tone: f64,
    /// -1 pinkish to 1 yellowish at the same depth, 0 the middle.
    pub undertone: f64,
    /// How red the cheeks, nose and ears are, 0..1.
    pub flush: f64,
    /// How red the lips are, 0..1.
    pub lips: f64,
    /// 0..1 of the freckles a face carries at most.
    pub freckles: f64,
    pub moles: u32,
    /// 0 young to 1 old: lines, spots and an uneven tone.
    pub age: f64,
    /// Linear colour of the brows, the beard and the clipped hair.
    pub hair: [f64; 3],
    /// How full the brows are, 0..2; 1 an ordinary pair.
    pub brows: f64,
    /// How dense the clipped hair on the scalp is, 0..1.
    pub scalp: f64,
    /// Where the clipped hair ends.
    pub hairline: Hairline,
    /// How dense and long the stubble is, 0..1.
    pub beard: f64,
    pub seed: u32,
    /// The textures' side.
    pub texels: u32,
}

impl Default for Skin {
    fn default() -> Self {
        Self {
            tone: 0.2,
            undertone: 0.0,
            flush: 0.35,
            lips: 0.3,
            freckles: 0.0,
            moles: 2,
            age: 0.2,
            hair: [0.018, 0.012, 0.009],
            brows: 1.0,
            scalp: 0.8,
            hairline: Hairline::default(),
            beard: 0.0,
            seed: 1,
            texels: 2048,
        }
    }
}

/// The painted skin.
#[derive(Clone, Debug, PartialEq)]
pub struct Painted {
    pub side: u32,
    pub head: Maps,
    /// Everything below the head.
    pub body: Maps,
}

/// One surface's RGBA8 textures, first row at the top.
#[derive(Clone, Debug, PartialEq)]
pub struct Maps {
    pub colour: Vec<u8>,
    pub normal: Vec<u8>,
    /// Occlusion, roughness and metalness, as glTF packs them.
    pub finish: Vec<u8>,
}

impl Skin {
    /// The reason names the control out of range.
    pub fn check(&self) -> Result<(), String> {
        for (name, x, hi) in [
            ("tone", self.tone, 1.0),
            ("flush", self.flush, 1.0),
            ("lips", self.lips, 1.0),
            ("freckles", self.freckles, 1.0),
            ("moles", f64::from(self.moles), 40.0),
            ("age", self.age, 1.0),
            ("hair", self.hair[0], 1.0),
            ("hair", self.hair[1], 1.0),
            ("hair", self.hair[2], 1.0),
            ("brows", self.brows, 2.0),
            ("scalp", self.scalp, 1.0),
            ("beard", self.beard, 1.0),
        ] {
            if !(x >= 0.0 && x <= hi) {
                return Err(format!("skin.{name} {x} is outside 0..{hi}"));
            }
        }
        if !(-1.0..=1.0).contains(&self.undertone) {
            return Err(format!(
                "skin.undertone {} is outside -1..1",
                self.undertone
            ));
        }
        if !(self.texels.is_power_of_two() && (256..=4096).contains(&self.texels)) {
            let n = self.texels;
            return Err(format!(
                "skin.texels {n} is not a power of two in 256..4096"
            ));
        }
        Ok(())
    }
}

/// What a unit of each loses in red, green and blue.
const MELANIN: Vec3 = Vec3::new(0.329, 0.479, 0.812);
const BLOOD: Vec3 = Vec3::new(0.12, 0.80, 0.59);
const SHADE: Vec3 = Vec3::splat(0.577_35);
/// The palest and the deepest skin, as linear albedo.
const PALE: [f64; 3] = [0.62, 0.405, 0.30];
const DEEP: [f64; 3] = [0.070, 0.035, 0.021];
/// The way people of one lightness differ: what more the yellower lose. With
/// [`reach`], fitted to 2,096 people's cheeks in the International Skin
/// Spectra Archive (Lu et al. 2025, doi 10.6084/m9.figshare.28228571,
/// CC BY 4.0) less the 2.8 % the surface reflects.
const UNDERTONE: Vec3 = Vec3::new(0.048, -0.038, 0.16);
/// A pore is darker than the skin round it: melanin, blood and shade per
/// metre of relief, fitted to the face the layers are of.
const PORE: Vec3 = Vec3::new(-3200.0, -1300.0, -2870.0);
/// Metres one unit of uv spans on the face.
const SPAN: f64 = 0.62;
/// The mouth's lining inside the cheeks and, as gums and tongue are, under
/// and behind the tongue: as far as [`FLOOR`] metres from it.
const CHEEK: Vec3 = Vec3::new(0.055, 0.008, 0.009);
const FLESH: Vec3 = Vec3::new(0.45, 0.13, 0.12);
const FLOOR: f64 = 0.014;
/// The flush and lips of the face the layers are of.
const OWN_FLUSH: f32 = 0.3;
const OWN_LIPS: f32 = 0.3;

/// How many [`UNDERTONE`]s from the middle one person in twenty is beyond, at
/// each end: middling depths vary most, the deepest least.
fn reach(tone: f64) -> f64 {
    let off = (tone - 0.32) / 0.18;
    0.45 + 0.6 * exp(-off * off)
}

/// 0 below `from`, 1 above `to`, smooth between.
fn ramp(from: f32, to: f32, x: f32) -> f32 {
    let t = ((x - from) / (to - from)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Uneven by about 1 either way, in patches a `per`th of the texture wide.
fn uneven(seed: u32, at: DVec2, per: f64) -> f32 {
    3.0 * perlin2(seed, (at.x * per) as f32, (at.y * per) as f32)
}

/// The regions the paint follows.
struct Zones {
    lips: Plane,
    lining: Plane,
    /// The lining under and behind the tongue.
    floor: Plane,
    cheeks: Plane,
    nose: Plane,
    forehead: Plane,
    ears: Plane,
    face: Plane,
}

impl Zones {
    fn new(m: &Model) -> Self {
        let regions = Regions::new(m);
        let groups = &m.head_groups;
        let soft = |names: &[&str], sigma| {
            let any = names.iter().fold(0, |g, n| g | groups.mask(n));
            regions.soft(|t| groups.shared(t) & any != 0, sigma)
        };
        let at = |i: usize| m.template[m.head[i] as usize];
        let (sock, muscle) = (groups.mask("mouth_sock"), groups.mask("tongue"));
        let tongue: Vec<DVec3> = (0..m.head.len())
            .filter(|&i| groups.bits[i] & muscle != 0)
            .map(at)
            .collect();
        let by_tongue = |i: u32| {
            let p = at(i as usize);
            tongue
                .iter()
                .any(|q| p.distance_squared(*q) < FLOOR * FLOOR)
        };
        Self {
            lips: soft(&["upper_lip", "lower_lip"], 0.0025),
            lining: soft(&["mouth_sock"], 0.0025),
            floor: regions.soft(
                |t| groups.shared(t) & sock != 0 && t.iter().all(|&i| by_tongue(i)),
                0.0025,
            ),
            cheeks: soft(
                &[
                    "left_zygomatic_region",
                    "right_zygomatic_region",
                    "left_infraorbital_region",
                    "right_infraorbital_region",
                ],
                0.022,
            ),
            nose: soft(&["nose_region"], 0.016),
            forehead: soft(&["forehead_region"], 0.026),
            ears: soft(&["ears"], 0.01),
            face: soft(&["hockey_mask"], 0.012),
        }
    }
}

/// Paints `s` from a model that passed [`Model::check`].
pub fn skin(m: &Model, s: &Skin) -> Result<Painted, String> {
    s.check()?;
    let side = s.texels as usize;
    let rng = Rng::new(s.seed);
    let seed = |label: &str| rng.fork(label).seed();
    let zones = Zones::new(m);
    let marks = marks::marks(s, &zones, side, &rng);
    let hair = hair::hair(s, &zones, side, &rng);
    let [melanin, blood, shade, relief] = [
        &m.skin.melanin,
        &m.skin.blood,
        &m.skin.shade,
        &m.skin.relief,
    ]
    .map(|l| l.plane().no_finer_than(side));
    let soft_relief = relief.clone().no_finer_than(melanin.side);
    let [broad, patchy, fine, pores] = ["broad", "patchy", "fine", "pores"].map(seed);
    let (tone, age) = (s.tone as f32, s.age as f32);
    let base: Vec3 = DVec3::from_array(std::array::from_fn(|i| {
        -(ln(PALE[i]) * (1.0 - s.tone) + ln(DEEP[i]) * s.tone)
    }))
    .as_vec3();
    let base = base + UNDERTONE * (s.undertone * reach(s.tone)) as f32;
    let ink = DVec3::from_array(s.hair).as_vec3();
    let encode = Encode::new();

    let mut colour = vec![255u8; side * side * 4];
    let mut finish = vec![0u8; side * side * 4];
    let mut height = Plane::new(side);
    // The colour at the neck, which the body goes on from.
    let (mut neck, mut counted) = (DVec3::ZERO, 0.0);
    for i in 0..side * side {
        let at = DVec2::new((i % side) as f64 + 0.5, (i / side) as f64 + 0.5) / side as f64;
        let of = |p: &Plane| p.linear(at.x, at.y);
        let (lips, cheeks, nose) = (of(&zones.lips), of(&zones.cheeks), of(&zones.nose));
        let (ears, face) = (of(&zones.ears), of(&zones.face));
        let own = relief.cubic(at.x, at.y);
        let wide = uneven(broad, at, 14.0);
        let patch = uneven(patchy, at, 45.0);
        let crease = marks.creases.values[i];

        // Deep skin has more melanin to vary and shows less of its blood.
        let dark = of(&melanin) * (1.0 + 0.35 * tone)
            + (0.035 + 0.05 * age) * wide
            + (0.02 + 0.035 * age) * patch
            + marks.pigment.values[i];
        let through = 1.0 - 0.4 * tone;
        let red = of(&blood) * (1.0 - 0.45 * tone)
            + 0.02 * wide
            + (0.018 + 0.02 * age) * uneven(fine, at, 160.0) * face
            + (s.flush as f32 - OWN_FLUSH)
                * (0.42 * cheeks + 0.38 * nose + 0.25 * ears)
                * through
                * (1.0 + 0.25 * patch)
            + (s.lips as f32 - OWN_LIPS) * 0.9 * lips
            + 0.12 * marks.pigment.values[i]
            + 0.05 * age * crease;
        let own_shade = of(&shade);
        let grey = own_shade + 0.16 * age * crease;
        // The layers hold what is broader than their own texels.
        let within = own - soft_relief.linear(at.x, at.y);
        let lost = base
            + MELANIN * (dark + PORE.x * within)
            + BLOOD * (red + PORE.y * within)
            + SHADE * (grey + PORE.z * within);
        let mut c = Vec3::from_array(lost.to_array().map(|q| exp(-f64::from(q)) as f32));

        let nostril = ramp(0.9, 1.5, own_shade) * nose;
        c *= 1.0 - 0.85 * nostril;
        let covered = hair.cover.values[i];
        c = c * (1.0 - covered) + ink * covered;
        if at.y > 0.8 && (at.x - 0.5).abs() < 0.3 {
            neck += c.as_dvec3();
            counted += 1.0;
        }
        // The mouth lining shares the skin atlas but sees little sky, save
        // the floor: it shows between tongue and gums, and is flesh as they
        // are. Keep the lip border in the person's own colour.
        let lining = of(&zones.lining) * (1.0 - lips);
        let floor = of(&zones.floor);
        c = c.lerp(CHEEK.lerp(FLESH, floor), lining);
        let rgb = c.to_array().map(|x| encode.srgb(x));
        colour[4 * i..][..3].copy_from_slice(&rgb);

        // Pores finer than the face the relief is of was seen at.
        let pore = uneven(pores, at, 1700.0).max(0.0) * (1.0 - lips);
        height.values[i] = own * (1.0 + 0.6 * age) - 2.2e-6 * pore - 4.5e-4 * crease
            + marks.raised.values[i]
            + 2.5e-5 * covered * hair.strands;
        let open = (1.0 + 1560.0 * own).clamp(0.75, 1.0) * (1.0 - 0.8 * nostril);
        let skin_rough = 0.50 - 0.07 * nose - 0.05 * of(&zones.forehead) + 0.05 * (age - 0.3);
        let rough =
            skin_rough * (1.0 - lips) + 0.36 * lips - 700.0 * own + 0.10 * covered + 0.4 * nostril;
        finish[4 * i] = byte(open * (1.0 - 0.85 * lining * (1.0 - floor)));
        finish[4 * i + 1] = byte(rough.clamp(0.25, 0.85));
        finish[4 * i + 3] = 255;
    }
    Ok(Painted {
        side: s.texels,
        head: Maps {
            colour,
            normal: normals(&height),
            finish,
        },
        body: body::body(m, s, neck / counted, &rng),
    })
}

fn byte(x: f32) -> u8 {
    (x.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// The slope of a height over the face, as a normal map with +v up.
fn normals(h: &Plane) -> Vec<u8> {
    let n = h.side;
    let per = (n as f64 / (2.0 * SPAN)) as f32;
    let at = |x: usize, y: usize| h.values[y.min(n - 1) * n + x.min(n - 1)];
    (0..n * n)
        .flat_map(|i| {
            let (x, y) = (i % n, i / n);
            let across = (at(x + 1, y) - at(x.saturating_sub(1), y)) * per;
            let down = (at(x, y + 1) - at(x, y.saturating_sub(1))) * per;
            let v = Vec3::new(-across, down, 1.0).normalize();
            let [r, g, b] = (v * 0.5 + 0.5).to_array().map(byte);
            [r, g, b, 255]
        })
        .collect()
}

/// Linear light to sRGB bytes, by table.
struct Encode(Vec<u8>);

impl Encode {
    const STEPS: usize = 1 << 14;

    fn new() -> Self {
        let srgb = |x: f64| {
            if x <= 0.003_130_8 {
                12.92 * x
            } else {
                1.055 * pow(x, 1.0 / 2.4) - 0.055
            }
        };
        let of = |i| byte(srgb(i as f64 / Self::STEPS as f64) as f32);
        Self((0..=Self::STEPS).map(of).collect())
    }

    fn srgb(&self, x: f32) -> u8 {
        self.0[(x.clamp(0.0, 1.0) * Self::STEPS as f32).round() as usize]
    }
}

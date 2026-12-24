//! Development-only cross-host digests, using the engine's built modules.
//!
//! Covers all 10 Rust simulation/procgen domains (paired with TS `tsMath` in
//! `packages/engine/src/node/determinism.ts` for the complete 11-domain
//! Native-vs-WASM determinism matrix):
//!
//! - [`math_digest`]: FNV-1a over the bits of 1.4 million results of the
//!   deterministic `og_core::math` functions and of glam vector, quaternion
//!   and matrix arithmetic on inputs drawn from a fixed seed;
//! - [`bouncing_boxes_hash`]: `World::world_hash` of the bouncing-boxes
//!   world (`crates/og-ecs/tests/support/bouncing_boxes.rs`), seed 42, 3600 ticks;
//! - [`physics3d_hash`]: beyond-rigid-bodies + 1,000-body pile + 60 compound hulls + joint limits;
//! - [`physics2d_hash`]: beyond-rigid-bodies in 2D after 600 ticks + joint limits;
//! - [`anim_hash`]: og-anim's walk scenario after 600 ticks + Mixamo retarget;
//! - [`text_layout_hash`]: Parley shaping, line breaking and script fallback;
//! - [`ai_hash`]: `og-ai` grid A*, `FlowField`, `NavMesh` pathing & 300-tick ORCA crowd;
//! - [`worldgen_hash`]: `og-worldgen` terrain + `Step::Volumes` cave + `og.WorldSemantics`;
//! - [`shape_hash`]: runtime rock geometry, including its vertex attributes;
//! - [`story_hash`]: `og-story` Yarn 3 `when:` + saliency + save/restore consistency.
//!
//! `dump_determinism` returns hex digests without losing u64 bits through JSON,
//! plus `sinCos64Ref` (`og_core::math::double::sin_cos` over 50,000 fixed inputs)
//! for bit-exact verification against `packages/engine/src/math.ts`'s `sinCos64`.
//! Published modules exclude these scenarios and are compared through snapshots.

mod procgen_domains;
mod sim_domains;

pub use procgen_domains::{shape_hash, worldgen_hash};
pub use sim_domains::{ai_hash, story_hash};

use og_core::Rng;
use og_core::hash::{GOLDEN64, StableHasher, mix64};
use og_core::math::{
    Mat4, Quat, Vec3, Vec3A, Vec4, atan, atan2, cos, double, exp, ln, pow, quat_from_axis_angle,
    sin, sin_cos,
};

#[allow(dead_code)] // `Stats` fields are read only by the og-ecs test
#[path = "../../../../og-ecs/tests/support/bouncing_boxes.rs"]
mod bouncing_boxes;

#[path = "../../../../og-physics/tests/support/mod.rs"]
mod physics_support;
use physics_support::{beyond, limits, pile};

#[path = "../../../../og-anim/tests/support/mod.rs"]
mod anim_support;

/// Rounds of [`math_digest`] and [`sin_cos64_ref_digest`].
pub const ROUNDS: u32 = 50_000;

/// Shared seed for [`sin_cos64_ref_digest`] and TS `packages/engine/src/node/determinism.ts`.
pub const SIN_COS64_SEED: u64 = 0x51a7_c056_4d61_7468;

pub(crate) fn register(probe: &mut og_probe::Probe) {
    probe
        .register_dump(
            "dump_determinism",
            og_probe::CommandDesc {
                usage: "dump_determinism[:path]".into(),
                doc: "cross-host 10-domain Rust digests (math, boxes, anim, text, physics3d, physics2d, ai, worldgen, shape, story) plus sinCos64Ref; development builds only".into(),
            },
            0,
            |_, _| {
                let before = og_lanes::calls_here();
                let mut digests = serde_json::json!({
                    "math": format!("{:016x}", math_digest()),
                    "boxes": format!("{:016x}", bouncing_boxes_hash()),
                    "anim": format!("{:016x}", anim_hash()),
                    "text": format!("{:016x}", text_layout_hash()),
                    "ai": format!("{:016x}", ai_hash()),
                    "worldgen": format!("{:016x}", worldgen_hash()),
                    "shape": format!("{:016x}", shape_hash()),
                    "story": format!("{:016x}", story_hash()),
                });
                digests["physics3d"] = format!("{:016x}", physics3d_hash()).into();
                digests["physics2d"] = format!("{:016x}", physics2d_hash()).into();
                Ok(serde_json::json!({
                    "digests": digests,
                    "sinCos64Ref": format!("{:016x}", sin_cos64_ref_digest()),
                    "parallelCalls": og_lanes::calls_here() - before,
                }))
            },
        )
        .expect("unique engine dump name");
}

pub(super) fn put(h: &mut StableHasher, values: &[f32]) {
    for v in values {
        h.write_u32(v.to_bits());
    }
}

pub(super) fn put_f64(h: &mut StableHasher, values: &[f64]) {
    for v in values {
        h.write_u64(v.to_bits());
    }
}

/// A channel's frames as held ([`og_anim::Samples`]): a tag for the form,
/// then every number in it, so a clip that changed form hashes differently.
fn put_samples(h: &mut StableHasher, samples: &og_anim::Samples) {
    match samples {
        og_anim::Samples::F32(v) => {
            h.write_u32(0);
            put(h, v);
        }
        og_anim::Samples::Constant(v) => {
            h.write_u32(1);
            put(h, v);
        }
        og_anim::Samples::Quantized(q) => {
            h.write_u32(2);
            for f in &q.frames {
                h.write_u32(u32::from(*f));
            }
            for w in &q.words {
                h.write_u32(u32::from(*w));
            }
            put(h, &q.range);
        }
    }
}

/// 50,000-round `og_core::math::double::sin_cos` digest using exact bit-identical
/// inputs shared with `packages/engine/src/node/determinism.ts`'s `sinCos64` check.
pub fn sin_cos64_ref_digest() -> u64 {
    let mut state = SIN_COS64_SEED;
    let mut h = StableHasher::new();
    for i in 0..ROUNDS {
        let x = if i == 0 {
            -0.0_f64
        } else if i == 1 {
            0.0_f64
        } else {
            state = state.wrapping_add(GOLDEN64);
            let z = mix64(state);
            let sign = if (z & 1) == 1 { -1.0_f64 } else { 1.0_f64 };
            // 52-bit exact mantissa fraction in [0, 1).
            let frac = ((z >> 12) as f64) / 4_503_599_627_370_496.0_f64;
            // Exact power-of-two scale 2^k, k in [-24, 21] (spans 2^-24 .. ~2.1e6 > MEDIUM).
            let k = (i % 46) as i32 - 24;
            let scale = f64::from_bits(((1023 + k) as u64) << 52);
            sign * (1.0_f64 + frac) * scale
        };
        let (s, c) = double::sin_cos(x);
        put_f64(&mut h, &[s, c]);
    }
    h.finish()
}

/// See the module documentation.
pub fn math_digest() -> u64 {
    let mut rng = Rng::new(0x0d15_ea5e);
    let mut h = StableHasher::new();
    for i in 0..ROUNDS {
        // Arguments from tiny to huge: a uniform draw scaled by 2^k, k in [-20, 40).
        let scale = f32::from_bits(((127 + (i % 60) as i32 - 20) as u32) << 23);
        let x = rng.range_f32(-1.0, 1.0) * scale;
        let y = rng.range_f32(-1.0, 1.0) * scale;
        let small = rng.range_f32(-80.0, 80.0);
        let (s, c) = sin_cos(x);
        put(
            &mut h,
            &[
                sin(x),
                cos(x),
                s,
                c,
                atan(x),
                atan2(y, x),
                exp(small),
                ln(x.abs()),
                pow(x.abs(), small / 40.0),
            ],
        );

        let mut v4 = || {
            Vec4::new(
                rng.range_f32(-10.0, 10.0),
                rng.range_f32(-10.0, 10.0),
                rng.range_f32(-10.0, 10.0),
                rng.range_f32(-10.0, 10.0),
            )
        };
        let (a, b) = (v4(), v4());
        let axis = a.truncate().normalize();
        let p = quat_from_axis_angle(axis, b.x);
        let q = Quat::from_vec4(b).normalize();
        let pq = p * q;
        let m = Mat4::from_cols(
            a,
            b,
            Vec4::new(a.z, a.w, a.x, a.y),
            Vec4::new(b.w, b.z, b.y, b.x),
        );
        let rotated = q * a.truncate();
        let crossed = Vec3A::from(a.truncate()).cross(Vec3A::from(b.truncate()));
        put(
            &mut h,
            &[
                a.dot(b),
                a.length(),
                pq.x,
                pq.y,
                pq.z,
                pq.w,
                rotated.x,
                rotated.y,
                rotated.z,
                crossed.length(),
            ],
        );
        let mv = m * b;
        let mm = (m * Mat4::from_quat(q)).transform_point3(Vec3::new(b.x, b.y, b.z));
        let n = a.normalize();
        put(
            &mut h,
            &[mv.x, mv.y, mv.z, mv.w, mm.x, mm.y, mm.z, n.x, n.w],
        );
    }
    h.finish()
}

/// See the module documentation.
pub fn bouncing_boxes_hash() -> u64 {
    let mut w = bouncing_boxes::build(42);
    bouncing_boxes::run(&mut w, 3600);
    w.world_hash()
}

fn beyond_hash(profile: u32) -> u64 {
    let (mut w, p, cast) = beyond::build(7, profile);
    beyond::run(&mut w, &p, &cast, 0, 600, profile);
    w.world_hash()
}

/// See the module documentation.
pub fn physics3d_hash() -> u64 {
    let mut h = StableHasher::new();
    h.write_u64(beyond_hash(og_physics::PROFILE_3D));
    let (mut w, _p) = pile::pen(1000, 11);
    pile::run(&mut w, 300);
    h.write_u64(w.world_hash());
    let (mut w, _p) = pile::compounds(60, 13);
    pile::run(&mut w, 300);
    h.write_u64(w.world_hash());
    h.write_u64(limits_hash(og_physics::PROFILE_3D));
    h.finish()
}

fn limits_hash(profile: u32) -> u64 {
    let (mut w, _p) = limits::build(profile);
    physics_support::run(&mut w, 240);
    w.world_hash()
}

/// See the module documentation.
pub fn physics2d_hash() -> u64 {
    let mut h = StableHasher::new();
    h.write_u64(beyond_hash(og_physics::PROFILE_2D));
    h.write_u64(limits_hash(og_physics::PROFILE_2D));
    h.finish()
}

/// See the module documentation.
pub fn anim_hash() -> u64 {
    let mut h = StableHasher::new();
    let (mut w, _anim) = anim_support::walk::build(3);
    for _ in 0..600 {
        w.step().expect("the walk steps");
    }
    h.write_u64(w.world_hash());
    let source = anim_support::skeleton();
    let target = anim_support::tall();
    let walk = anim_support::clips()
        .into_iter()
        .map(|(_, c)| c)
        .find(|c| c.name == "walk")
        .expect("the walk clip");
    let out = og_anim::retarget(
        &source,
        &og_anim::HumanoidMap::detect(&source),
        &target,
        &og_anim::HumanoidMap::detect(&target),
        &walk,
        &og_anim::RetargetOptions::default(),
    )
    .expect("the walk retargets");
    for c in &out.clip.channels {
        h.write_u32(c.node);
        put_samples(&mut h, &c.samples);
    }
    h.finish()
}

/// Actual line breaks, shaped glyph positions and script fallback, with
/// the same OpenType bytes on both hosts: a paragraph that breaks (combining
/// marks, a tab, a no-break space, a soft hyphen, a zero-width space) and
/// one whose Arabic and Devanagari fall back to the game's fonts, each at
/// three widths, through the UI's Parley layout. No renderer or system
/// fonts.
pub fn text_layout_hash() -> u64 {
    use og_text::fonts::Collection;
    use og_text::layout::{Style, Text};
    use std::sync::Arc;
    let mut fonts = Collection::new();
    for bytes in [
        &include_bytes!("../../../../../tests/fixtures/ui-text/assets/fonts/Inter-Display.ttf")[..],
        include_bytes!(
            "../../../../../tests/fixtures/ui-text/assets/fonts/NotoSansArabic-subset.ttf"
        ),
        include_bytes!(
            "../../../../../tests/fixtures/ui-text/assets/fonts/NotoSansDevanagari-subset.ttf"
        ),
    ] {
        fonts.add(Arc::new(bytes.to_vec())).expect("a fixture face");
    }
    let style = Style {
        family: "Inter, \"Noto Sans Arabic\", \"Noto Sans Devanagari\"",
        size: 16.0,
        ..Style::default()
    };
    let mut h = StableHasher::new();
    let mut layout = Text::new();
    for text in [
        "office cafe\u{301}\tA\u{a0}B a/b-c\u{200b}def ab\u{ad}cdef",
        "مرحبا 42 नमस्ते",
    ] {
        layout.shape(&mut fonts, text, &style);
        for width in [53.25f32, 91.75, 231.5] {
            layout.break_at(&mut fonts, text, &style, Some(width));
            layout.lines(|m, range| {
                h.write_u32(range.start as u32);
                h.write_u32(range.end as u32);
                for v in m {
                    h.write_u32(v.to_bits());
                }
            });
            layout.runs(&fonts, |run| {
                h.write_u32(run.face.0);
                for g in run.glyphs {
                    h.write_u32(g.id);
                    for v in [g.x, g.y, g.advance] {
                        h.write_u32(v.to_bits());
                    }
                }
            });
        }
    }
    h.finish()
}

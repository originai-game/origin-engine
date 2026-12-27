//! How one of a crowd (og.CrowdAnimation) is drawn unlike the next that
//! shares its model: its height, build and shade, its stride, and its own
//! pace and place in a looping clip. All of it follows from the member's seed
//! and `variation`, as a scatter's copy of a plant takes its own from where
//! it stands (og-cook's `individuals.rs`), so a replay draws the same crowd.
//! The simulation never reads it: hits, colliders and reach keep the size
//! og.Transform gives, which is why the sizes here are small.
use super::*;
use og_core::hash::{mix64, unit24_of64};

/// The most each goes from the model and the clip, at a `variation` of 1.
/// A man of 1.8 m stands within 5 cm of it, his hand within 2 cm: less than
/// a blow's reach is seen to by.
const HEIGHT: f32 = 0.025;
const GIRTH: f32 = 0.04;
/// Of the shade, darker alone (a tint is at most white), and of the hue: too
/// little to turn skin grey or one side's colours into the other's.
const SHADE: f32 = 0.08;
const HUE: f32 = 0.012;
/// Of how far a looping clip's joints swing.
const STRIDE: f32 = 0.06;

/// One member's own look and gait.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Individual {
    /// What its model is scaled by, about its origin.
    pub scale: Vec3,
    pub tint: Vec3,
    /// How far its joints swing in a looping clip against the clip's own.
    pub stride: f32,
    /// What its speed in a looping clip is multiplied by, and where in the
    /// clip it starts, 0 to 1.
    pub pace: f32,
    pub phase: f32,
}

impl Individual {
    /// As the model and the clip are.
    pub const NONE: Individual = Individual {
        scale: Vec3::ONE,
        tint: Vec3::ONE,
        stride: 1.0,
        pace: 1.0,
        phase: 0.0,
    };

    pub fn of(seed: u64, variation: f32) -> Individual {
        Self::sized(seed, variation, None)
    }

    /// The same, its height and girth from `size` (the least and the most of
    /// each: a makeup's) in the place of `variation`'s.
    pub fn sized(seed: u64, variation: f32, size: Option<[[f32; 2]; 2]>) -> Individual {
        let v = if variation > 0.0 {
            variation.min(2.0)
        } else {
            0.0
        };
        if v == 0.0 && size.is_none() {
            return Self::NONE;
        }
        let seed = mix64(seed.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15));
        let unit = |k: u64| unit24_of64(mix64(seed ^ k));
        let own = |k: u64| 2.0 * unit(k) - 1.0;
        let [tall, broad] = size.unwrap_or([HEIGHT, GIRTH].map(|a| [1.0 - v * a, 1.0 + v * a]));
        let within = |k: u64, [lo, hi]: [f32; 2]| lo + (hi - lo) * unit(k);
        let height = within(0xa11, tall);
        let girth = height * within(0xc20, broad);
        let shade = 1.0 - v * SHADE * unit(0x5ad);
        let warm = v * HUE * own(0x4e0);
        let [short, _, long] = strides(variation);
        let stride = [short, 1.0, long][(3.0 * unit(0x57e)) as usize % 3];
        Individual {
            scale: Vec3::new(girth, height, girth),
            // (Below white by the hue's most, or a warm one's red would clip.)
            tint: shade * Vec3::new(1.0 - v * HUE + warm, 1.0 - v * HUE, 1.0 - v * HUE - warm),
            stride,
            // A longer leg and a wider swing cover the same ground in fewer
            // steps: the feet stay where they land.
            pace: 1.0 / (height * stride),
            phase: if v > 0.0 { unit(0x9a5) } else { 0.0 },
        }
    }
}

/// The strides a crowd of `variation` takes, each a bake of its clip
/// ([`super::baked_clip`]): in steps of 0.02, so crowds share them.
pub(crate) fn strides(variation: f32) -> [f32; 3] {
    let most = if variation > 0.0 {
        (STRIDE * variation.min(2.0) * 50.0).round() / 50.0
    } else {
        0.0
    };
    [1.0 - most, 1.0, 1.0 + most]
}

/// Swings each joint of `poses`, a clip that loops, `stride` times as far
/// from its middle over the clip. A joint that turns past a right angle from
/// there (one that spins) keeps the clip's own.
pub(super) fn swing(poses: &mut [og_anim::Pose], stride: f32) {
    let Some(nodes) = poses.first().map(|p| p.nodes.len()) else {
        return;
    };
    // The last frame is the first's again.
    let round = (poses.len() - 1).max(1);
    for n in 0..nodes {
        let first = poses[0].nodes[n].rotation;
        let (mut turn, mut place) = (glam::Vec4::ZERO, Vec3::ZERO);
        for p in &poses[..round] {
            let q = p.nodes[n].rotation;
            turn += glam::Vec4::from(if q.dot(first) < 0.0 { -q } else { q });
            place += p.nodes[n].translation;
        }
        place /= round as f32;
        let middle = glam::Quat::from_vec4(turn.normalize_or(glam::Vec4::W));
        // The cosine of half a right angle.
        let near = std::f32::consts::FRAC_1_SQRT_2;
        let swings = (poses.iter()).all(|p| middle.dot(p.nodes[n].rotation).abs() > near);
        for p in &mut *poses {
            let at = &mut p.nodes[n];
            at.translation = place + (at.translation - place) * stride;
            if swings {
                at.rotation = og_core::math::quat_slerp(middle, at.rotation, stride).normalize();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Ways this could fail: neighbours look alike, a member strays past what
    /// og.CrowdAnimation's page says, its feet slide, or 0 still differs.
    #[test]
    fn a_crowd_differs_within_what_its_page_says() {
        let crowd: Vec<_> = (0..500).map(|s| Individual::of(s, 1.0)).collect();
        assert_eq!(crowd[7], Individual::of(7, 1.0));
        let spread = |f: &dyn Fn(&Individual) -> f32| {
            let v: Vec<f32> = crowd.iter().map(f).collect();
            let low = v.iter().copied().fold(f32::MAX, f32::min);
            (low, v.iter().copied().fold(f32::MIN, f32::max))
        };
        let (low, high) = spread(&|i| i.scale.y);
        assert!((0.975..0.977).contains(&low) && (1.023..=1.025).contains(&high));
        let (slim, broad) = spread(&|i| i.scale.x / i.scale.y);
        assert!((0.96..0.963).contains(&slim) && (1.037..=1.0401).contains(&broad));
        let (dark, light) = spread(&|i| i.tint.y);
        assert!(dark > 0.9 && dark < 0.92 && light < 0.99 && light > 0.98);
        let (cold, warm) = spread(&|i| i.tint.x / i.tint.z);
        assert!(cold > 0.97 && warm < 1.03 && warm - cold > 0.04);
        let (early, late) = spread(&|i| i.phase);
        assert!(early < 0.02 && late > 0.98);
        for stride in strides(1.0) {
            let n = crowd.iter().filter(|i| i.stride == stride).count();
            assert!((130..210).contains(&n), "{n} of stride {stride}");
        }
        for i in &crowd {
            assert!((i.pace * i.stride * i.scale.y - 1.0).abs() < 1e-5);
        }
        assert_eq!(Individual::of(7, 0.0), Individual::NONE);
        assert_eq!(strides(0.0), [1.0; 3]);
    }

    /// Ways this could fail: the swing widens about the rest pose instead of
    /// the clip's own middle, the loop no longer closes, or a wheel unwinds.
    #[test]
    fn a_stride_swings_each_joint_about_its_middle() {
        use glam::Quat;
        let turned = |a: f32| og_core::math::quat_from_axis_angle(Vec3::X, a);
        let node = |rotation: Quat, y: f32| og_anim::Trs {
            translation: Vec3::Y * y,
            rotation,
            scale: Vec3::ONE,
        };
        // A leg about 0.5 rad, 0.4 either way, and a wheel's whole turn.
        let mut poses: Vec<_> = (0..=8)
            .map(|k| {
                let at = k as f32 / 8.0 * std::f32::consts::TAU;
                let leg = 0.5 + 0.4 * og_core::math::sin(at);
                og_anim::Pose {
                    nodes: vec![
                        node(turned(leg), 1.0 + 0.1 * (k % 2) as f32),
                        node(turned(at), 0.0),
                    ],
                    weights: [0.0; 128],
                    visible: vec![true; 2],
                }
            })
            .collect();
        let before: Vec<Quat> = poses.iter().map(|p| p.nodes[1].rotation).collect();
        swing(&mut poses, 1.1);
        let angle = |k: usize| poses[k].nodes[0].rotation.to_scaled_axis().x;
        assert!((angle(2) - 0.94).abs() < 1e-3, "{}", angle(2));
        assert!((angle(6) - 0.06).abs() < 1e-3, "{}", angle(6));
        assert!((angle(0) - 0.5).abs() < 1e-3 && (angle(8) - angle(0)).abs() < 1e-3);
        assert!((poses[1].nodes[0].translation.y - 1.105).abs() < 1e-5);
        assert!(
            poses
                .iter()
                .zip(before)
                .all(|(p, q)| p.nodes[1].rotation == q)
        );
    }
}

//! Bodies in an og.Water (a lake, a sea, a river): what crosses its surface and what cuts it.

use super::{Crossing, Floater, WaterBody, WaterCut};
use og_core::IdMap;
use og_core::glam::{Vec2, Vec3};
use og_env::stir::{PLACES, Stir, StirPush};
use std::collections::BTreeMap;

/// How near a water's surface a body's box is followed across it (m),
/// beside twice what it falls in a tick: the sea's level moves under a
/// body by less in a tick.
const NEAR: f32 = 0.25;

/// By og.Water `(entity, sub_id)`, then by body: whether each body near its
/// surface had its centre under it after the last step. World state (a
/// crossing is the change from it), saved in the block's extension; a water no
/// body is near has no entry, so a world of dry bodies saves as it did.
pub(crate) type Under = BTreeMap<(u64, u32), IdMap<u64, bool>>;

/// What one tick's bodies do at the og.Water surfaces: the crossings (each
/// with its water) and, per water, the bodies cutting its surface.
#[derive(Default)]
pub(crate) struct Wet {
    pub crossings: Vec<(u64, Crossing)>,
    pub cuts: BTreeMap<u64, Vec<WaterCut>>,
}

/// The surface of `w` under the floater `f` (world y) when its box is near
/// it; `None` away from the water, over it or under it. The sea is asked
/// only for a body its waves can reach.
fn level_near(w: &WaterBody, f: &Floater, seconds: f64, dt: f32) -> Option<f32> {
    let near = NEAR + 2.0 * f.velocity.y.abs() * dt;
    // A river's level is its course's, a mesh's its triangles': only its
    // own point says how high.
    if w.shape.is_planar_reference() {
        let reach = w.reach() + near;
        if f.min.y > w.position.y + reach || f.max.y < w.position.y - reach {
            return None;
        }
    }
    // Without the waves bodies raise: a splash must not carry the surface
    // back over what made it.
    let at = w.calm(f64::from(f.centre.x), f64::from(f.centre.z), seconds)?;
    // On a sea with a seabed, dry shore has no surface to cross.
    if w.shape.shore().is_some()
        && w.depth_at(at.height, f64::from(f.centre.x), f64::from(f.centre.z)) <= 0.0
    {
        return None;
    }
    let level = w.position.y + at.height;
    (f.min.y <= level + near && f.max.y >= level - near).then_some(level)
}

/// One tick of the bodies at the og.Water surfaces (`waters`: those
/// without an og.WaterSurface, which splashes for itself): a body whose
/// centre changed sides of a surface crosses it (og.Splash), and a body
/// whose box straddles one cuts it, for the renderer (a hull's cut is
/// og.Buoyancy's, its own footprint). Waters and bodies in entity order.
pub(crate) fn step<'a>(
    waters: impl Iterator<Item = &'a WaterBody>,
    floaters: &[Floater],
    seconds: f64,
    dt: f32,
    under: &mut Under,
) -> Wet {
    let mut wet = Wet::default();
    let mut next = Under::new();
    for w in waters {
        let key = w.key();
        let was = under.get(&key);
        let mut seen = IdMap::new();
        let cuts = wet.cuts.entry(w.entity).or_default();
        let current = |f: &Floater| {
            let (x, z) = (f64::from(f.centre.x), f64::from(f.centre.z));
            let v = w.calm(x, z, seconds).unwrap_or_default().velocity;
            Vec2::new(v.x, v.z)
        };
        for f in floaters {
            let Some(level) = level_near(w, f, seconds, dt) else {
                continue;
            };
            let below = f.centre.y < level;
            if f.part == 0 {
                seen.insert(f.entity, below);
            }
            let crossed = f.part == 0
                && was
                    .and_then(|m| m.get(&f.entity))
                    .is_some_and(|b| *b != below);
            if crossed {
                wet.crossings.push((
                    w.entity,
                    Crossing {
                        entity: f.entity,
                        point: Vec3::new(f.centre.x, level, f.centre.z),
                        speed: f.velocity.y,
                    },
                ));
            }
            // A small, fast body can cross entirely between two samples.
            // Its centre crossing still stirs the water, at half immersion,
            // even though neither box (nor a buoyancy hull) straddles it.
            let swept = crossed && below && f.max.y <= level && f.velocity.y < 0.0;
            if swept || (!f.hull && f.min.y < level && f.max.y > level) {
                let centre = w.stirred.place;
                let foot = if swept { f.centre.y } else { level };
                let mut cut = f.cut(centre, level, foot, current(f));
                cut.level += w.lift(f.centre.x, f.centre.z);
                cuts.push(cut);
            }
        }
        if !seen.is_empty() {
            next.insert(key, seen);
        }
    }
    *under = next;
    wet
}

/// How far over or under a surface a stir still reaches it (m), however small.
const STIR_REACH: f32 = 0.5;

/// The cuts of `stirs` in each og.Water one reaches, by its entity: the water
/// under its footprint no further up or down than its radius, bearing on it
/// less the further off. A stir over dry ground has none.
pub(crate) fn stirred(waters: &[WaterBody], stirs: &[Stir], seconds: f64) -> Vec<(u64, WaterCut)> {
    let mut out: Vec<(u64, WaterCut)> = Vec::new();
    for s in stirs {
        let (half, at) = (s.half(), Vec2::new(s.position.x, s.position.z));
        let far = Vec2::splat(half.length());
        let reach = s.radius.max(STIR_REACH);
        for w in waters {
            if let Some((lo, hi)) = w.shape.bounds_xz(w.position)
                && (lo.cmpgt(at + far).any() || hi.cmplt(at - far).any())
            {
                continue;
            }
            let levels: [Option<f32>; PLACES] = std::array::from_fn(|i| {
                let p = at + s.push.place(i, half, s.axis);
                let (x, z) = (f64::from(p.x), f64::from(p.y));
                let offset = w.surface(x, z, seconds)?.height;
                let level = w.position.y + offset;
                let wet = w.depth_at(offset, x, z) > 0.0;
                (wet && (level - s.position.y).abs() < reach).then_some(level)
            });
            let near = |l: &f32| (l - s.position.y).abs() / reach;
            let Some(off) = levels.iter().flatten().map(near).reduce(f32::min) else {
                continue;
            };
            // A terrain's waters are one entity's: one cut stirs them all.
            if let Some((_, cut)) = out
                .iter_mut()
                .find(|(e, c)| *e == w.entity && c.entity == s.entity)
            {
                let push = cut.stir.as_mut().expect("a stir's cut");
                for (have, more) in push.levels.iter_mut().zip(levels) {
                    *have = have.or(more);
                }
                continue;
            }
            let share = 1.0 - off * off;
            let centre = at - w.stirred.place;
            let cut = WaterCut {
                centre,
                half,
                axis: s.axis,
                stir: Some(StirPush {
                    press: s.push.press * share,
                    blow: s.push.blow * share,
                    splash: s.push.splash * share,
                    levels,
                    ..s.push
                }),
                ..WaterCut::boxed(s.entity, centre - far, centre + far, 0.0, 0.0)
            };
            out.push((w.entity, cut));
        }
    }
    out
}

//! The unlike plants one description grows. A wood of one model reads as
//! copies whatever their size and turn, so a description names a set: the
//! first is the plant as written, and the rest are what age, neighbours,
//! light from one side and storms make of the same species. They wear the
//! same bark and leaves, so they share their textures; each crown is a
//! little darker or paler, and yellower where paler.
//!
//! How far they differ is the plant's [`Variation`].
//!
//! What each grew up in is kept beside it ([`Individual::open`],
//! [`Individual::height`]), so whatever places them can stand the
//! low-limbed one at the wood's edge and the bare-stemmed one inside it.

use super::desc::{Growth, Lean, Loss, Plant, Variation};
use super::grow::bole;
use og_core::math::double;
use og_core::rng::Rng;

/// One plant of a set.
#[derive(Clone, Debug, PartialEq)]
pub struct Individual {
    pub plant: Plant,
    /// Its height as a share of the first one's.
    pub height: f64,
    /// How open the place it grew up in was (0..1): the share of its stem
    /// that bears limbs. 1: it stood alone.
    pub open: f64,
}

/// What a place and a life made of a tree, against the plant as written.
struct Life {
    /// Its height, a share, and its neighbours' distance, times.
    height: f64,
    room: f64,
    /// Its limbs' length, times.
    spread: f64,
    lean: f64,
    sweep: f64,
    loss: Loss,
    /// How old it is past the plant as written, younger where negative:
    /// [`super::desc::Veteran`]'s opening and rounding, added.
    aged: f64,
}

/// The lives of a set, in the order it fills: the more there are of it, the
/// finer they tell places apart.
const LIVES: [Life; 7] = [
    // At the wood's edge: limbs low on the side of the light.
    life(0.92, 2.4, 1.1, 0.75, 0.16, [0.03, 0.05, 0.0], 0.0),
    // Overtopped: thin, bare to its crown, its lower limbs dying.
    life(0.72, 0.45, 0.72, 0.35, 0.07, [0.05, 0.3, 0.0], 0.0),
    // The oldest: over the rest, its crown opened.
    life(1.12, 1.1, 1.12, 0.2, 0.03, [0.12, 0.12, 0.0], 0.4),
    // Young, in a gap.
    life(0.5, 2.0, 0.9, 0.2, 0.1, [0.0, 0.0, 0.0], -0.5),
    // Broken by a storm, and grown on.
    life(1.0, 0.9, 1.0, 0.45, 0.05, [0.25, 0.16, 0.2], 0.1),
    // Drawn up in a thicket.
    life(1.02, 0.6, 0.8, 0.15, 0.03, [0.04, 0.2, 0.0], 0.0),
    // Half grown, one of several.
    life(0.78, 1.4, 1.0, 0.5, 0.12, [0.06, 0.08, 0.0], -0.2),
];

const fn life(
    height: f64,
    room: f64,
    spread: f64,
    lean: f64,
    sweep: f64,
    [broken, dead, top]: [f64; 3],
    aged: f64,
) -> Life {
    Life {
        height,
        room,
        spread,
        lean,
        sweep,
        loss: Loss { broken, dead, top },
        aged,
    }
}

/// Plant `at` of the set `p` grows: 0 is `p`. The same one however many the
/// set has.
pub fn individual(p: &Plant, at: u32) -> Individual {
    let own = |plant: Plant, height: f64| Individual {
        open: 1.0 - bole(&plant),
        plant,
        height,
    };
    if at == 0 {
        return own(p.clone(), 1.0);
    }
    let mut rng = Rng::new(p.seed ^ at.wrapping_mul(0x9e37_79b9));
    let mut q = p.clone();
    q.seed = rng.next_u32();
    if let Some(l) = &mut q.leaves {
        let own = Rng::new(q.seed).fork("crown colour").next_f64() as f32 - 0.5;
        let by = 0.8 * p.variation.color as f32 * own;
        let tint = [1.0 + 1.3 * by, 1.0 + by, 1.0 + 0.6 * by];
        for c in [&mut l.color, &mut l.color2] {
            *c = std::array::from_fn(|k| c[k] * tint[k]);
        }
    }
    let mut about = |v: f64, by: f64| v * rng.range(1.0 - by, 1.0 + by);
    // The lives are told for the usual variation: how far this one goes.
    let usual = Variation::default();
    let far = |v: f64, of: f64| (v / of).min(3.0);
    let (tall, wide) = (
        far(p.variation.height, usual.height),
        far(p.variation.crown, usual.crown),
    );
    let (leant, bare) = (
        far(p.variation.lean, usual.lean),
        far(p.variation.density, usual.density),
    );
    let strayed = |v: f64, by: f64| (1.0 + (v - 1.0) * by).max(0.25);
    // An authored skeleton has one shape; its leaves alone differ.
    if !p.branches.is_empty() {
        return own(q, 1.0);
    }
    let tree = p.level[0].length >= 3.0 && p.levels > 0 && p.growth != Growth::Rosette;
    if !tree {
        // A bush, a fern, a palm, a flower: larger or smaller, fuller or
        // sparser, wider or more upright.
        let height = strayed([0.78, 1.12, 0.9, 1.2, 0.68][(at as usize - 1) % 5], tall);
        let height = about(height, 0.06);
        for l in &mut q.level {
            l.length *= height;
            l.angle = about(l.angle, 0.14 * wide.min(2.0)).min(175.0);
            if l.children > 3 {
                l.children = about(f64::from(l.children), 0.25 * bare.min(2.0)).round() as u32;
            }
        }
        q.level[0].radius *= height;
        q.unit *= height;
        if p.levels > 0 && p.growth != Growth::Rosette {
            let by = [0.5, 0.15, 0.7, 0.3, 0.6][(at as usize - 1) % 5];
            q.lean = Lean {
                crown: about(by * leant, 0.2).min(1.0),
                ..q.lean
            };
        }
        return own(q, height);
    }
    let life = &LIVES[(at as usize - 1) % LIVES.len()];
    let height = about(strayed(life.height, tall), 0.05);
    let spread = about(strayed(life.spread, wide), 0.08);
    q.level[0].length *= height;
    // A stem thickens faster than it grows tall, and slower in the shade.
    let stout = height * height.sqrt() * spread.sqrt();
    q.level[0].radius *= stout;
    q.unit *= stout;
    q.level[0].gnarliness = about(q.level[0].gnarliness, 0.4);
    for l in &mut q.level[1..] {
        l.length *= double::pow(height, 0.85) * spread;
        l.angle = about(l.angle, 0.07).min(175.0);
    }
    // A younger tree has fewer whorls; one held back by its neighbours is as
    // old as they are, and has them closer together.
    if height < 0.95 && life.room >= 1.0 {
        let whorls = f64::from(q.level[0].children) * (0.35 + 0.65 * height);
        q.level[0].children = (whorls.round() as u32).max(1);
    }
    let apart = if p.stand > 0.0 {
        p.stand
    } else {
        0.6 * p.level[0].length
    };
    // Where the plant as written stood alone, so does what had room.
    q.stand = if p.stand > 0.0 || life.room < 1.0 {
        about(apart * strayed(life.room, bare), 0.1).min(200.0)
    } else {
        0.0
    };
    q.lean = Lean {
        bearing: p.lean.bearing,
        crown: about(life.lean * leant, 0.15).max(p.lean.crown).min(1.0),
        sweep: if p.path.is_empty() {
            about(life.sweep * leant, 0.3).max(p.lean.sweep).min(1.2)
        } else {
            0.0
        },
    };
    q.loss = Loss {
        broken: about(life.loss.broken * bare, 0.3)
            .min(1.0)
            .max(p.loss.broken),
        dead: about(life.loss.dead * bare, 0.3).min(1.0).max(p.loss.dead),
        top: about(life.loss.top * bare, 0.3).min(0.6).max(p.loss.top),
    };
    let v = &mut q.veteran;
    v.opening = (v.opening + life.aged).clamp(0.0, 1.0);
    // A fir or a spruce keeps its lead however old it is.
    if p.growth == Growth::Evergreen && !p.keeps_lead() {
        v.rounding = (v.rounding + life.aged).clamp(0.0, 1.0);
    }
    if v.opening > 0.0 || q.stand > 0.0 {
        v.snags = v.snags.max(about(0.35, 0.4));
    } else {
        // One too young to have lost a limb has no stubs.
        v.snags = 0.0;
    }
    own(q, height)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::generators::plant::{Kind, plant};

    /// Ways this could fail: the first plant is not the one written, two of
    /// a set are the same, one does not grow, it paints a bark of its own,
    /// or what it says of itself is not what grew.
    #[test]
    fn a_set_is_the_plant_as_written_and_others_unlike_it() {
        for kind in [
            Kind::Pine,
            Kind::Fir,
            Kind::Spruce,
            Kind::Oak,
            Kind::Shrub,
            Kind::Fern,
            Kind::Palm,
        ] {
            let mut p = kind.plant().0;
            if matches!(kind, Kind::Pine | Kind::Fir | Kind::Spruce) {
                p.stand = 6.0;
            }
            assert_eq!(individual(&p, 0).plant, p);
            let top = |p: &Plant| {
                let m = plant(p, 1.0).unwrap().full;
                let w = m.wood.positions.iter().chain(&m.leaves.positions);
                f64::from(w.map(|v| v[1]).fold(0.0, f32::max))
            };
            let first = top(&p);
            let mut seen: Vec<f64> = vec![first];
            for at in 1..8 {
                let i = individual(&p, at);
                assert_eq!(i, individual(&p, at));
                assert_eq!(i.plant.bark, p.bark);
                if matches!(kind, Kind::Fir | Kind::Spruce) {
                    assert!(i.plant.keeps_lead(), "{kind:?} {at}");
                }
                let worn = |p: &Plant| p.leaves.map(|l| (l.shape, l.outline, l.width));
                assert_eq!(worn(&i.plant), worn(&p));
                let t = top(&i.plant);
                // A snapped or crooked top is lower than its stem was.
                // A bush is as tall as its limbs happened to turn up.
                let tree = p.level[0].length >= 3.0;
                let least = if tree { 1.0 } else { 0.65 }
                    * (1.0 - i.plant.loss.top)
                    * (1.0 - 0.2 * i.plant.veteran.rounding);
                assert!(
                    t / first < 1.5 * i.height && t / first > 0.7 * least * i.height,
                    "{kind:?} {at}: {t} of {first}, {}",
                    i.height
                );
                assert!(seen.iter().all(|s| (s - t).abs() > 1e-6), "{kind:?} {at}");
                seen.push(t);
            }
        }
        let mut pine = Kind::Pine.plant().0;
        pine.stand = 6.0;
        let open = |at| individual(&pine, at).open;
        assert!(open(1) > open(0) + 0.1 && open(2) < open(0) - 0.05);
        // An old tree that stood alone has young ones in its set, whole yet.
        let mut lone = Kind::Oak.plant().0;
        (lone.stand, lone.veteran.opening, lone.veteran.snags) = (0.0, 0.15, 0.4);
        assert!((0..8).all(|at| plant(&individual(&lone, at).plant, 1.0).is_ok()));
    }
}

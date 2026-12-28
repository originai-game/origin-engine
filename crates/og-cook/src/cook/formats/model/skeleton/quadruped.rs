//! Where a four-legged animal's joints are: its legs read off level
//! cross-sections, its neck and head along the way from the chest to the
//! nose inside the solid, its tail from where it hangs clear.
use super::human::{Chain, bent, big, metres, nearest};
use super::solid::{Blob, Solid};
use super::{Found, Problem};
use glam::DVec3;

/// The four feet, or how many stand where a body's would.
pub(super) fn feet(solid: &Solid, low: f64, tall: f64) -> Vec<Blob> {
    let mut seen: Vec<Vec<Blob>> = [0.05, 0.07, 0.09, 0.11]
        .iter()
        .map(|h| {
            let level = solid.level(1, low + h * tall);
            big(&solid.slices(1)[level].blobs, 1.4 * solid.cell)
        })
        .collect();
    seen.sort_by_key(Vec::len);
    seen.swap_remove(1)
}

/// The way it faces, from its hind feet to its front ones; the head tells
/// which are which.
pub(super) fn facing(points: &[DVec3], feet: &[Blob], tall: f64) -> Result<DVec3, String> {
    let at: Vec<DVec3> = feet.iter().map(|b| b.centre.with_y(0.0)).collect();
    let (a, b) = [[0, 1, 2, 3], [0, 2, 1, 3], [0, 3, 1, 2]]
        .iter()
        .map(|p| (0.5 * (at[p[0]] + at[p[1]]), 0.5 * (at[p[2]] + at[p[3]])))
        .max_by(|x, y| (x.0 - x.1).length().total_cmp(&(y.0 - y.1).length()))
        .expect("three pairings");
    let high = points.iter().map(|p| p.y).fold(f64::NEG_INFINITY, f64::max);
    let top: Vec<DVec3> = points
        .iter()
        .filter(|p| p.y > high - 0.12 * tall)
        .map(|p| p.with_y(0.0))
        .collect();
    let head = top.iter().sum::<DVec3>() / top.len() as f64;
    let (middle, way) = (0.5 * (a + b), a - b);
    let off = (head - middle).dot(way) / way.length_squared();
    if off.abs() < 0.2 {
        return Err("its highest part is over its middle, so its head cannot be told from its tail: give body: 'custom' with bones, or a model that holds its head up".into());
    }
    Ok((way * off.signum()).normalize())
}

/// `points` stand facing +Z.
pub(super) fn measure(solid: &Solid, points: &[DVec3]) -> Found {
    let mut found = Found::default();
    let (mut low, mut high) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in points {
        low = low.min(p.y);
        high = high.max(p.y);
    }
    let tall = high - low;
    let mut feet = feet(solid, low, tall);
    let every = |why: String| Problem {
        joints: vec!["*"],
        why,
    };
    if feet.len() != 4 {
        found.problems.push(every(format!(
            "{} limbs reach the ground, where a four-legged animal has four",
            feet.len()
        )));
        return found;
    }
    feet.sort_by(|a, b| b.centre.z.total_cmp(&a.centre.z));
    for pair in feet.chunks_mut(2) {
        pair.sort_by(|a, b| b.centre.x.total_cmp(&a.centre.x));
    }
    let front = 0.5 * (feet[0].centre + feet[1].centre);
    let hind = 0.5 * (feet[2].centre + feet[3].centre);
    let span = front.z - hind.z;
    let middle = 0.25 * feet.iter().map(|b| b.centre.x).sum::<f64>();

    // Each leg from its foot up to where it is one with the body.
    let ys = solid.slices(1);
    let mut legs: Vec<Chain> = Vec::new();
    for foot in &feet {
        let start = solid.level(1, foot.centre.y);
        let mut down = Vec::new();
        let mut from = *foot;
        for level in (0..start).rev() {
            let Some(next) = nearest(&ys[level].blobs, &from, solid.cell) else {
                break;
            };
            down.push(next);
            from = next;
        }
        let mut chain = Chain::default();
        down.iter().rev().for_each(|b| chain.push(b));
        chain.push(foot);
        let mut now = *foot;
        for slice in &ys[start + 1..solid.level(1, low + 0.75 * tall)] {
            let Some(next) = nearest(&slice.blobs, &now, solid.cell) else {
                break;
            };
            let across = (next.hi[1] - middle) * (next.lo[1] - middle) < 0.0
                && next.hi[1] - next.lo[1] > 0.6 * (feet[0].centre.x - feet[1].centre.x).abs();
            if next.hi[0] - next.lo[0] > 0.5 * span || across {
                break;
            }
            chain.push(&next);
            now = next;
        }
        chain.smooth();
        legs.push(chain);
    }
    let top = |c: &Chain| c.at[c.at.len() - 1];
    let names = ["leftFront", "rightFront", "leftHind", "rightHind"];
    for (pair, side) in [(0, "front"), (2, "hind")] {
        let up = [top(&legs[pair]).y - low, top(&legs[pair + 1]).y - low];
        if up[0].min(up[1]) < 0.16 * tall {
            let k = pair + usize::from(up[1] < up[0]);
            found.problems.push(every(format!(
                "the {side} legs join {} and {} up: {} is one piece with what is beside it. Give body: 'custom' with bones, or a model that stands with its legs apart",
                metres(up[0]),
                metres(up[1]),
                names[k]
            )));
        }
    }
    if !found.problems.is_empty() {
        return found;
    }

    // The trunk over each pair: from the belly to the back.
    let zs = solid.slices(2);
    let over = |pair: usize| {
        let z = 0.5 * (top(&legs[pair]).z + top(&legs[pair + 1]).z);
        let belly = 0.5 * (top(&legs[pair]).y + top(&legs[pair + 1]).y);
        let body = zs[solid.level(2, z)]
            .blobs
            .iter()
            .max_by(|a, b| a.radius.total_cmp(&b.radius))
            .copied();
        let back = body.map_or(belly, |b| {
            let up = solid.reach(b.centre, DVec3::Y, tall);
            b.centre.y + up
        });
        (z, belly, back)
    };
    let (fz, fbelly, fback) = over(0);
    let (hz, hbelly, hback) = over(2);
    for (side, belly, back) in [("front", fbelly, fback), ("hind", hbelly, hback)] {
        if back - belly < 0.08 * tall {
            found.problems.push(every(format!(
                "no body stands on its {side} legs, which end {} up",
                metres(belly - low)
            )));
            return found;
        }
    }
    let (chest_deep, hip_deep) = (fback - fbelly, hback - hbelly);

    for (k, leg) in legs.iter().enumerate() {
        let name = names[k];
        let sign = if k % 2 == 0 { 1.0 } else { -1.0 };
        let on = |y: f64| {
            let i = leg.at.partition_point(|p| p.y < y).min(leg.at.len() - 1);
            (leg.at[i], leg.radius[i])
        };
        let end = top(leg);
        let long = end.y - low;
        let toes = on(low + 0.1 * long).0;
        let (upper, lower, foot) = if k < 2 {
            let elbow = on(end.y - 0.04 * long);
            let shoulder = DVec3::new(
                end.x - sign * 0.1 * (end.x - middle).abs(),
                fbelly + 0.42 * chest_deep,
                fz + 0.16 * long,
            );
            // The wrist is the thick place on a leg that thins downwards.
            let mut wrist = 0.4;
            let mut most = f64::NEG_INFINITY;
            for i in 0..=24 {
                let s = 0.28 + 0.01 * f64::from(i);
                let r = |s: f64| on(low + s * long).1;
                let score = r(s)
                    - 0.5 * (r(s - 0.12) + r(s + 0.12))
                    - 0.6 * solid.cell * ((s - 0.4) / 0.1).powi(2);
                if score > most {
                    (most, wrist) = (score, s);
                }
            }
            let (wrist, r) = on(low + wrist * long);
            let elbow_at = elbow.0 - DVec3::Z * 0.25 * elbow.1;
            (shoulder, elbow_at, bent(elbow_at, wrist, toes, DVec3::Z, r))
        } else {
            let hip = DVec3::new(
                end.x - sign * 0.15 * (end.x - middle).abs(),
                hbelly + 0.6 * hip_deep,
                hz - 0.04 * long,
            );
            let knee = on(low + 0.86 * long);
            let knee_at = knee.0 + DVec3::Z * 0.45 * knee.1;
            // The hock stands furthest behind the line from knee to toes.
            let behind = |p: DVec3| {
                let t = (p.y - toes.y) / (knee_at.y - toes.y);
                toes.lerp(knee_at, t).z - p.z
            };
            let hock = leg
                .at
                .iter()
                .copied()
                .filter(|p| ((p.y - low) / long - 0.42).abs() < 0.16)
                .max_by(|a, b| behind(*a).total_cmp(&behind(*b)))
                .unwrap_or(on(low + 0.42 * long).0);
            let r = on(hock.y).1;
            (hip, knee_at, bent(knee_at, hock, toes, -DVec3::Z, r))
        };
        found.set(&format!("{name}UpperLeg"), upper);
        found.set(&format!("{name}LowerLeg"), lower);
        found.set(&format!("{name}Foot"), foot);
        found.set(&format!("{name}Toes"), toes);
    }

    // The spine runs along the back's upper third.
    let spine = |z: f64, y: f64| {
        let blob = zs[solid.level(2, z)]
            .blobs
            .iter()
            .filter(|b| b.lo[1] < y && b.hi[1] > y)
            .max_by(|a, b| a.radius.total_cmp(&b.radius));
        DVec3::new(blob.map_or(middle, |b| b.centre.x), y, z)
    };
    let hips = spine(hz, hbelly + 0.7 * hip_deep);
    let chest = spine(fz - 0.05 * span, fbelly + 0.68 * chest_deep);
    found.set("hips", hips);
    found.set("spine", {
        let p = hips.lerp(chest, 0.45);
        spine(p.z, p.y)
    });
    found.set("chest", chest);

    // The neck and head: the way from the chest to the nose.
    let from = DVec3::new(middle, fbelly + 0.55 * chest_deep, fz);
    let region = |p: DVec3| p.z > fz - 0.02 * span && p.y > fbelly - 0.1 * chest_deep;
    let flood = solid.flood(from, &region);
    let nose = flood
        .iter()
        .max_by(|a, b| a.1.z.total_cmp(&b.1.z).then(a.0.total_cmp(&b.0)))
        .copied();
    let far = nose.map_or(0.0, |n| n.0);
    if far < 0.3 * span {
        found.problems.push(Problem {
            joints: vec!["neck", "neck2", "head"],
            why: format!(
                "nothing reaches ahead of its chest further than {}: no neck and head were found. Give neck, neck2 and head",
                metres(far)
            ),
        });
    } else {
        // The middle of what is equally far from the chest, near the last.
        const STEPS: usize = 24;
        let mut line = vec![nose.expect("measured").1];
        for k in (0..STEPS).rev() {
            let (a, b) = (
                far * (k as f64 - 0.5) / STEPS as f64,
                far * (k as f64 + 1.0) / STEPS as f64,
            );
            let last = line[line.len() - 1];
            let near: Vec<DVec3> = flood
                .iter()
                .filter(|(d, p)| (a..b).contains(d) && p.distance(last) < 0.28 * far)
                .map(|c| c.1)
                .collect();
            if !near.is_empty() {
                line.push(near.iter().sum::<DVec3>() / near.len() as f64);
            }
        }
        line.reverse();
        // Ears stand on the back of the skull, over its joint.
        let crown = points
            .iter()
            .filter(|p| p.z > fz && region(**p))
            .max_by(|a, b| a.y.total_cmp(&b.y))
            .copied()
            .unwrap_or(from);
        let n = line.len() - 1;
        let poll = (n * 45 / 100..=n * 80 / 100)
            .min_by(|&a, &b| line[a].distance(crown).total_cmp(&line[b].distance(crown)))
            .unwrap_or(n * 6 / 10);
        let head = line[poll.saturating_sub(1)];
        let base = line[(poll / 4).max(1)];
        let mid = line[(poll / 4 + poll).div_ceil(2)];
        let back = |p: DVec3| {
            let up = solid.reach(p, DVec3::Y, tall);
            p + DVec3::Y * 0.25 * up
        };
        found.set("neck", back(base));
        found.set("neck2", back(mid));
        found.set("head", head);
        found.ends.insert("head".into(), line[n]);
    }

    if let Some(tail) = tail(solid, &legs, hips, hz, middle, span, low) {
        let long = tail.length();
        for k in 0..3 {
            found.set(
                &format!("tail{}", k + 1),
                tail.along(long * k as f64 / 3.0).0,
            );
        }
        found.ends.insert("tail3".into(), top(&tail));
    } else {
        found.notes.push(
            "no tail stands clear of the body: it has no tail bones; add them with bones".into(),
        );
    }
    found
}

/// From its root to its tip: a hanging tail followed up, one held out
/// followed in.
fn tail(
    solid: &Solid,
    legs: &[Chain],
    hips: DVec3,
    hind: f64,
    middle: f64,
    span: f64,
    low: f64,
) -> Option<Chain> {
    let fine = 1.4 * solid.cell;
    let is_leg = |b: &Blob| {
        legs.iter().any(|l| {
            l.at.iter().any(|p| {
                (p.y - b.centre.y).abs() < solid.cell && p.distance(b.centre) < 0.7 * b.radius
            })
        })
    };
    let mut best: Option<Chain> = None;
    let mut keep = |c: Chain| {
        if best.as_ref().is_none_or(|b| c.length() > b.length()) {
            best = Some(c);
        }
    };
    for axis in [1, 2] {
        let slices = solid.slices(axis);
        let mut now: Option<(Chain, Blob)> = None;
        for (level, slice) in slices.iter().enumerate() {
            let at = solid.place(axis, level);
            if axis == 2 && at > hind || axis == 1 && at > hips.y + 0.5 * (hips.y - low) {
                break;
            }
            let fits = |b: &Blob| {
                b.radius >= fine
                    && (b.centre.x - middle).abs() < 0.3 * span
                    && b.centre.z < hind
                    && b.centre.y > low + 0.05 * (hips.y - low)
                    && !is_leg(b)
                    // Not the rump itself.
                    && b.hi[usize::from(axis == 2)] - b.lo[usize::from(axis == 2)] < 0.4 * span
            };
            let blobs: Vec<Blob> = slice.blobs.iter().copied().filter(fits).collect();
            now = match now {
                None => blobs
                    .iter()
                    .min_by(|a, b| a.centre.z.total_cmp(&b.centre.z))
                    .map(|b| {
                        let mut c = Chain::default();
                        c.push(b);
                        (c, *b)
                    }),
                Some((mut c, last)) => match nearest(&blobs, &last, solid.cell) {
                    Some(b) => {
                        c.push(&b);
                        Some((c, b))
                    }
                    None => {
                        keep(c);
                        None
                    }
                },
            };
        }
        if let Some((c, _)) = now {
            keep(c);
        }
    }
    let mut c = best.filter(|c| c.length() > 0.14 * span)?;
    c.at.reverse();
    c.radius.reverse();
    c.smooth();
    Some(c)
}

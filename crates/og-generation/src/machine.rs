//! `og.procgen.machine`: shafts along +z with the gears, racks, bearings,
//! plates and bolts on them, from one set of sizes. A mesh of two gears sets how far
//! their shafts stand apart, how the teeth are turned to interleave and how
//! fast one drives the other; a shaft's radius sets every bore and hole it
//! goes through. What cannot be built is refused by the parts' names.

use crate::gear;
use og_api::wire::{
    self, GearDesc, MachineDesc, MachineResult, MachineRotor, MachineSlider, ShapePoints,
};
use og_core::glam::{DVec2, DVec3, Vec2};
use og_core::math::double;
use og_shape::generators::extrude::{Extrude, extrude};
use og_shape::generators::{self as shape, Mesh};
use std::f64::consts::{FRAC_PI_2, PI, TAU};

const EPS: f64 = 1e-6;
/// Sides of a round part.
const SIDES: u32 = 48;

/// Where a shaft stands, how fast it turns and how each gear is turned on it.
struct Layout {
    at: Vec<DVec2>,
    speed: Vec<f64>,
    phase: Vec<f64>,
}

fn pitch(g: &wire::MachineGear) -> f64 {
    0.5 * g.module * f64::from(g.teeth)
}

fn tip(g: &wire::MachineGear) -> f64 {
    pitch(g) + g.module
}

/// The span along z of a part `width` wide about `at`.
fn span(at: f64, width: f64) -> [f64; 2] {
    [at - width / 2.0, at + width / 2.0]
}

fn meet(a: [f64; 2], b: [f64; 2]) -> bool {
    a[0].max(b[0]) < a[1].min(b[1]) - EPS
}

fn finite(name: &str, v: f64) -> Result<f64, String> {
    match v.is_finite() {
        true => Ok(v),
        false => Err(format!("{name} is not a finite number")),
    }
}

fn positive(name: &str, v: f64) -> Result<f64, String> {
    match v.is_finite() && v > 0.0 {
        true => Ok(v),
        false => Err(format!("{name} is more than 0, not {v}")),
    }
}

fn check(d: &MachineDesc) -> Result<(), String> {
    if d.shafts.is_empty() {
        return Err("a machine has a shaft at least".into());
    }
    for (name, v) in [("fit", d.fit), ("backlash", d.backlash)] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(format!("{name} is 0 or more, not {v}"));
        }
    }
    for (i, s) in d.shafts.iter().enumerate() {
        positive(&format!("shaft {i}'s radius"), s.radius)?;
        finite(&format!("shaft {i}'s start"), s.from)?;
        positive(&format!("shaft {i}'s length"), s.to - s.from)?;
        if let Some(p) = s.at {
            finite(&format!("shaft {i}'s place"), f64::from(p.x + p.y))?;
        }
    }
    let on = |name: String, shaft: u32, at: f64, width: f64| {
        let s = (d.shafts.get(shaft as usize))
            .ok_or_else(|| format!("{name} is on shaft {shaft} of {}", d.shafts.len()))?;
        finite(&format!("{name}'s place"), at)?;
        positive(&format!("{name}'s width"), width)?;
        let [a, b] = span(at, width);
        if a < s.from - EPS || b > s.to + EPS {
            return Err(format!(
                "{name} reaches from {a:.3} to {b:.3} m, past shaft {shaft}'s ends at {:.3} and {:.3}",
                s.from, s.to
            ));
        }
        Ok(s.radius)
    };
    for (i, g) in d.gears.iter().enumerate() {
        let bore = on(format!("gear {i}"), g.shaft, g.at, g.width)? + d.fit;
        gear::profile(&desc(g, bore)).map_err(|e| format!("gear {i}: {e}"))?;
    }
    for (i, b) in d.bearings.iter().enumerate() {
        let radius = on(format!("bearing {i}"), b.shaft, b.at, b.width)?;
        if !(b.outer.is_finite() && b.outer - radius >= 4.0 * d.fit + 0.2 * radius) {
            return Err(format!(
                "bearing {i} is {} m in radius, too little round its shaft's {radius} m for two rings and balls",
                b.outer
            ));
        }
    }
    for (i, m) in d.meshes.iter().enumerate() {
        let [a, b] = [m.a, m.b].map(|g| d.gears.get(g as usize));
        let (Some(a), Some(b)) = (a, b) else {
            return Err(format!(
                "mesh {i} joins gears {} and {} of {}",
                m.a,
                m.b,
                d.gears.len()
            ));
        };
        let pair = format!("gears {} and {} do not mesh", m.a, m.b);
        finite(&format!("mesh {i}'s angle"), m.angle)?;
        if a.shaft == b.shaft {
            return Err(format!("{pair}: both are on shaft {}", a.shaft));
        }
        if (a.module - b.module).abs() > EPS * a.module {
            return Err(format!(
                "{pair}: their modules are {} and {} m",
                a.module, b.module
            ));
        }
        if (a.pressure - b.pressure).abs() > EPS {
            return Err(format!(
                "{pair}: their pressure angles are {} and {} degrees",
                a.pressure, b.pressure
            ));
        }
        if !meet(span(a.at, a.width), span(b.at, b.width)) {
            return Err(format!(
                "{pair}: they stand at {} and {} m along their shafts, side by side",
                a.at, b.at
            ));
        }
        // Teeth moved apart by the backlash still reach past the pitch
        // circles by half their height.
        if apart(d, a, b) - pitch(a) - pitch(b) > 0.5 * a.module {
            return Err(format!(
                "{pair}: a backlash of {} m pulls their teeth apart",
                d.backlash
            ));
        }
    }
    Ok(())
}

fn check_racks(d: &MachineDesc) -> Result<(), String> {
    for (i, r) in d.racks.iter().enumerate() {
        if r.gear as usize >= d.gears.len() {
            return Err(format!(
                "rack {i} is on gear {} of {}",
                r.gear,
                d.gears.len()
            ));
        }
        finite(&format!("rack {i}'s angle"), r.angle)?;
        positive(&format!("rack {i}'s back"), r.back)?;
        let range = r.min.is_finite() && r.max.is_finite() && r.min <= 0.0 && r.max >= 0.0;
        if !range || r.max - r.min < EPS {
            return Err(format!(
                "rack {i} slides from 0 or less to 0 or more, not from {} to {} m",
                r.min, r.max
            ));
        }
        if let Some(g) = &r.guide {
            positive(&format!("rack {i}'s guide's wall"), g.wall)?;
            positive(&format!("rack {i}'s guide's length"), g.length)?;
            if g.plate as usize >= d.plates.len() {
                return Err(format!(
                    "rack {i}'s guide is on plate {} of {}",
                    g.plate,
                    d.plates.len()
                ));
            }
        }
        let teeth = (r.max - r.min) / (PI * d.gears[r.gear as usize].module);
        if teeth > 4096.0 {
            return Err(format!("rack {i} would have {teeth:.0} teeth, over 4096"));
        }
    }
    Ok(())
}

fn desc(g: &wire::MachineGear, bore: f64) -> GearDesc {
    GearDesc {
        teeth: g.teeth,
        module: g.module as f32,
        pressure: g.pressure as f32,
        bore: bore as f32,
        samples: 8,
    }
}

/// How far apart the shafts of two gears that mesh stand: their pitch radii,
/// and what leaves the backlash between their flanks.
fn apart(d: &MachineDesc, a: &wire::MachineGear, b: &wire::MachineGear) -> f64 {
    pitch(a) + pitch(b) + play(d, a)
}

/// How far teeth of `g`'s pressure angle are drawn apart for the backlash.
fn play(d: &MachineDesc, g: &wire::MachineGear) -> f64 {
    let (s, c) = double::sin_cos(g.pressure.to_radians());
    d.backlash * c / (2.0 * s)
}

/// `x` less its nearest whole number.
fn off(x: f64) -> f64 {
    x - x.round()
}

fn layout(d: &MachineDesc) -> Result<Layout, String> {
    let n = d.shafts.len();
    let mut at: Vec<Option<DVec2>> = (d.shafts.iter())
        .map(|s| s.at.map(|p| p.as_dvec2()))
        .collect();
    let mut speed: Vec<Option<f64>> = vec![None; n];
    let mut phase: Vec<Option<f64>> = vec![None; d.gears.len()];
    let mut done = vec![false; d.meshes.len()];
    // From each shaft nothing drives yet, along the meshes from it.
    for root in 0..n {
        if speed[root].is_some() {
            continue;
        }
        speed[root] = Some(if root == 0 { 1.0 } else { 0.0 });
        if at[root].is_none() {
            if root > 0 {
                return Err(format!(
                    "shaft {root} has no place: give it one, or a mesh with a gear on a shaft that has"
                ));
            }
            at[root] = Some(DVec2::ZERO);
        }
        while let Some((i, turned)) = (0..d.meshes.len()).find_map(|i| {
            let m = &d.meshes[i];
            let known = |g: u32| speed[d.gears[g as usize].shaft as usize].is_some();
            match (done[i], known(m.a), known(m.b)) {
                (false, true, _) => Some((i, false)),
                (false, _, true) => Some((i, true)),
                _ => None,
            }
        }) {
            done[i] = true;
            let m = &d.meshes[i];
            let (ia, ib) = match turned {
                false => (m.a as usize, m.b as usize),
                true => (m.b as usize, m.a as usize),
            };
            let (a, b) = (&d.gears[ia], &d.gears[ib]);
            let (sa, sb) = (a.shaft as usize, b.shaft as usize);
            let far = apart(d, a, b);
            let from = at[sa].expect("a driven shaft has a place");
            let to = *at[sb].get_or_insert_with(|| {
                let angle = m.angle.to_radians() + if turned { PI } else { 0.0 };
                let (s, c) = double::sin_cos(angle);
                from + DVec2::new(c, s) * far
            });
            // Shafts the game placed may sit up to a tenth of a tooth out.
            if (from.distance(to) - far).abs() > 0.1 * a.module {
                return Err(format!(
                    "gears {ia} and {ib} do not mesh: shafts {sa} and {sb} are {:.4} m apart, not {far:.4}",
                    from.distance(to)
                ));
            }
            let v = -speed[sa].expect("driven") * f64::from(a.teeth) / f64::from(b.teeth);
            match speed[sb] {
                Some(w) if (w - v).abs() > EPS * (1.0 + v.abs()) => {
                    return Err(format!(
                        "the gears lock: mesh {i} turns shaft {sb} {v:.4} times shaft 0's turn, another {w:.4}"
                    ));
                }
                _ => speed[sb] = Some(v),
            }
            // A tooth of one stands in a gap of the other on the line
            // between their middles.
            let line = double::atan2(to.y - from.y, to.x - from.x);
            let [pa, pb] = [a, b].map(|g| TAU / f64::from(g.teeth));
            let ua = (line - *phase[ia].get_or_insert(0.0)) / pa;
            let want = line + PI - pb * (0.5 - ua);
            let out = off((want - *phase[ib].get_or_insert(want)) / pb);
            if out.abs() > 0.02 {
                return Err(format!(
                    "gears {ia} and {ib} do not mesh: round their loop the teeth come {:.0}% of a tooth out",
                    out.abs() * 100.0
                ));
            }
        }
    }
    Ok(Layout {
        at: at.into_iter().map(|p| p.expect("placed")).collect(),
        speed: speed.into_iter().map(|v| v.expect("reached")).collect(),
        phase: (phase.into_iter().zip(&d.gears))
            .map(|(p, g)| p.unwrap_or(0.0).rem_euclid(TAU / f64::from(g.teeth)))
            .collect(),
    })
}

/// A rack, or the guide of one, where the machine stands unturned. Its own axes: x forwards, y
/// towards its gear, from the pitch point.
struct Rack {
    name: String,
    /// The rack it guides.
    guides: Option<usize>,
    gear: u32,
    at: DVec2,
    forwards: DVec2,
    /// Metres a radian of shaft 0's.
    speed: f64,
    /// Its outline and that one's box.
    outline: Vec<DVec2>,
    low: DVec2,
    high: DVec2,
    z: [f64; 2],
}

impl Rack {
    fn to_machine(&self, p: DVec2) -> DVec2 {
        self.forwards * p.x + self.forwards.perp() * p.y
    }

    fn middle(&self) -> DVec2 {
        self.at + self.to_machine((self.low + self.high) / 2.0)
    }

    /// Half its box's shadow on the unit `axis`.
    fn half(&self, axis: DVec2) -> f64 {
        let h = (self.high - self.low) / 2.0;
        h.x * self.forwards.dot(axis).abs() + h.y * self.forwards.perp().dot(axis).abs()
    }

    /// How far a point is from its box over all it slides between `s`.
    fn off(&self, p: DVec2, s: [f64; 2]) -> f64 {
        let q = p - self.at;
        let q = DVec2::new(q.dot(self.forwards), q.dot(self.forwards.perp()));
        q.distance(q.clamp(self.low + DVec2::X * s[0], self.high + DVec2::X * s[1]))
    }
}

/// The racks, and how far shaft 0 turns before one of them comes to its end.
fn racks(d: &MachineDesc, l: &Layout) -> Result<(Vec<Rack>, [f64; 2]), String> {
    let mut turn = [f64::NEG_INFINITY, f64::INFINITY];
    let mut out = Vec::new();
    for (i, r) in d.racks.iter().enumerate() {
        let g = &d.gears[r.gear as usize];
        let shaft = g.shaft as usize;
        let speed = pitch(g) * l.speed[shaft];
        if speed == 0.0 {
            return Err(format!(
                "rack {i} is on gear {}, whose shaft {shaft} shaft 0 does not drive",
                r.gear
            ));
        }
        let ends = [r.min / speed, r.max / speed];
        turn[0] = turn[0].max(ends[0].min(ends[1]));
        turn[1] = turn[1].min(ends[0].max(ends[1]));

        let line = r.angle.to_radians();
        let (s, c) = double::sin_cos(line);
        let (sin, cos) = double::sin_cos(g.pressure.to_radians());
        let (m, slope) = (g.module, sin / cos);
        let step = PI * m;
        // Its teeth stand in the gear's gaps on the line between them, and
        // it has all that touch the gear anywhere in its travel: flanks
        // touch up to the height of a tooth off the pitch line.
        let first = 0.5 - (line - l.phase[r.gear as usize]) / (TAU / f64::from(g.teeth));
        let reach = m / slope + step / 2.0;
        let from = ((-r.max - reach) / step - first).ceil();
        let to = ((reach - r.min) / step - first).floor();
        let middle = |k: f64| (first + k) * step;
        let (root, back) = (-1.25 * m, -1.25 * m - r.back);
        let ends = [middle(from) - step / 2.0, middle(to) + step / 2.0];
        let mut outline = vec![
            DVec2::new(ends[0], back),
            DVec2::new(ends[1], back),
            DVec2::new(ends[1], root),
        ];
        for k in (0..=(to - from) as u32).rev() {
            let x = middle(from + f64::from(k));
            let half = |y: f64| step / 4.0 - y * slope;
            outline.extend([
                DVec2::new(x + half(root), root),
                DVec2::new(x + half(m), m),
                DVec2::new(x - half(m), m),
                DVec2::new(x - half(root), root),
            ]);
        }
        outline.push(DVec2::new(ends[0], root));
        out.push(Rack {
            name: format!("rack {i}"),
            guides: None,
            gear: r.gear,
            at: l.at[shaft] + DVec2::new(c, s) * (pitch(g) + play(d, g)),
            forwards: DVec2::new(-s, c),
            speed,
            outline,
            low: DVec2::new(ends[0], back),
            high: DVec2::new(ends[1], m),
            z: span(g.at, g.width),
        });
    }
    Ok((out, turn))
}

/// Rack `i`'s guide, if it has one, as a rack that stands still: the box
/// round it, from the plate that carries it. Its outline is its section
/// along the rack's own z and y.
fn guide(d: &MachineDesc, i: usize, r: &Rack) -> Result<Option<Rack>, String> {
    let Some(g) = &d.racks[i].guide else {
        return Ok(None);
    };
    let p = &d.plates[g.plate as usize];
    let [near, far] = span(p.at, p.thickness);
    // The rack's near side to the plate, and the plate's to it.
    let above = p.at > r.z[1];
    let (side, face) = if above { (r.z[1], near) } else { (r.z[0], far) };
    let way = if above { 1.0 } else { -1.0 };
    let gap = (face - side) * way;
    if gap < d.fit + EPS {
        return Err(format!(
            "rack {i}'s guide has no room for a side between the rack and plate {}, {gap:.4} m apart",
            g.plate
        ));
    }
    let root = r.low.y + d.racks[i].back;
    let (floor, bed) = (r.low.y - d.fit - g.wall, r.low.y - d.fit);
    let other = if above { r.z[0] } else { r.z[1] };
    // From the free side to the plate.
    let z = [
        other - way * (d.fit + g.wall),
        other - way * d.fit,
        side + way * d.fit,
        side + way * (d.fit + g.wall).min(gap),
        face,
    ];
    let section = [
        (z[0], floor),
        (z[4], floor),
        (z[4], bed),
        (z[3], bed),
        (z[3], root),
        (z[2], root),
        (z[2], bed),
        (z[1], bed),
        (z[1], root),
        (z[0], root),
    ]
    .map(|(z, y)| DVec2::new(z, y));
    let half = DVec2::X * g.length / 2.0;
    let guide = Rack {
        name: format!("rack {i}'s guide"),
        guides: Some(i),
        gear: r.gear,
        at: r.at,
        forwards: r.forwards,
        speed: 0.0,
        outline: section.to_vec(),
        low: DVec2::Y * floor - half,
        high: DVec2::Y * root + half,
        z: [z[0].min(face), z[0].max(face)],
    };
    let through = |p: &wire::MachinePlate| meet(guide.z, span(p.at, p.thickness));
    if let Some(k) = d.plates.iter().position(through) {
        return Err(format!("rack {i}'s guide runs through plate {k}"));
    }
    // Where its floor meets the plate.
    for (x, y) in [(-0.5, floor), (0.5, floor), (0.5, bed), (-0.5, bed)] {
        let c = r.at + r.to_machine(DVec2::new(x * g.length, y));
        if !within(&p.outline, c) {
            return Err(format!(
                "rack {i}'s guide reaches past plate {}'s edge",
                g.plate
            ));
        }
    }
    Ok(Some(guide))
}

fn within(ring: &[Vec2], p: DVec2) -> bool {
    let mut inside = false;
    for i in 0..ring.len() {
        let (a, b) = (ring[i].as_dvec2(), ring[(i + 1) % ring.len()].as_dvec2());
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / (b.y - a.y) * (b.x - a.x) {
            inside = !inside;
        }
    }
    inside
}

impl Rack {
    /// A guide's section, as long as its box.
    fn channel(&self) -> Mesh {
        let mut shape: Vec<Vec2> = self.outline.iter().map(|p| p.as_vec2()).collect();
        // Counter-clockwise whichever side its plate is on.
        let area: f32 = (0..shape.len())
            .map(|i| shape[i].perp_dot(shape[(i + 1) % shape.len()]))
            .sum();
        if area < 0.0 {
            shape.reverse();
        }
        let holes = Vec::new();
        // Its section's x, y and the way it runs: z, y and backwards.
        let mut m = solid(&ShapePoints { shape, holes }, [self.low.x, self.high.x]);
        let turn = |v: [f32; 3]| {
            let [z, y, x] = v.map(f64::from);
            self.to_machine(DVec2::new(-x, y)).extend(z)
        };
        for p in &mut m.positions {
            *p = (self.at.extend(0.0) + turn(*p)).as_vec3().to_array();
        }
        (m.normals.iter_mut()).for_each(|n| *n = turn(*n).as_vec3().to_array());
        m
    }
}

/// How far a rack slides while shaft 0 turns between `turn`.
fn slide(r: &Rack, turn: [f64; 2]) -> [f64; 2] {
    let [a, b] = turn.map(|t| t * r.speed);
    [a.min(b), a.max(b)]
}

/// No rack runs into another part while shaft 0 turns between `turn`, nor
/// any into the guides that follow the racks in `racks`. A plate in a rack's
/// way would be in its gear's.
fn racks_clear(d: &MachineDesc, l: &Layout, racks: &[Rack], turn: [f64; 2]) -> Result<(), String> {
    let all = rounds(d, l);
    for (i, r) in racks.iter().enumerate() {
        let name = &r.name;
        let other = all.iter().filter(|o| o.gear != Some(r.gear));
        for o in other.filter(|o| meet(r.z, o.z)) {
            if r.off(o.at, [0.0, 0.0]) < o.radius - EPS {
                return Err(format!("{name} and {} overlap", o.name));
            }
            let [back, on] = slide(r, turn);
            for (s, way) in [([back, 0.0], back), ([0.0, on], on)] {
                if r.off(o.at, s) < o.radius - EPS {
                    return Err(format!(
                        "{name} runs into {} on its way to {way:.4} m",
                        o.name
                    ));
                }
            }
        }
        for (j, o) in racks[..i].iter().enumerate() {
            if !meet(r.z, o.z) || r.guides == Some(j) {
                continue;
            }
            // Two boxes are in one place while their shadows are on each
            // of their axes, over one stretch of the turn for each.
            let (gap, way) = (
                r.middle() - o.middle(),
                r.forwards * r.speed - o.forwards * o.speed,
            );
            let [mut a, mut b] = turn;
            for u in [r, o].iter().flat_map(|r| [r.forwards, r.forwards.perp()]) {
                let (x, v) = (gap.dot(u), way.dot(u));
                let reach = r.half(u) + o.half(u) - EPS;
                if v.abs() > EPS * EPS {
                    let ends = [(-reach - x) / v, (reach - x) / v];
                    a = a.max(ends[0].min(ends[1]));
                    b = b.min(ends[0].max(ends[1]));
                } else if x.abs() >= reach {
                    b = f64::NEG_INFINITY;
                }
            }
            if a < b {
                return Err(match a <= 0.0 && b >= 0.0 {
                    true => format!("{} and {name} overlap", o.name),
                    false => {
                        let near = if a > 0.0 { a } else { b };
                        format!(
                            "{} and {name} run into each other with shaft 0 turned {:.1} degrees",
                            o.name,
                            near.to_degrees()
                        )
                    }
                });
            }
        }
    }
    Ok(())
}

/// A round solid of a machine: whose it is, its middle, radius and span.
struct Round {
    name: String,
    shaft: Option<u32>,
    gear: Option<u32>,
    at: DVec2,
    radius: f64,
    z: [f64; 2],
}

fn rounds(d: &MachineDesc, l: &Layout) -> Vec<Round> {
    let mut out = Vec::new();
    for (i, s) in d.shafts.iter().enumerate() {
        out.push(Round {
            name: format!("shaft {i}"),
            shaft: Some(i as u32),
            gear: None,
            at: l.at[i],
            radius: s.radius,
            z: [s.from, s.to],
        });
    }
    for (i, g) in d.gears.iter().enumerate() {
        out.push(Round {
            name: format!("gear {i}"),
            shaft: Some(g.shaft),
            gear: Some(i as u32),
            at: l.at[g.shaft as usize],
            radius: tip(g),
            z: span(g.at, g.width),
        });
    }
    for (i, b) in d.bearings.iter().enumerate() {
        out.push(Round {
            name: format!("bearing {i}"),
            shaft: Some(b.shaft),
            gear: None,
            at: l.at[b.shaft as usize],
            radius: b.outer,
            z: span(b.at, b.width),
        });
    }
    for (i, b) in d.bolts.iter().enumerate() {
        let [a, z] = grip(d, b).unwrap_or_default();
        out.push(Round {
            name: format!("bolt {i}"),
            shaft: None,
            gear: None,
            at: b.at.as_dvec2(),
            radius: HEAD * b.radius,
            z: [a - 2.0 * b.radius, z + 2.0 * b.radius],
        });
    }
    out
}

/// A bolt's head and nut, across their corners, in the bolt's radii.
const HEAD: f64 = 1.8;

/// The outer faces of the plates a bolt goes through.
fn grip(d: &MachineDesc, b: &wire::MachineBolt) -> Option<[f64; 2]> {
    (b.plates.iter())
        .filter_map(|p| d.plates.get(*p as usize))
        .map(|p| span(p.at, p.thickness))
        .reduce(|a, b| [a[0].min(b[0]), a[1].max(b[1])])
}

/// No two parts in one place.
fn clear(d: &MachineDesc, l: &Layout) -> Result<(), String> {
    let all = rounds(d, l);
    let shafts = d.shafts.len();
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate().skip(i + 1) {
            if !meet(a.z, b.z) {
                continue;
            }
            if a.shaft.is_some() && a.shaft == b.shaft {
                // What sits on a shaft goes round it, beside the others.
                if i >= shafts && j >= shafts {
                    return Err(format!("{} and {} overlap on their shaft", a.name, b.name));
                }
                continue;
            }
            let mesh = a.gear.is_some()
                && b.gear.is_some()
                && (d.meshes.iter()).any(|m| {
                    [Some(m.a), Some(m.b)] == [a.gear, b.gear]
                        || [Some(m.b), Some(m.a)] == [a.gear, b.gear]
                });
            let gap = a.at.distance(b.at) - a.radius - b.radius;
            if !mesh && gap < -EPS {
                return Err(format!(
                    "{} and {} overlap by {:.4} m",
                    a.name, b.name, -gap
                ));
            }
        }
    }
    for (i, p) in d.plates.iter().enumerate() {
        let z = span(p.at, p.thickness);
        if let Some(g) = all.iter().find(|r| r.gear.is_some() && meet(r.z, z)) {
            return Err(format!("{} runs through plate {i}", g.name));
        }
    }
    Ok(())
}

/// The middles and radii of the holes in plate `i`: one for each bearing
/// seated in it, shaft through it and bolt.
fn holes(d: &MachineDesc, l: &Layout, i: usize) -> Vec<(String, DVec2, f64)> {
    let z = span(d.plates[i].at, d.plates[i].thickness);
    let mut out = Vec::new();
    for (k, s) in d.shafts.iter().enumerate() {
        let seat = (d.bearings.iter())
            .filter(|b| b.shaft as usize == k && meet(span(b.at, b.width), z))
            .map(|b| b.outer)
            .reduce(f64::max);
        let radius = match seat {
            Some(r) => r,
            // Turning free of the plate.
            None if meet([s.from, s.to], z) => s.radius + (2.0 * d.fit).max(0.1 * s.radius),
            None => continue,
        };
        out.push((format!("shaft {k}'s hole"), l.at[k], radius));
    }
    for (k, b) in d.bolts.iter().enumerate() {
        if b.plates.contains(&(i as u32)) {
            out.push((
                format!("bolt {k}'s hole"),
                b.at.as_dvec2(),
                b.radius + d.fit,
            ));
        }
    }
    out
}

/// A plate's outline, counter-clockwise, and its holes, each clear of the
/// others and of the plate's edge.
fn plate(d: &MachineDesc, l: &Layout, i: usize) -> Result<ShapePoints, String> {
    let p = &d.plates[i];
    finite(&format!("plate {i}'s place"), p.at)?;
    positive(&format!("plate {i}'s thickness"), p.thickness)?;
    let mut ring: Vec<DVec2> = p.outline.iter().map(|q| q.as_dvec2()).collect();
    let n = ring.len();
    let area: f64 = (0..n).map(|k| ring[k].perp_dot(ring[(k + 1) % n])).sum();
    if n < 3 || !area.is_finite() || area.abs() < EPS * EPS {
        return Err(format!("plate {i}'s outline has no area"));
    }
    if area < 0.0 {
        ring.reverse();
    }
    let holes = holes(d, l, i);
    for (k, (name, c, r)) in holes.iter().enumerate() {
        let mut inside = false;
        let mut edge = f64::INFINITY;
        for j in 0..n {
            let (a, b) = (ring[j], ring[(j + 1) % n]);
            let e = b - a;
            let t = ((*c - a).dot(e) / e.length_squared().max(EPS * EPS)).clamp(0.0, 1.0);
            edge = edge.min(c.distance(a + e * t));
            if (a.y > c.y) != (b.y > c.y) && c.x < a.x + (c.y - a.y) / (b.y - a.y) * e.x {
                inside = !inside;
            }
        }
        if !inside || edge < r + EPS {
            return Err(format!("{name} breaks out of plate {i}'s edge"));
        }
        if let Some((other, ..)) = holes[..k]
            .iter()
            .find(|(_, q, s)| c.distance(*q) < r + s + EPS)
        {
            return Err(format!("{other} and {name} run together in plate {i}"));
        }
    }
    Ok(ShapePoints {
        shape: ring.iter().map(|q| q.as_vec2()).collect(),
        holes: (holes.iter())
            .map(|(_, c, r)| circle(*c, *r, SIDES, true))
            .collect(),
    })
}

fn circle(c: DVec2, r: f64, n: u32, hole: bool) -> Vec<Vec2> {
    (0..n)
        .map(|k| {
            let a = TAU * f64::from(k) / f64::from(n) * if hole { -1.0 } else { 1.0 };
            let (s, co) = double::sin_cos(a);
            (c + DVec2::new(co, s) * r).as_vec2()
        })
        .collect()
}

/// `outline` with its holes, solid over `z`.
pub(crate) fn solid(outline: &ShapePoints, z: [f64; 2]) -> Mesh {
    let ring = |v: &[Vec2]| v.iter().map(|p| p.as_dvec2()).collect::<Vec<_>>();
    let s = shape::ShapePoints {
        points: ring(&outline.shape),
        holes: outline.holes.iter().map(|h| ring(h)).collect(),
    };
    let mut m = extrude(
        &[s],
        &Extrude {
            depth: z[1] - z[0],
            bevel_enabled: false,
            ..Extrude::default()
        },
        None,
    );
    (m.positions.iter_mut()).for_each(|p| p[2] = (f64::from(p[2]) + z[0]) as f32);
    m
}

/// A tube about `c`, or with no bore a rod, over `z`.
pub(crate) fn tube(c: DVec2, [bore, radius]: [f64; 2], sides: u32, z: [f64; 2]) -> Mesh {
    let holes = match bore > 0.0 {
        true => vec![circle(c, bore, sides, true)],
        false => Vec::new(),
    };
    let shape = circle(c, radius, sides, false);
    solid(&ShapePoints { shape, holes }, z)
}

fn ball(c: DVec3, r: f64) -> Mesh {
    let (rows, n) = (8u32, 12u32);
    let (mut p, mut m) = (Vec::new(), Mesh::default());
    for i in 0..=rows {
        let (s, co) = double::sin_cos(PI * f64::from(i) / f64::from(rows) - FRAC_PI_2);
        for k in 0..=n {
            let (sa, ca) = double::sin_cos(TAU * f64::from(k) / f64::from(n));
            p.push(DVec3::new(co * ca, co * sa, s));
            m.uvs
                .push([k as f32 / n as f32, i as f32 / rows as f32].map(|x| x * r as f32));
        }
    }
    m.positions = p
        .iter()
        .map(|q| (c + *q * r).as_vec3().to_array())
        .collect();
    m.normals = p.iter().map(|q| q.as_vec3().to_array()).collect();
    for i in 0..rows {
        for k in 0..n {
            let a = i * (n + 1) + k;
            let b = a + n + 1;
            if i > 0 {
                m.indices.extend([a, a + 1, b + 1]);
            }
            if i + 1 < rows {
                m.indices.extend([a, b + 1, b]);
            }
        }
    }
    m
}

pub(crate) fn append(to: &mut Mesh, m: &Mesh) {
    let first = to.positions.len() as u32;
    to.positions.extend(&m.positions);
    to.normals.extend(&m.normals);
    to.uvs.extend(&m.uvs);
    to.indices.extend(m.indices.iter().map(|i| first + i));
}

pub(crate) fn part(label: &str, m: &Mesh) -> wire::MachinePart {
    wire::MachinePart {
        label: label.into(),
        mesh: wire::SplineMesh {
            positions: m.positions.as_flattened().to_vec(),
            normals: m.normals.as_flattened().to_vec(),
            uvs: m.uvs.as_flattened().to_vec(),
            indices: m.indices.clone(),
        },
    }
}

pub fn og_procgen_machine(desc_: Option<&[u8]>) -> Result<MachineResult, String> {
    let d: MachineDesc = wire::decode(desc_, "desc")?;
    check(&d)?;
    check_racks(&d)?;
    let l = layout(&d)?;
    let (mut racks, turn) = racks(&d, &l)?;
    for (i, b) in d.bolts.iter().enumerate() {
        positive(&format!("bolt {i}'s radius"), b.radius)?;
        finite(&format!("bolt {i}'s place"), f64::from(b.at.x + b.at.y))?;
        if let Some(p) = b.plates.iter().find(|p| **p as usize >= d.plates.len()) {
            return Err(format!("bolt {i} is in plate {p} of {}", d.plates.len()));
        }
        if b.plates.is_empty() {
            return Err(format!("bolt {i} holds no plate"));
        }
    }
    let plates = (0..d.plates.len())
        .map(|i| plate(&d, &l, i))
        .collect::<Result<Vec<_>, _>>()?;
    clear(&d, &l)?;
    let mut guides = Vec::new();
    for (i, r) in racks.iter().enumerate() {
        guides.extend(guide(&d, i, r)?);
    }
    let count = racks.len();
    racks.extend(guides);
    racks_clear(&d, &l, &racks, turn)?;
    let guides = racks.split_off(count);

    let mut rotors = Vec::new();
    for (i, s) in d.shafts.iter().enumerate() {
        let mut parts = vec![part(
            "shaft",
            &tube(DVec2::ZERO, [0.0, s.radius], SIDES, [s.from, s.to]),
        )];
        let mut gears = Mesh::default();
        for (k, g) in d.gears.iter().enumerate() {
            if g.shaft as usize != i {
                continue;
            }
            let mut p = gear::profile(&desc(g, s.radius + d.fit))?;
            let (sn, c) = double::sin_cos(l.phase[k]);
            for q in (p.shape.iter_mut()).chain(p.holes.iter_mut().flatten()) {
                *q = DVec2::new(c, sn).rotate(q.as_dvec2()).as_vec2();
            }
            append(&mut gears, &solid(&p, span(g.at, g.width)));
        }
        if !gears.indices.is_empty() {
            parts.push(part("gear", &gears));
        }
        rotors.push(MachineRotor {
            position: l.at[i].extend(0.0).as_vec3(),
            speed: l.speed[i],
            parts,
        });
    }

    let sliders = (racks.iter())
        .map(|r| {
            let [min, max] = slide(r, turn);
            let shape = (r.outline.iter())
                .map(|p| r.to_machine(*p).as_vec2())
                .collect();
            let holes = Vec::new();
            MachineSlider {
                position: r.at.extend(0.0).as_vec3(),
                axis: r.forwards.extend(0.0).as_vec3(),
                speed: r.speed,
                min,
                max,
                parts: vec![part("rack", &solid(&ShapePoints { shape, holes }, r.z))],
            }
        })
        .collect();

    let mut frame = Vec::new();
    let mut plate_mesh = Mesh::default();
    for (p, s) in d.plates.iter().zip(&plates) {
        append(&mut plate_mesh, &solid(s, span(p.at, p.thickness)));
    }
    let (mut rings, mut balls) = (Mesh::default(), Mesh::default());
    for b in &d.bearings {
        let (c, inner) = (l.at[b.shaft as usize], d.shafts[b.shaft as usize].radius);
        // A third of the way each for the rings, the balls between them.
        let wide = b.outer - inner;
        let z = span(b.at, b.width);
        append(
            &mut rings,
            &tube(c, [inner + d.fit, inner + 0.3 * wide], SIDES, z),
        );
        append(
            &mut rings,
            &tube(c, [b.outer - 0.3 * wide, b.outer], SIDES, z),
        );
        let mid = inner + wide / 2.0;
        let r = (0.25 * wide).min(0.45 * b.width);
        let n = (TAU * mid / (2.4 * r)).floor().clamp(3.0, 64.0) as u32;
        for k in 0..n {
            let (s, co) = double::sin_cos(TAU * f64::from(k) / f64::from(n));
            append(
                &mut balls,
                &ball((c + DVec2::new(co, s) * mid).extend(b.at), r),
            );
        }
    }
    let mut bolts = Mesh::default();
    for b in &d.bolts {
        let [z0, z1] = grip(&d, b).expect("a bolt holds a plate");
        let (c, r) = (b.at.as_dvec2(), b.radius);
        append(
            &mut bolts,
            &tube(c, [0.0, r], 24, [z0 - 1.7 * r, z1 + 0.1 * r]),
        );
        append(&mut bolts, &tube(c, [0.0, HEAD * r], 6, [z1, z1 + 1.4 * r]));
        append(&mut bolts, &tube(c, [r, HEAD * r], 6, [z0 - 1.4 * r, z0]));
    }
    let mut channels = Mesh::default();
    (guides.iter()).for_each(|g| append(&mut channels, &g.channel()));
    for (label, m) in [
        ("plate", plate_mesh),
        ("ring", rings),
        ("ball", balls),
        ("bolt", bolts),
        ("guide", channels),
    ] {
        if !m.indices.is_empty() {
            frame.push(part(label, &m));
        }
    }
    Ok(MachineResult {
        rotors,
        sliders,
        frame,
    })
}

//! `og.procgen.machine`: gears placed by their meshes run together, and
//! what cannot stand or turn is refused by name.

use og_api::wire::{self, MachineDesc, MachineResult};
use og_core::glam::{DVec2, Vec2};
use og_generation::og_procgen_machine;

fn build(d: &MachineDesc) -> Result<MachineResult, String> {
    og_procgen_machine(Some(&wire::encode_value(d)))
}

fn shaft() -> wire::MachineShaft {
    wire::MachineShaft {
        radius: 0.01,
        from: 0.0,
        to: 0.1,
        at: None,
    }
}

fn gear(shaft: u32, teeth: u32, at: f64) -> wire::MachineGear {
    wire::MachineGear {
        shaft,
        at,
        width: 0.02,
        teeth,
        module: 0.004,
        pressure: 20.0,
    }
}

fn mesh(a: u32, b: u32, angle: f64) -> wire::MachineMesh {
    wire::MachineMesh { a, b, angle }
}

/// A shaft for each gear of `teeth`, each meshed with the one before it.
fn train(teeth: &[u32], angle: f64) -> MachineDesc {
    MachineDesc {
        shafts: teeth.iter().map(|_| shaft()).collect(),
        gears: (teeth.iter().enumerate())
            .map(|(i, t)| gear(i as u32, *t, 0.05))
            .collect(),
        meshes: (1..teeth.len() as u32)
            .map(|i| mesh(i - 1, i, angle * f64::from(i)))
            .collect(),
        ..MachineDesc::default()
    }
}

/// The outline of rotor `i`'s gears, from the sides of their mesh.
fn outline(m: &MachineResult, i: usize) -> Vec<[DVec2; 2]> {
    let g = &m.rotors[i]
        .parts
        .iter()
        .find(|p| p.label == "gear")
        .unwrap()
        .mesh;
    let p = g.positions.as_chunks::<3>().0;
    let mut out = Vec::new();
    for t in g.indices.as_chunks::<3>().0 {
        let v = t.map(|k| p[k as usize]);
        // A side's triangle has one edge on the front face.
        let low = v.iter().map(|q| q[2]).fold(f32::MAX, f32::min);
        let on: Vec<DVec2> = (v.iter().filter(|q| q[2] - low < 1e-6))
            .map(|q| DVec2::new(q[0].into(), q[1].into()))
            .collect();
        // Not the bore, 1 cm in radius.
        if let [a, b] = on[..]
            && a.length() > 0.02
        {
            out.push([a, b]);
        }
    }
    out
}

/// How far `p` lies outside `ring`, below 0 inside.
fn outside(ring: &[[DVec2; 2]], p: DVec2) -> f64 {
    let (mut inside, mut near) = (false, f64::MAX);
    for [a, b] in ring {
        let e = *b - *a;
        let t = ((p - *a).dot(e) / e.length_squared()).clamp(0.0, 1.0);
        near = near.min(p.distance(*a + e * t));
        if (a.y > p.y) != (b.y > p.y) && p.x < a.x + (p.y - a.y) / e.y * e.x {
            inside = !inside;
        }
    }
    if inside { -near } else { near }
}

/// The least gap between the gears of rotors `i` and `j` with shaft 0
/// turned `angle`.
fn gap(m: &MachineResult, [i, j]: [usize; 2], angle: f64) -> f64 {
    let turn = |k: usize| DVec2::from_angle(angle * m.rotors[k].speed);
    let at = |k: usize| m.rotors[k].position.truncate().as_dvec2();
    let [a, b] = [i, j].map(|k| outline(m, k));
    let to =
        |p: DVec2, i: usize, j: usize| turn(j).conjugate_rotate(at(i) + turn(i).rotate(p) - at(j));
    let one = |a: &[[DVec2; 2]], b: &[[DVec2; 2]], i, j| {
        (a.iter().flat_map(|[p, q]| [*p, p.midpoint(*q)]))
            .map(|p| outside(b, to(p, i, j)))
            .fold(f64::MAX, f64::min)
    };
    one(&a, &b, i, j).min(one(&b, &a, j, i))
}

trait Conjugate {
    fn conjugate_rotate(self, p: DVec2) -> DVec2;
}

impl Conjugate for DVec2 {
    fn conjugate_rotate(self, p: DVec2) -> DVec2 {
        DVec2::new(self.x, -self.y).rotate(p)
    }
}

#[test]
fn meshed_gears_touch_and_never_cross_as_they_turn() {
    for (teeth, angle, backlash) in [
        (&[18, 47][..], 37.0, 0.0),
        (&[24, 24], 0.0, 0.0),
        (&[75, 20], -110.0, 0.0002),
        // The one in the middle meshes on both sides.
        (&[20, 31, 45], 25.0, 0.0),
    ] {
        let mut d = train(teeth, angle);
        d.backlash = backlash;
        let m = build(&d).unwrap();
        for i in 1..teeth.len() {
            for k in 0..9 {
                // Through a tooth and on.
                let a = f64::from(k) * 0.13 * std::f64::consts::TAU / f64::from(teeth[0]);
                let g = gap(&m, [i - 1, i], a);
                // The outlines' chords stand up to some microns off the
                // involutes they follow.
                assert!(
                    g > -1.5e-5 && g < 2e-5 + backlash,
                    "{teeth:?} pair {i} turned {k}: {g}"
                );
            }
        }
    }
}

#[test]
fn a_train_turns_by_its_teeth_and_places_its_shafts() {
    // 20 drives 60 on a second shaft, whose 18 drives 54: a ninth.
    let mut d = train(&[20, 60, 54], 0.0);
    d.gears[2].at = 0.08;
    d.gears.push(gear(1, 18, 0.08));
    d.meshes = vec![mesh(0, 1, 90.0), mesh(3, 2, 0.0)];
    let m = build(&d).unwrap();
    let speeds: Vec<f64> = m.rotors.iter().map(|r| r.speed).collect();
    for (got, want) in speeds.iter().zip([1.0, -1.0 / 3.0, 1.0 / 9.0]) {
        assert!((got - want).abs() < 1e-9, "{speeds:?}");
    }
    let at: Vec<Vec2> = m.rotors.iter().map(|r| r.position.truncate()).collect();
    assert!(at[1].distance(Vec2::new(0.0, 0.16)) < 1e-6, "{at:?}");
    assert!(at[2].distance(Vec2::new(0.144, 0.16)) < 1e-6, "{at:?}");
}

#[test]
fn a_hole_is_as_wide_as_what_goes_through_it() {
    let mut d = train(&[24, 40], 0.0);
    d.fit = 0.0005;
    d.bearings = vec![wire::MachineBearing {
        shaft: 1,
        at: 0.01,
        width: 0.01,
        outer: 0.022,
    }];
    d.plates = vec![wire::MachinePlate {
        at: 0.01,
        thickness: 0.01,
        outline: [(-0.1, -0.1), (0.25, -0.1), (0.25, 0.1), (-0.1, 0.1)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec(),
    }];
    d.bolts = vec![wire::MachineBolt {
        at: Vec2::new(-0.08, 0.08),
        radius: 0.004,
        plates: vec![0],
    }];
    let m = build(&d).unwrap();
    let plate = &m.frame.iter().find(|p| p.label == "plate").unwrap().mesh;
    let near = |c: Vec2| {
        (plate.positions.as_chunks::<3>().0.iter())
            .map(|p| c.distance(Vec2::new(p[0], p[1])))
            .fold(f32::MAX, f32::min)
    };
    assert!((near(m.rotors[1].position.truncate()) - 0.022).abs() < 1e-6);
    assert!((near(Vec2::new(-0.08, 0.08)) - 0.0045).abs() < 1e-6);
    // No bearing: the shaft turns free of it.
    assert!(near(Vec2::ZERO) > 0.0105);
}

#[test]
fn what_cannot_be_built_is_refused_by_name() {
    type Break = fn(&mut MachineDesc);
    let cases: [(&str, Break); 9] = [
        ("gears 0 and 1 do not mesh: their modules", |d| {
            d.gears[1].module = 0.005
        }),
        ("gears 0 and 1 do not mesh: their pressure", |d| {
            d.gears[1].pressure = 25.0
        }),
        ("gears 0 and 1 do not mesh: they stand", |d| {
            d.gears[1].at = 0.08
        }),
        ("shafts 0 and 1 are 0.1300 m apart", |d| {
            d.shafts[1].at = Some(Vec2::new(0.13, 0.0))
        }),
        ("shaft 1 has no place", |d| d.meshes.clear()),
        // Three gears each on the next turn no way.
        ("the gears lock", |d| {
            d.shafts.push(shaft());
            d.gears[1].teeth = 24;
            d.gears.push(gear(2, 24, 0.05));
            d.meshes = vec![mesh(0, 1, 0.0), mesh(1, 2, 120.0), mesh(2, 0, 0.0)];
        }),
        ("gear 2 and bearing 0 overlap", |d| {
            d.gears.push(gear(0, 18, 0.08));
            d.bearings.push(wire::MachineBearing {
                shaft: 0,
                at: 0.09,
                width: 0.01,
                outer: 0.02,
            });
        }),
        ("gear 0: gear needs", |d| d.gears[0].teeth = 7),
        ("shaft 1's hole breaks out of plate 0", |d| {
            d.plates.push(wire::MachinePlate {
                at: 0.01,
                thickness: 0.01,
                outline: [(-0.05, -0.05), (0.13, -0.05), (0.13, 0.05), (-0.05, 0.05)]
                    .map(|(x, y)| Vec2::new(x, y))
                    .to_vec(),
            })
        }),
    ];
    assert!(build(&train(&[24, 40], 0.0)).is_ok());
    for (want, spoil) in cases {
        let mut d = train(&[24, 40], 0.0);
        spoil(&mut d);
        let got = build(&d).err().unwrap_or_default();
        assert!(got.contains(want), "{want:?}, not {got:?}");
    }
}

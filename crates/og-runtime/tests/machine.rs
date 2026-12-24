//! `og.procgen.machine`: gears placed by their meshes run together, and
//! what cannot stand or turn is refused by name. Its speeds and ends are
//! what joints take, so a motor runs it as it was laid out.

use og_api::wire::{self, MachineDesc, MachineResult};
use og_core::glam::{DVec2, Vec2, Vec3};
use og_ecs::{Entity, World, WorldDesc};
use og_generation::og_procgen_machine;
use og_physics::*;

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

/// The outline of rotor `i`'s gears.
fn outline(m: &MachineResult, i: usize) -> Vec<[DVec2; 2]> {
    let parts = &m.rotors[i].parts;
    let gears = parts.iter().find(|p| p.label == "gear").unwrap();
    // Not the bore, 1 cm in radius.
    (sides(&gears.mesh).into_iter())
        .filter(|[a, _]| a.length() > 0.02)
        .collect()
}

/// The outline of a solid along z, from its mesh's sides.
fn sides(g: &wire::SplineMesh) -> Vec<[DVec2; 2]> {
    let p = g.positions.as_chunks::<3>().0;
    let mut out = Vec::new();
    for t in g.indices.as_chunks::<3>().0 {
        let v = t.map(|k| p[k as usize]);
        // A side's triangle has one edge on the front face.
        let low = v.iter().map(|q| q[2]).fold(f32::MAX, f32::min);
        let on: Vec<DVec2> = (v.iter().filter(|q| q[2] - low < 1e-6))
            .map(|q| DVec2::new(q[0].into(), q[1].into()))
            .collect();
        if let [a, b] = on[..] {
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

fn rack(gear: u32, angle: f64, min: f64, max: f64) -> wire::MachineRack {
    wire::MachineRack {
        gear,
        angle,
        min,
        max,
        back: 0.01,
        guide: None,
    }
}

/// A gear on a plate behind it and a rack below in a guide.
fn guided() -> MachineDesc {
    let mut d = train(&[24], 0.0);
    d.fit = 0.0005;
    d.racks = vec![rack(0, -90.0, -0.05, 0.05)];
    d.racks[0].guide = Some(wire::MachineGuide {
        plate: 0,
        wall: 0.004,
        length: 0.06,
    });
    d.plates = vec![wire::MachinePlate {
        at: 0.02,
        thickness: 0.01,
        outline: [(-0.1, -0.1), (0.1, -0.1), (0.1, 0.1), (-0.1, 0.1)]
            .map(|(x, y)| Vec2::new(x, y))
            .to_vec(),
    }];
    d
}

#[test]
fn a_guide_holds_its_rack_on_a_plate_and_leaves_it_room() {
    // The plate behind the gear, then before it.
    for (plate, face) in [(0.02, 0.025), (0.08, 0.075)] {
        let mut d = guided();
        d.plates[0].at = plate;
        let m = build(&d).unwrap();
        let guide = m.frame.iter().find(|p| p.label == "guide").unwrap();
        let of = |p: &wire::MachinePart, k: usize| {
            (p.mesh.positions.as_chunks::<3>().0.iter())
                .map(|q| q[k])
                .fold([f32::MAX, f32::MIN], |[a, b], x| [a.min(x), b.max(x)])
        };
        let near = |a: f32, b: f32| (a - b).abs() < 1e-6;
        let ([x0, x1], [y0, y1], [z0, z1]) = (of(guide, 0), of(guide, 1), of(guide, 2));
        assert!(near(x0, -0.03) && near(x1, 0.03), "{x0} {x1}");
        // It reaches the plate, and past the rack on its other side.
        let ends = if plate < 0.05 { [z0, z1] } else { [z1, z0] };
        let free = if plate < 0.05 { 0.0645 } else { 0.0355 };
        assert!(near(ends[0], face) && near(ends[1], free), "{ends:?}");
        // Its floor lies under the rack, its sides end below the teeth.
        let bar = of(&m.sliders[0].parts[0], 1);
        let low = bar[0] + m.sliders[0].position.y;
        assert!(near(y0, low - 0.0045) && near(y1, low + 0.01), "{y0} {y1}");
        // Closed, and facing out: its volume is its section's.
        let p = guide.mesh.positions.as_chunks::<3>().0;
        let v = |i: u32| og_core::glam::Vec3::from_array(p[i as usize]).as_dvec3();
        let volume: f64 = (guide.mesh.indices.as_chunks::<3>().0.iter())
            .map(|t| v(t[0]).dot(v(t[1]).cross(v(t[2]))) / 6.0)
            .sum();
        // A floor 39.5 mm by 4 and two sides 4 by 10.5.
        let want = 0.06 * (0.0395 * 0.004 + 2.0 * 0.004 * 0.0105);
        assert!((volume / want - 1.0).abs() < 1e-3, "{volume}, not {want}");
    }
}

#[test]
fn a_rack_touches_its_gear_and_never_crosses_it_from_end_to_end() {
    for (teeth, on, angle, [min, max], pressure, backlash) in [
        (&[24][..], 0, 0.0, [0.0, 0.15], 20.0, 0.0),
        (&[18], 0, 133.0, [-0.07, 0.02], 25.0, 0.0003),
        // Driven the other way round, the gear stands turned.
        (&[20, 33], 1, 60.0, [-0.11, 0.31], 20.0, 0.0),
    ] {
        let mut d = train(teeth, 37.0);
        d.backlash = backlash;
        d.gears.iter_mut().for_each(|g| g.pressure = pressure);
        d.racks = vec![rack(on, angle, min, max)];
        let m = build(&d).unwrap();
        let s = &m.sliders[0];
        let r = &m.rotors[on as usize];
        assert!((s.min - min).abs() < 1e-12 && (s.max - max).abs() < 1e-12);
        let pitch = 0.002 * f64::from(teeth[on as usize]);
        assert!((s.speed - pitch * r.speed).abs() < 1e-9, "{}", s.speed);
        let (gear, bar) = (outline(&m, on as usize), sides(&s.parts[0].mesh));
        for k in 0..=40 {
            let slid = min + (max - min) * f64::from(k) / 40.0;
            let turn = DVec2::from_angle(slid / s.speed * r.speed);
            let from = (s.position - r.position).truncate().as_dvec2()
                + s.axis.truncate().as_dvec2() * slid;
            let points = |o: &[[DVec2; 2]]| -> Vec<DVec2> {
                o.iter().flat_map(|[p, q]| [*p, p.midpoint(*q)]).collect()
            };
            let on_bar = (points(&gear).into_iter()).map(|p| outside(&bar, turn.rotate(p) - from));
            let on_gear =
                (points(&bar).into_iter()).map(|p| outside(&gear, turn.conjugate_rotate(p + from)));
            let g = on_bar.chain(on_gear).fold(f64::MAX, f64::min);
            assert!(
                g > -1.5e-5 && g < 2e-5 + backlash,
                "{teeth:?} slid {slid}: {g}"
            );
        }
    }
}

#[test]
fn a_machine_stops_where_its_first_rack_ends() {
    // 48 teeth turn half as fast as 24 and the other way; both racks slide
    // as fast, to different ends.
    let mut d = train(&[24, 48], 0.0);
    d.racks = vec![rack(0, 180.0, -0.01, 0.2), rack(1, 0.0, -0.05, 0.03)];
    let m = build(&d).unwrap();
    let ends: Vec<[f64; 2]> = m.sliders.iter().map(|s| [s.min, s.max]).collect();
    let want = [[-0.01, 0.05], [-0.05, 0.01]];
    let apart = |a: &[f64; 2], b: &[f64; 2]| (a[0] - b[0]).abs().max((a[1] - b[1]).abs());
    assert!(
        ends.iter().zip(&want).all(|(a, b)| apart(a, b) < 1e-9),
        "{ends:?}"
    );
}

/// `m` as bodies on a fixed frame: each rotor on a hinge and each slider on
/// a slide, all following shaft 0's hinge, which a motor turns at `speed`.
fn driven(m: &MachineResult, speed: f32) -> (World, Vec<Entity>) {
    let mut w = World::new(&WorldDesc::default()).unwrap();
    w.register::<Transform>().unwrap();
    let still = Physics {
        gravity: Vec3::ZERO,
        ..Physics::default()
    };
    install(&mut w, still).unwrap();
    let mut part = |at: Vec3, body: RigidBody, joint: Option<Joint>| {
        // The joints alone hold the parts: the shapes touch nothing.
        let shape = Collider {
            sensor: true,
            ..Collider::cuboid(Vec3::splat(0.1))
        };
        let e = w.spawn((Transform::at(at), body, shape)).unwrap();
        if let Some(joint) = joint {
            w.insert(e, joint).unwrap();
        }
        e
    };
    let frame = part(Vec3::ZERO, RigidBody::fixed(), None);
    let body = RigidBody {
        can_sleep: false,
        mass: 1.0,
        ..RigidBody::dynamic()
    };
    let on = |at: Vec3, axis: Vec3, kind: u32| Joint {
        kind,
        axis,
        other: frame.to_bits(),
        other_anchor: at,
        multibody: true,
        ..Joint::default()
    };
    let mut parts: Vec<Entity> = Vec::new();
    for r in &m.rotors {
        let hinge = on(r.position, Vec3::Z, JOINT_REVOLUTE);
        let joint = match parts.first() {
            None => Joint {
                motor: MOTOR_VELOCITY,
                motor_target: speed,
                motor_stiffness: 200.0,
                motor_max_force: 20.0,
                ..hinge
            },
            Some(first) => Joint {
                follow: first.to_bits(),
                ratio: r.speed as f32,
                ..hinge
            },
        };
        parts.push(part(r.position, body, Some(joint)));
    }
    for s in &m.sliders {
        let joint = Joint {
            follow: parts[0].to_bits(),
            ratio: s.speed as f32,
            limits: true,
            min: s.min as f32,
            max: s.max as f32,
            ..on(s.position, s.axis, JOINT_PRISMATIC)
        };
        parts.push(part(s.position, body, Some(joint)));
    }
    (w, parts)
}

#[test]
fn a_motor_runs_the_train_and_its_racks_in_mesh_until_the_first_rack_ends() {
    let mut d = train(&[24, 48, 30], 20.0);
    d.backlash = 0.0004;
    // One way the first rack ends first, the other way the second.
    d.racks = vec![rack(1, -60.0, -0.05, 0.2), rack(2, 90.0, -0.12, 0.09)];
    let m = build(&d).unwrap();
    let outlines: Vec<Vec<[DVec2; 2]>> = (0..3)
        .map(|i| outline(&m, i))
        .chain(m.sliders.iter().map(|s| sides(&s.parts[0].mesh)))
        .collect();
    // 24 teeth of 4 mm: the train's pitch line runs 48 mm a radian.
    for (speed, slid) in [(1.0f32, [-0.05f64, 0.05]), (-1.0, [0.12, -0.12])] {
        let (mut w, parts) = driven(&m, speed);
        for tick in 0..=400 {
            w.step().unwrap();
            if tick % 25 != 0 {
                continue;
            }
            let poses: Vec<(DVec2, DVec2)> = (parts.iter())
                .map(|e| {
                    let t = w.get::<Transform>(*e).unwrap();
                    let x = (t.quaternion * Vec3::X).as_dvec3().truncate();
                    (t.position.as_dvec3().truncate(), x.normalize())
                })
                .collect();
            let clear = |a: usize, b: usize| {
                let ((at, turn), (to, back)) = (poses[a], poses[b]);
                (outlines[a].iter().flat_map(|[p, q]| [*p, p.midpoint(*q)]))
                    .map(|p| back.conjugate_rotate(at + turn.rotate(p) - to))
                    .map(|p| outside(&outlines[b], p))
                    .fold(f64::MAX, f64::min)
            };
            for (a, b) in [(0, 1), (1, 2), (1, 3), (2, 4)] {
                let g = clear(a, b).min(clear(b, a));
                assert!(
                    g > -1.5e-5 && g < 2e-5 + d.backlash,
                    "at {speed}, parts {a} and {b} at tick {tick}: {g}"
                );
            }
        }
        // It stands where that rack ends, the motor still pushing.
        let turned = f64::from(speed) * slid[0].abs() / 0.048;
        let want = [turned, -turned / 2.0, turned * 0.8, slid[0], slid[1]];
        let at = parts.iter().map(|e| w.get::<Joint>(*e).unwrap().value);
        for (k, (at, want)) in at.zip(want).enumerate() {
            let near = if k < 3 { 5e-3 } else { 2e-4 };
            assert!(
                (f64::from(at) - want).abs() < near,
                "at {speed}, part {k} stands at {at}, not {want}"
            );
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
    let cases: [(&str, Break); 18] = [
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
        ("rack 0 slides from 0 or less", |d| {
            d.racks = vec![rack(0, 180.0, 0.01, 0.1)]
        }),
        ("rack 0 and shaft 2 overlap", |d| {
            d.racks = vec![rack(0, 180.0, 0.0, 0.1)];
            post(d, -0.065, 0.0);
        }),
        // It slides down on the gear's left as shaft 0 turns.
        ("rack 0 runs into shaft 2 on its way to 0.1000 m", |d| {
            d.racks = vec![rack(0, 180.0, 0.0, 0.1)];
            post(d, -0.065, -0.1);
        }),
        ("rack 0 is on gear 2, whose shaft 2", |d| {
            post(d, 0.0, 0.5);
            d.gears.push(gear(2, 24, 0.05));
            d.racks = vec![rack(2, 0.0, 0.0, 0.1)];
        }),
        ("rack 0's guide is on plate 1 of 1", |d| {
            *d = guided();
            d.racks[0].guide.as_mut().unwrap().plate = 1;
        }),
        ("rack 0's guide reaches past plate 0's edge", |d| {
            *d = guided();
            d.racks[0].guide.as_mut().unwrap().length = 0.21;
        }),
        // Beside the rack where it stands and wherever it slides.
        ("rack 0's guide and shaft 1 overlap", |d| {
            *d = guided();
            d.shafts.push(wire::MachineShaft {
                from: 0.03,
                to: 0.036,
                at: Some(Vec2::new(0.0, -0.065)),
                ..shaft()
            });
        }),
        ("runs through plate 1", |d| {
            *d = guided();
            d.plates.push(wire::MachinePlate {
                at: 0.03,
                thickness: 0.004,
                ..d.plates[0].clone()
            });
        }),
        ("rack 0 and rack 1 run into each other", |d| {
            d.meshes[0].angle = 45.0;
            d.racks = vec![rack(0, 180.0, 0.0, 0.15), rack(0, 270.0, 0.0, 0.15)];
        }),
    ];
    fn post(d: &mut MachineDesc, x: f32, y: f32) {
        d.shafts.push(wire::MachineShaft {
            at: Some(Vec2::new(x, y)),
            ..shaft()
        });
    }
    assert!(build(&train(&[24, 40], 0.0)).is_ok());
    for (want, spoil) in cases {
        let mut d = train(&[24, 40], 0.0);
        spoil(&mut d);
        let got = build(&d).err().unwrap_or_default();
        assert!(got.contains(want), "{want:?}, not {got:?}");
    }
}

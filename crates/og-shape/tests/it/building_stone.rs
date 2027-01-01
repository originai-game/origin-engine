//! A building whose walls are laid of stones: its openings are where its
//! panels' would be, and what a break took is gone with all that lay on it.

use glam::{DVec2, Vec2, Vec3};
use og_core::form::Form;
use og_core::math::double;
use og_shape::generators::Mesh;
use og_shape::generators::building::{
    Building, Built, FacadePart, FacadeUse, Foundation, Ground, Interior, Level, Opening, Roof,
    RoofKind, Ruin, Sides, Size, Stairs, Steps, Stonework, Storey, build,
};
use og_shape::generators::masonry::Masonry;

/// A tower of three storeys on `sides` sides, `radius` out to its corners,
/// its first edge facing +z, a gate 1.5 m wide in its front.
fn tower(sides: u32, radius: f64, ruin: Option<Ruin>) -> Building {
    let part = |size, opening| FacadePart {
        size,
        length: if opening == Some(0) { 2.4 } else { 1.0 },
        opening,
    };
    let half = std::f64::consts::PI / f64::from(sides);
    Building {
        footprint: (0..sides)
            .map(|i| {
                let t = 2.0 * half * f64::from(i) - half;
                let (s, c) = double::sin_cos(t);
                DVec2::new(radius * s, radius * c)
            })
            .collect(),
        plot: Vec::new(),
        faces: Vec::new(),
        joined: Vec::new(),
        seed: 4,
        form: Form::LIFE,
        ground: None,
        foundation: Foundation {
            level: Level::Fixed,
            height: 0.0,
            plinth: 0.0,
            depth: 0.4,
        },
        storeys: vec![
            Storey {
                height: 3.4,
                inset: 0.0,
                slab: 0.2,
                rooms: Vec::new(),
            };
            3
        ],
        wall: 1.0,
        stonework: Some(Stonework {
            laid: Masonry {
                course: 0.32,
                length: 0.55,
                vary: 0.5,
                bed: 0.28,
                joint: 0.012,
                recess: 0.03,
                ease: 0.012,
                rough: 0.02,
                relief: 0.008,
                chip: 0.15,
                chip_size: 0.06,
                snap: 0.6,
                bite: 0.4,
                tone: 0.2,
                hue: 0.03,
                turn: 2.0,
                form: Form::LIFE,
            },
            ring: 0.42,
            ruin,
        }),
        openings: vec![Opening {
            width: 1.5,
            height: 2.6,
            sill: 0.0,
            rise: 0.75,
            kind: 0,
            depth: 0.1,
            dressing: None,
        }],
        facades: vec![vec![
            part(Size::Fill, None),
            part(Size::Abs, Some(0)),
            part(Size::Fill, None),
        ]],
        uses: vec![FacadeUse {
            facade: 0,
            from: 0,
            to: 0,
            sides: Sides::Front,
        }],
        roof: Roof {
            kind: RoofKind::Flat,
            angle: 0.0,
            upper: 0.0,
            rise: 0.0,
            overhang: 0.0,
            thickness: 0.2,
            parapet: 0.9,
            coping: 0.0,
            chimneys: None,
        },
        interior: None,
        steps: Steps {
            riser: 0.0,
            tread: 0.3,
            margin: 0.0,
        },
        corner: None,
        courses: Vec::new(),
        quoins: None,
    }
}

/// How far a line from `p` along `d` goes before it meets `m`.
fn hit(m: &Mesh, p: Vec3, d: Vec3) -> Option<f32> {
    m.indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|t| {
            let [a, b, c] = t.map(|i| Vec3::from_array(m.positions[i as usize]));
            let (e, f) = (b - a, c - a);
            let q = d.cross(f);
            let det = e.dot(q);
            if det.abs() < 1e-9 {
                return None;
            }
            let s = p - a;
            let u = s.dot(q) / det;
            let r = s.cross(e);
            let v = d.dot(r) / det;
            let t = f.dot(r) / det;
            (u >= 0.0 && v >= 0.0 && u + v <= 1.0 && t > 1e-4).then_some(t)
        })
        .min_by(f32::total_cmp)
}

fn part<'a>(b: &'a Built, label: &str) -> Option<&'a Mesh> {
    b.parts.iter().find(|(l, _)| l == label).map(|(_, m)| m)
}

/// The tops of `m`'s level surfaces.
fn levels(m: &Mesh) -> Vec<i32> {
    let mut out: Vec<i32> = (m.indices.as_chunks::<3>().0.iter())
        .map(|t| t.map(|i| m.positions[i as usize][1]))
        .filter(|y| y[0] == y[1] && y[1] == y[2])
        .map(|y| (y[0] * 100.0).round() as i32)
        .collect();
    out.sort_unstable();
    out.dedup();
    out
}

#[test]
fn a_gate_stands_in_the_front_of_a_round_and_a_square_tower() {
    for (sides, radius) in [(32, 4.0), (4, 5.0)] {
        let b = build(&tower(sides, radius, None)).unwrap();
        assert_eq!(b.doors.len(), 1, "{sides} sides");
        let door = b.doors[0].position;
        assert!(door.x.abs() < 1e-6 && door.z > 0.0, "{sides}: {door}");
        let out = Vec3::new(0.0, 0.0, 12.0);
        // In through the gate to the far wall; beside it, and over it, not.
        let through = |x: f32, y: f32| {
            let from = out + Vec3::new(x, y, 0.0);
            12.0 - hit(&b.collision, from, Vec3::NEG_Z).expect("a wall")
        };
        for x in [-0.7, 0.0, 0.7] {
            assert!(through(x, 1.0) < -1.0, "{sides}: something at {x}");
        }
        assert!(through(0.0, 2.5) < -1.0, "{sides}: its arch is shut");
        for (x, y) in [(-0.9, 1.0), (0.9, 1.0), (0.0, 2.8), (0.7, 2.5)] {
            assert!(through(x, y) > 1.0, "{sides}: open at {x}, {y}");
        }
        // A body goes in on one level floor.
        for i in 0..40 {
            let z = door.z as f32 - 0.02 - 0.1 * i as f32;
            let y = hit(&b.walkable, Vec3::new(0.0, 1.0, z), Vec3::NEG_Y);
            assert!(y.is_some_and(|t| (t - 1.0).abs() < 1e-3), "{sides}: {z}");
        }
        assert_eq!(levels(part(&b, "floor").unwrap()), [0, 340, 680]);
        assert!(part(&b, "roof").is_some() && part(&b, "rubble").is_none());
    }
}

#[test]
fn a_ruin_keeps_only_the_floors_its_walls_still_carry() {
    // Down to 4.6 m at one place: the first floor stays, not the second.
    let round = 64.0 * 4.0 * double::sin(std::f64::consts::PI / 32.0);
    let line = [[2.0, 9.0], [9.0, 4.6], [16.0, 8.0]].map(DVec2::from_array);
    let ruin = Ruin {
        broken: line.to_vec(),
        left: 0.4,
    };
    let b = build(&tower(32, 4.0, Some(ruin.clone()))).unwrap();
    assert_eq!(levels(part(&b, "floor").unwrap()), [0, 340]);
    assert!(part(&b, "roof").is_none());
    let bank = part(&b, "rubble").expect("a bank of earth");
    let highest = |m: &Mesh| m.positions.iter().map(|p| p[1]).fold(f32::MIN, f32::max);
    assert!(highest(bank) < 2.0);
    // Its walls' height where the line is lowest: over the footprint's
    // outline, counter-clockwise from above from the front's first corner.
    let at = |s: f64| {
        let t = std::f64::consts::TAU * (s / round) - std::f64::consts::PI / 32.0;
        let (s, c) = double::sin_cos(t);
        Vec3::new(3.5 * s as f32, 20.0, 3.5 * c as f32)
    };
    let top = |s: f64| 20.0 - hit(&b.collision, at(s), Vec3::NEG_Y).unwrap();
    assert!((4.0..5.4).contains(&top(9.0)), "{}", top(9.0));
    assert!(top(2.0) > 7.8, "{}", top(2.0));
    // One line past the end of the walls is refused.
    let mut off = tower(32, 4.0, Some(ruin));
    off.stonework
        .as_mut()
        .unwrap()
        .ruin
        .as_mut()
        .unwrap()
        .broken[2]
        .x = round + 1.0;
    assert!(build(&off).is_err());
}

/// The share of a mesh whose texture is drawn out more than twice as far one
/// way as the other.
fn drawn_out(m: &Mesh) -> f32 {
    let (mut out, mut all) = (0.0, 0.0);
    for t in m.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| Vec3::from_array(m.positions[i as usize]));
        let [u, v, w] = t.map(|i| Vec2::from_array(m.uvs[i as usize]));
        let (e, f, p, q) = (b - a, c - a, v - u, w - u);
        let det = p.perp_dot(q);
        // How far a metre of u and of v goes on it.
        let (x, y) = ((e * q.y - f * p.y) / det, (f * p.x - e * q.x) / det);
        // For the longest and shortest: their squares' sum and product.
        let (sum, area) = (x.dot(x) + y.dot(y), x.cross(y).length());
        let size = e.cross(f).length();
        all += size;
        if sum.is_nan() || sum > 2.5 * area {
            out += size;
        }
    }
    out / all
}

/// The earth against a wall inside lies on a floor well over the ground
/// outside: what is over the one says nothing of the other.
#[test]
fn a_bank_wears_its_texture_evenly_on_a_raised_floor() {
    let ruin = Ruin {
        broken: [[2.0, 9.0], [9.0, 4.6], [16.0, 8.0]]
            .map(DVec2::from_array)
            .to_vec(),
        left: 0.4,
    };
    for low in [0.0, -0.8] {
        let mut b = tower(32, 4.0, Some(ruin.clone()));
        b.ground = Some(Ground {
            spacing: DVec2::splat(40.0),
            start: DVec2::splat(-0.5),
            columns: 2,
            rows: 2,
            heights: vec![low; 4],
        });
        let b = build(&b).unwrap();
        let out = drawn_out(part(&b, "rubble").unwrap());
        assert!(out < 0.02, "{out} of it with the ground at {low}");
    }
}

/// A style rounds and plains what stands there, never where a body is
/// stopped or walks: a tower's stones, its stairs and its openings.
#[test]
fn a_styled_tower_stops_a_body_where_life_s_does() {
    let styled = Form {
        roundness: 0.4,
        simplicity: 0.6,
        exaggeration: 0.5,
    };
    for open in [false, true] {
        let [life, drawn] = [Form::LIFE, styled].map(|form| {
            let mut b = tower(4, 9.0, None);
            b.form = form;
            b.interior = Some(Interior {
                rooms: vec![1.0],
                partition: 0.14,
                door: 0,
                loops: 0.0,
                stairs: Some(Stairs {
                    room: 0,
                    width: 1.0,
                    riser: 0.19,
                    tread: 0.26,
                    open,
                    spiral: None,
                }),
                furnish: Vec::new(),
            });
            build(&b).unwrap()
        });
        assert!(part(&life, "stairs").is_some());
        assert_eq!(life.collision.positions, drawn.collision.positions);
        assert_eq!(life.collision.indices, drawn.collision.indices);
        assert_eq!(life.walkable.positions, drawn.walkable.positions);
        let count = |b: &Built| part(b, "stone").unwrap().indices.len();
        assert!(2 * count(&drawn) < count(&life));
    }
}

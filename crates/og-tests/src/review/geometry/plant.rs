//! `geometry-plant`: a workshop laid out by one recipe: what stands in
//! which room, what each thing is joined to and the room to work before it.
//! `@station` lays the same recipe out in a space station's module, which
//! differs only in its [`Look`].

use super::machine;
use crate::registry::{GfxScene, Variant};
use crate::stage::{kit, light};
use glam::{Mat4, Quat, Vec2, Vec3};
use og_api::wire::{
    self, BuildingDesc, BuildingFacade, BuildingFacadePart, BuildingFacadeUse, BuildingFurnish,
    BuildingFurnishAt, BuildingFurniture, BuildingInterior, BuildingOpening, BuildingPiece,
    BuildingResult, BuildingRole, BuildingSides, BuildingSize, BuildingStorey, MachinePart,
    MachineResult, ModularPick, PipeObstacle, PipePort, PipeRun, PipesDesc, PipesResult,
};
use og_render::{Camera, LightDesc, MaterialHandle, Projection, RenderScene, StandardMaterial};

pub(super) const VARIANTS: &[Variant] = &[Variant::look("station", |g| draw(g, &STATION))];

// What stands in the plant: the kinds of its pieces.
const DRIVE: u32 = 1;
const PUMP: u32 = 2;
const TANK: u32 = 3;
const DESK: u32 = 4;
const LOCKER: u32 = 5;
const LAMP: u32 = 6;

/// All that sets one place apart from another; the recipe is the same.
struct Look {
    station: bool,
    footprint: &'static [(f32, f32)],
    height: f64,
    door: [f64; 2],
    /// How large the drive's gears are against `geometry-machine`'s.
    drive: f64,
    /// Width, depth and height of the pump, the tank, the desk, the locker
    /// and the lamp.
    sizes: [[f64; 3]; 5],
    /// A pipe's radius and a cable's.
    lines: [f64; 2],
    seed: u32,
    eye: [f32; 3],
    target: [f32; 3],
}

const FACTORY: Look = Look {
    station: false,
    footprint: &[(-6.0, 4.0), (6.0, 4.0), (6.0, -4.0), (-6.0, -4.0)],
    height: 4.4,
    door: [1.4, 2.4],
    drive: 5.0,
    sizes: [
        [1.2, 0.8, 1.0],
        [1.3, 1.3, 2.5],
        [1.6, 0.7, 0.8],
        [1.0, 0.5, 2.0],
        [0.5, 0.5, 0.9],
    ],
    lines: [0.09, 0.03],
    seed: 4,
    eye: [2.2, 2.1, 3.4],
    target: [-3.4, 1.3, -0.9],
};

/// Its corners are cut and it is lower and tighter.
const STATION: Look = Look {
    station: true,
    footprint: &[
        (-3.6, 3.3),
        (3.6, 3.3),
        (5.0, 1.9),
        (5.0, -1.9),
        (3.6, -3.3),
        (-3.6, -3.3),
        (-5.0, -1.9),
        (-5.0, 1.9),
    ],
    height: 3.1,
    door: [1.2, 2.1],
    drive: 3.6,
    sizes: [
        [0.9, 0.6, 0.8],
        [0.9, 0.9, 1.9],
        [1.3, 0.6, 0.75],
        [0.8, 0.45, 1.9],
        [0.7, 0.16, 0.08],
    ],
    lines: [0.055, 0.02],
    seed: 0,
    eye: [1.6, 1.8, 2.8],
    target: [-2.4, 1.15, -1.0],
};

/// What the recipe makes of a look.
struct Plant {
    built: BuildingResult,
    drive: MachineResult,
    /// The drive's frame in the plant.
    place: Mat4,
    pipes: PipesResult,
}

impl Look {
    /// Width, depth and height of a piece.
    fn size(&self, kind: u32) -> [f64; 3] {
        match kind {
            // Round the gears and the way of the rack, between a foot and a
            // box its lines end on.
            DRIVE => [0.42, 0.2, 0.36].map(|x| x * self.drive),
            _ => self.sizes[kind as usize - 2],
        }
    }
}

fn building(look: &Look) -> BuildingDesc {
    let hall = [BuildingRole::Hall];
    let office = [BuildingRole::Living];
    let rule = |roles: &[BuildingRole], kind, at, count, front| BuildingFurnish {
        roles: roles.to_vec(),
        at,
        main: BuildingFurniture {
            pieces: vec![ModularPick { kind, weight: 1.0 }],
            width: look.size(kind)[0],
            depth: look.size(kind)[1],
            height: look.size(kind)[2],
            front,
            ..Default::default()
        },
        count,
        clear: 0.1,
        ..Default::default()
    };
    let (wall, ceiling) = (BuildingFurnishAt::Wall, BuildingFurnishAt::Ceiling);
    let part = |size, length, opening| BuildingFacadePart {
        size,
        length,
        opening,
    };
    BuildingDesc {
        footprint: look.footprint.iter().map(|p| Vec2::from(*p)).collect(),
        seed: look.seed,
        storeys: vec![BuildingStorey {
            height: look.height,
            ..Default::default()
        }],
        openings: vec![BuildingOpening {
            width: look.door[0],
            height: look.door[1],
            sill: 0.0,
            ..Default::default()
        }],
        facades: vec![BuildingFacade {
            parts: vec![
                part(BuildingSize::Fill, 1.0, None),
                part(BuildingSize::Abs, look.door[0] + 0.4, Some(0)),
                part(BuildingSize::Fill, 1.0, None),
            ],
        }],
        uses: vec![BuildingFacadeUse {
            facade: 0,
            from: 0,
            to: 0,
            sides: BuildingSides::Front,
        }],
        interior: Some(BuildingInterior {
            rooms: vec![2.6, 1.0],
            furnish: vec![
                rule(&hall, DRIVE, wall, 1, 0.9),
                rule(&hall, TANK, wall, 2, 0.0),
                rule(&hall, PUMP, wall, 1, 0.7),
                rule(&office, DESK, wall, 1, 0.8),
                rule(&office, LOCKER, wall, 1, 0.6),
                rule(&hall, LAMP, ceiling, 3, 0.0),
                rule(&office, LAMP, ceiling, 1, 0.0),
            ],
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// A box about a piece, its foot at `foot` over the piece's.
fn body(p: &BuildingPiece, [w, d, h]: [f64; 3]) -> PipeObstacle {
    PipeObstacle {
        position: p.position + Vec3::Y * (h / 2.0) as f32,
        quaternion: Quat::from_rotation_y(p.yaw as f32),
        size: Vec3::new(w as f32, h as f32, d as f32),
        ..Default::default()
    }
}

/// The lines between the pieces: from the pump through both tanks to the
/// drive, and the desk's cable through the wall over the door to the pump
/// and the drive.
fn pipes(look: &Look, built: &BuildingResult) -> Result<PipesDesc, String> {
    let [pipe, cable] = look.lines;
    let of = |kind| built.pieces.iter().filter(move |p| p.kind == kind);
    // On top of a piece, `x` and `z` of its half width and depth from its
    // middle: whichever way it stands, up is up.
    let top = |p: &BuildingPiece, x: f32, z: f32| {
        let [w, d, h] = look.size(p.kind).map(|v| v as f32);
        let on = Vec3::new(x * w / 2.0, h, z * d / 2.0);
        PipePort {
            at: p.position + Quat::from_rotation_y(p.yaw as f32) * on,
            out: Vec3::Y,
        }
    };
    let one = |kind| of(kind).next().ok_or("a piece is missing");
    let (drive, pump, desk) = (one(DRIVE)?, one(PUMP)?, one(DESK)?);
    let [a, b] = of(TANK).collect::<Vec<_>>()[..] else {
        return Err("the plant has two tanks".into());
    };
    let floor = built.floor as f32;
    let roof = floor + look.height as f32;
    // Nothing runs lower than the doors are high.
    let head = look.door[1] as f32;
    let lowest = head + pipe as f32;
    let (mut low, mut high) = (Vec3::MAX, Vec3::MIN);
    let mut walls = Vec::new();
    for room in &built.rooms {
        let q = &room.polygon;
        for (i, p) in q.iter().enumerate() {
            let (p, r) = (*p, q[(i + 1) % q.len()]);
            low = low.min(Vec3::new(p.x, lowest, p.y));
            high = high.max(Vec3::new(p.x, roof, p.y));
            let (mid, along) = ((p + r) / 2.0, r - p);
            walls.push(PipeObstacle {
                position: Vec3::new(mid.x, (floor + roof) / 2.0, mid.y),
                quaternion: Quat::from_rotation_y(-along.y.atan2(along.x)),
                size: Vec3::new(along.length(), roof - floor, 0.12),
                holds: true,
                ..Default::default()
            });
        }
    }
    let middle = (low + high) / 2.0;
    let flat = |y: f32, h: f32| PipeObstacle {
        position: Vec3::new(middle.x, y + h / 2.0, middle.z),
        size: Vec3::new(high.x - low.x, h, high.z - low.z),
        holds: true,
        ..Default::default()
    };
    // A sleeve through the wall over the inner door.
    let door = (built.doors.iter())
        .find(|d| d.b != u32::MAX)
        .ok_or("the plant has an inner door")?;
    let near = |r: &wire::BuildingRoom, out: Vec3| {
        let c = r.polygon.iter().sum::<Vec2>() / r.polygon.len() as f32;
        (Vec3::new(c.x, 0.0, c.y) - door.position).dot(out)
    };
    let across = [Vec3::X, Vec3::Z]
        .into_iter()
        .max_by(|a, b| {
            let far = |v| {
                near(&built.rooms[0], v)
                    .abs()
                    .min(near(&built.rooms[1], v).abs())
            };
            far(*a).total_cmp(&far(*b))
        })
        .expect("two ways");
    let into = |kind_room: &BuildingPiece| {
        across * (kind_room.position - door.position).dot(across).signum()
    };
    let sleeve = |out: Vec3, aside: f32| PipePort {
        at: door.position + out * 0.06 + Vec3::Y * (head + 0.3) + across.cross(Vec3::Y) * aside,
        out,
    };
    let run = |from, to, radius: f64, spacing| PipeRun {
        from,
        to,
        radius,
        bend: radius * 2.5,
        clear: 0.04,
        spacing,
        way: Vec::new(),
    };
    let tall = |p: &&BuildingPiece| !matches!(p.kind, 0 | LAMP);
    let lamp = |p: &&BuildingPiece| p.kind == LAMP;
    Ok(PipesDesc {
        min: low,
        max: high,
        reach: look.height - look.door[1],
        obstacles: walls
            .into_iter()
            .chain([flat(roof, 0.1)])
            .chain((built.pieces.iter().filter(tall)).map(|p| body(p, look.size(p.kind))))
            .chain(built.pieces.iter().filter(lamp).map(|p| {
                let mut b = body(p, look.size(LAMP));
                b.position.y -= b.size.y;
                b
            }))
            .collect(),
        runs: vec![
            run(top(pump, 0.5, 0.0), top(a, -0.4, 0.0), pipe, 2.0),
            run(top(a, 0.4, 0.0), top(b, -0.4, 0.0), pipe, 2.0),
            run(top(b, 0.4, 0.0), top(drive, 0.7, -0.5), pipe, 2.0),
            run(top(desk, 0.7, -0.6), sleeve(into(desk), 0.1), cable, 1.2),
            run(top(desk, 0.5, -0.6), sleeve(into(desk), -0.1), cable, 1.2),
            run(sleeve(into(drive), 0.1), top(drive, -0.7, -0.5), cable, 1.2),
            run(sleeve(into(drive), -0.1), top(pump, -0.5, 0.0), cable, 1.2),
        ],
        ..Default::default()
    })
}

/// Lays the recipe out for `look`; an error where any of it finds no place.
fn plant(look: &Look) -> Result<Plant, String> {
    let built = og_generation::og_procgen_building(Some(&wire::encode_value(&building(look))))?;
    if !built.unplaced.is_empty() {
        return Err(format!("no place for {:?}", built.unplaced));
    }
    let drive =
        og_generation::og_procgen_machine(Some(&wire::encode_value(&machine::desc(look.drive))))?;
    let at = (built.pieces.iter().find(|p| p.kind == DRIVE)).ok_or("no drive")?;
    // Its middle over the piece's, its back plate at the back.
    let k = look.drive as f32;
    let place = Mat4::from_translation(at.position)
        * Mat4::from_rotation_y(at.yaw as f32)
        * Mat4::from_translation(Vec3::new(-0.105, 0.19, -0.05) * k);
    let pipes = pipes(look, &built)?;
    let pipes = og_generation::og_procgen_pipes(Some(&wire::encode_value(&pipes)))?;
    for (i, r) in pipes.runs.iter().enumerate() {
        if !r.unheld.is_empty() {
            return Err(format!("run {i} hangs free: {:?}", r.unheld));
        }
    }
    Ok(Plant {
        built,
        drive,
        place,
        pipes,
    })
}

/// A piece's boxes in its own frame, whether each is of its trim.
fn boxes(kind: u32, size: [f64; 3]) -> Vec<(Vec3, Vec3, bool)> {
    let [w, d, h] = size.map(|v| v as f32);
    let at = |[x0, y0, z0]: [f32; 3], [x1, y1, z1]: [f32; 3], trim| {
        let p = |x: f32, y: f32, z: f32| Vec3::new(x * w / 2.0, y * h, z * d / 2.0);
        (p(x0, y0, z0), p(x1, y1, z1), trim)
    };
    match kind {
        // The foot and the box over the frame.
        DRIVE => vec![
            at([-1.0, 0.0, -1.0], [1.0, 0.07 / 0.36, 1.0], false),
            at([-1.0, 0.31 / 0.36, -1.0], [1.0, 1.0, 0.0], false),
        ],
        PUMP => vec![
            at([-1.0, 0.0, -1.0], [1.0, 0.12, 1.0], true),
            at([-0.95, 0.12, -0.8], [0.1, 1.0, 0.8], false),
            at([0.1, 0.25, -0.45], [0.95, 1.0, 0.45], true),
        ],
        DESK => vec![
            at([-1.0, 0.94, -1.0], [1.0, 1.0, 1.0], true),
            at([-1.0, 0.0, -1.0], [-0.92, 0.94, 0.9], false),
            at([0.3, 0.0, -1.0], [1.0, 0.94, 0.9], false),
        ],
        LOCKER => vec![
            at([-1.0, 0.0, -1.0], [1.0, 1.0, 0.94], false),
            at([-0.98, 0.02, 0.94], [-0.01, 0.98, 1.0], false),
            at([0.01, 0.02, 0.94], [0.98, 0.98, 1.0], false),
        ],
        // Down from the ceiling.
        LAMP => vec![at([-1.0, -1.0, -1.0], [1.0, -0.8, 1.0], true)],
        _ => Vec::new(),
    }
}

/// A tank's shell on its foot ring.
fn tank([w, _, h]: [f64; 3]) -> og_shape::generators::Mesh {
    let r = w / 2.0;
    let points = [
        (0.0, 0.0),
        (r * 0.8, 0.0),
        (r * 0.8, 0.06),
        (r, 0.12),
        (r, 0.88),
        (r * 0.7, 0.97),
        (0.0, 1.0),
    ];
    og_shape::generators::lathe(&og_shape::generators::Lathe {
        points: points.map(|(x, y)| glam::DVec2::new(x, y * h)).to_vec(),
        segments: 48,
        ..Default::default()
    })
}

pub(super) fn plant_scene(g: &mut GfxScene) -> Result<(), String> {
    draw(g, &FACTORY)
}

fn draw(g: &mut GfxScene, look: &Look) -> Result<(), String> {
    let p = plant(look)?;
    let mut scene = RenderScene::new();
    let mut paint = |color: [f32; 3], metalness, roughness| {
        scene.add_standard_material(StandardMaterial {
            color: Vec3::from(color),
            metalness,
            roughness,
            ..Default::default()
        })
    };
    let steel = paint([0.62, 0.63, 0.65], 1.0, 0.3);
    let brass = paint([0.86, 0.62, 0.27], 1.0, 0.32);
    let dark = paint([0.12, 0.13, 0.15], 0.6, 0.5);
    let cable = paint([0.02, 0.02, 0.02], 0.0, 0.6);
    let (body, trim, pipe) = if look.station {
        (
            paint([0.78, 0.8, 0.82], 0.1, 0.35),
            paint([0.05, 0.22, 0.42], 0.0, 0.35),
            paint([0.75, 0.33, 0.06], 0.0, 0.4),
        )
    } else {
        (
            paint([0.1, 0.22, 0.17], 0.0, 0.5),
            paint([0.25, 0.25, 0.26], 1.0, 0.55),
            paint([0.6, 0.61, 0.63], 1.0, 0.4),
        )
    };
    let (floor, wall) = if look.station {
        (
            paint([0.16, 0.17, 0.19], 0.2, 0.55),
            paint([0.66, 0.69, 0.72], 0.1, 0.45),
        )
    } else {
        (
            kit::surface_tinted(&mut scene, "stone", [0.6, 0.6, 0.6]),
            kit::plaster(&mut scene, [0.62, 0.58, 0.52]),
        )
    };
    let from = |m: &wire::SplineMesh| {
        super::shapes::from_geom(og_shape::generators::Mesh {
            positions: m.positions.as_chunks::<3>().0.to_vec(),
            normals: m.normals.as_chunks::<3>().0.to_vec(),
            uvs: m.uvs.as_chunks::<2>().0.to_vec(),
            indices: m.indices.clone(),
            ..Default::default()
        })
    };
    let mut add = |mesh, look: MaterialHandle, at: Mat4| {
        let h = scene.add_mesh(mesh);
        scene.add_instance(h, look, at);
    };
    for q in &p.built.parts {
        let look = if q.label == "floor" { floor } else { wall };
        add(from(&q.mesh), look, Mat4::IDENTITY);
    }
    for q in &p.built.pieces {
        let at = Mat4::from_translation(q.position) * Mat4::from_rotation_y(q.yaw as f32);
        for (min, max, second) in boxes(q.kind, look.size(q.kind.max(DRIVE))) {
            add(
                kit::block(min, max, 1.0),
                if second { trim } else { body },
                at,
            );
        }
        if q.kind == TANK {
            add(super::shapes::from_geom(tank(look.size(TANK))), body, at);
        }
    }
    let of = |q: &MachinePart| match &*q.label {
        "gear" | "rack" => brass,
        "plate" => dark,
        _ => steel,
    };
    let k = look.drive as f32;
    for q in &p.drive.frame {
        let mut m = q.mesh.clone();
        if q.label == "plate" {
            // The front plate stays off, to show the gears.
            m.indices = (m.indices.as_chunks::<3>().0.iter())
                .filter(|t| m.positions[t[0] as usize * 3 + 2] < 0.04 * k)
                .flatten()
                .copied()
                .collect();
        }
        add(from(&m), of(q), p.place);
    }
    let moving = (p.drive.rotors.iter().map(|r| (r.position, &r.parts)))
        .chain(p.drive.sliders.iter().map(|s| (s.position, &s.parts)));
    for (at, parts) in moving {
        for q in parts {
            add(from(&q.mesh), of(q), p.place * Mat4::from_translation(at));
        }
    }
    for (i, r) in p.pipes.runs.iter().enumerate() {
        for q in &r.parts {
            let look = match (&*q.label, i) {
                ("support", _) => steel,
                (_, 0..=2) => pipe,
                _ => cable,
            };
            add(from(&q.mesh), look, Mat4::IDENTITY);
        }
    }
    let ground = kit::slab(Vec2::splat(-30.0), Vec2::splat(30.0), -0.05, 2.0);
    add(ground, floor, Mat4::IDENTITY);
    light::physical_light_under(&mut scene, Vec3::new(0.3, 0.6, 0.75));
    for q in p.built.pieces.iter().filter(|q| q.kind == LAMP) {
        scene.lighting.lights.push(LightDesc {
            position: q.position - Vec3::Y * (look.size(LAMP)[2] as f32 + 0.05),
            color: match look.station {
                true => Vec3::new(0.8, 0.9, 1.0),
                false => Vec3::new(1.0, 0.8, 0.56),
            },
            intensity: 5.0,
            range: 12.0,
            cast_shadows: true,
            ..Default::default()
        });
    }
    scene.frame.camera = Camera {
        position: look.eye.into(),
        target: look.target.into(),
        projection: Projection::Perspective {
            fov_y_degrees: 62.0,
        },
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

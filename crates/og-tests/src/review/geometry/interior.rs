//! `geometry-interior`: a room as og.procgen.building furnishes it: a
//! wardrobe and a desk with room to open, a cupboard on the wall over the
//! desk, and lamps hung from the ceiling.

use crate::registry::GfxScene;
use crate::stage::{kit, light};
use glam::{Mat4, Vec2, Vec3};
use og_api::wire::{
    self, BuildingDesc, BuildingFacade, BuildingFacadePart, BuildingFacadeUse, BuildingFurnish,
    BuildingFurnishAt, BuildingFurniture, BuildingInterior, BuildingOpening, BuildingResult,
    BuildingSatellite, BuildingSides, BuildingSize, BuildingStorey, ModularPick,
};
use og_render::{Camera, LightDesc, MaterialHandle, Projection, RenderScene, StandardMaterial};

const DESK: [f64; 3] = [1.4, 0.65, 0.75];
const CHAIR: [f64; 3] = [0.45, 0.45, 0.9];
const WARDROBE: [f64; 3] = [1.2, 0.6, 2.05];
const CUPBOARD: [f64; 3] = [1.2, 0.34, 0.7];
const LAMP: [f64; 3] = [0.44, 0.44, 0.95];

fn desc() -> BuildingDesc {
    let piece = |kind, [width, depth, height]: [f64; 3], up, front| BuildingFurniture {
        pieces: vec![ModularPick { kind, weight: 1.0 }],
        width,
        depth,
        height,
        up,
        front,
    };
    let rule = |at, main, satellites, count| BuildingFurnish {
        at,
        main,
        satellites,
        count,
        clear: 0.1,
        ..Default::default()
    };
    let wall = BuildingFurnishAt::Wall;
    let chair = BuildingSatellite {
        piece: piece(2, CHAIR, 0.0, 0.0),
        gap: 0.05,
        ..Default::default()
    };
    let part = |size, length, opening| BuildingFacadePart {
        size,
        length,
        opening,
    };
    let around = |opening| BuildingFacade {
        parts: vec![
            part(BuildingSize::Fill, 1.0, None),
            part(BuildingSize::Abs, 2.0, Some(opening)),
            part(BuildingSize::Fill, 1.0, None),
        ],
    };
    let on = |facade, sides| BuildingFacadeUse {
        facade,
        from: 0,
        to: 0,
        sides,
    };
    BuildingDesc {
        footprint: [(-3.1, 2.5), (3.1, 2.5), (3.1, -2.5), (-3.1, -2.5)]
            .map(|(x, z)| Vec2::new(x, z))
            .to_vec(),
        seed: 392,
        storeys: vec![BuildingStorey {
            height: 2.9,
            ..Default::default()
        }],
        openings: [(1.0, 2.1, 0.0), (1.5, 1.3, 0.95)]
            .map(|(width, height, sill)| BuildingOpening {
                width,
                height,
                sill,
                kind: 9,
                ..Default::default()
            })
            .to_vec(),
        facades: vec![around(0), around(1)],
        uses: vec![on(0, BuildingSides::Front), on(1, BuildingSides::Sides)],
        interior: Some(BuildingInterior {
            rooms: vec![1.0],
            furnish: vec![
                rule(wall, piece(1, DESK, 0.0, 0.6), vec![chair], 1),
                rule(wall, piece(3, WARDROBE, 0.0, 0.6), Vec::new(), 1),
                rule(wall, piece(4, CUPBOARD, 1.4, 0.0), Vec::new(), 1),
                rule(
                    BuildingFurnishAt::Ceiling,
                    piece(5, LAMP, 0.0, 0.0),
                    Vec::new(),
                    2,
                ),
            ],
            ..Default::default()
        }),
        ..Default::default()
    }
}

/// The boxes of a piece in its own frame, +z the way it faces, and whether
/// each is of its second material.
fn boxes(kind: u32) -> Vec<([f32; 3], [f32; 3], bool)> {
    match kind {
        // A desk, its upper drawer drawn.
        1 => vec![
            ([-0.7, 0.71, -0.325], [0.7, 0.75, 0.325], false),
            ([-0.68, 0.0, -0.3], [-0.63, 0.71, 0.3], false),
            ([0.22, 0.0, -0.3], [0.68, 0.46, 0.3], false),
            ([0.22, 0.46, -0.3], [0.68, 0.71, -0.28], false),
            ([0.23, 0.49, -0.02], [0.67, 0.69, 0.58], false),
            ([0.38, 0.58, 0.58], [0.52, 0.6, 0.61], true),
            ([0.38, 0.26, 0.3], [0.52, 0.28, 0.33], true),
        ],
        2 => vec![
            ([-0.21, 0.43, -0.21], [0.21, 0.47, 0.21], false),
            ([-0.21, 0.0, -0.21], [-0.17, 0.9, -0.17], false),
            ([0.17, 0.0, -0.21], [0.21, 0.9, -0.17], false),
            ([-0.21, 0.0, 0.17], [-0.17, 0.43, 0.21], false),
            ([0.17, 0.0, 0.17], [0.21, 0.43, 0.21], false),
            ([-0.17, 0.66, -0.2], [0.17, 0.86, -0.18], false),
        ],
        // A wardrobe with both doors open.
        3 => vec![
            ([-0.6, 0.0, -0.3], [-0.57, 2.05, 0.3], false),
            ([0.57, 0.0, -0.3], [0.6, 2.05, 0.3], false),
            ([-0.57, 0.0, -0.3], [0.57, 2.05, -0.28], false),
            ([-0.57, 0.0, -0.28], [0.57, 0.08, 0.3], false),
            ([-0.57, 2.01, -0.28], [0.57, 2.05, 0.3], false),
            ([-0.57, 1.7, -0.28], [0.57, 1.73, 0.28], false),
            ([-0.57, 1.58, -0.02], [0.57, 1.61, 0.01], true),
            ([-0.6, 0.08, 0.3], [-0.575, 2.03, 0.88], false),
            ([0.575, 0.08, 0.3], [0.6, 2.03, 0.88], false),
        ],
        4 => vec![
            ([-0.6, 0.0, -0.17], [0.6, 0.7, 0.15], false),
            ([-0.595, 0.01, 0.15], [-0.005, 0.69, 0.17], false),
            ([0.005, 0.01, 0.15], [0.595, 0.69, 0.17], false),
            ([-0.06, 0.08, 0.17], [-0.04, 0.2, 0.19], true),
            ([0.04, 0.08, 0.17], [0.06, 0.2, 0.19], true),
        ],
        // A lamp's cord and shade, down from the ceiling.
        5 => vec![
            ([-0.006, -0.72, -0.006], [0.006, 0.0, 0.006], true),
            ([-0.22, -0.74, -0.22], [0.22, -0.72, 0.22], true),
            ([-0.22, -0.95, -0.22], [-0.21, -0.74, 0.22], true),
            ([0.21, -0.95, -0.22], [0.22, -0.74, 0.22], true),
            ([-0.21, -0.95, -0.22], [0.21, -0.74, -0.21], true),
            ([-0.21, -0.95, 0.21], [0.21, -0.74, 0.22], true),
        ],
        _ => Vec::new(),
    }
}

pub(super) fn interior(g: &mut GfxScene) -> Result<(), String> {
    let built: BuildingResult =
        og_generation::og_procgen_building(Some(&wire::encode_value(&desc())))?;
    if !built.unplaced.is_empty() {
        return Err(format!("no place for {:?}", built.unplaced));
    }
    let mut scene = RenderScene::new();
    let boards = kit::surface_tinted(&mut scene, "planks", [0.62, 0.52, 0.42]);
    let wall = kit::plaster(&mut scene, [0.74, 0.72, 0.67]);
    let mut paint = |color: [f32; 3], metalness, roughness| {
        scene.add_standard_material(StandardMaterial {
            color: Vec3::from(color),
            metalness,
            roughness,
            ..Default::default()
        })
    };
    let brass = paint([0.7, 0.52, 0.26], 1.0, 0.35);
    let wood = paint([0.27, 0.15, 0.08], 0.0, 0.5);
    let green = paint([0.12, 0.2, 0.17], 0.0, 0.5);
    let mut add = |mesh, look: MaterialHandle, at: Mat4| {
        let h = scene.add_mesh(mesh);
        scene.add_instance(h, look, at);
    };
    for p in &built.parts {
        let mesh = super::shapes::from_geom(og_shape::generators::Mesh {
            positions: p.mesh.positions.as_chunks::<3>().0.to_vec(),
            normals: p.mesh.normals.as_chunks::<3>().0.to_vec(),
            uvs: p.mesh.uvs.as_chunks::<2>().0.to_vec(),
            indices: p.mesh.indices.clone(),
            ..Default::default()
        });
        add(
            mesh,
            if p.label == "floor" { boards } else { wall },
            Mat4::IDENTITY,
        );
    }
    let mut lamps = Vec::new();
    for p in &built.pieces {
        let at = Mat4::from_translation(p.position) * Mat4::from_rotation_y(p.yaw as f32);
        for (min, max, second) in boxes(p.kind) {
            let look = match (second, p.kind) {
                (true, _) => brass,
                (false, 3 | 4) => green,
                _ => wood,
            };
            add(kit::block(min.into(), max.into(), 1.0), look, at);
        }
        if p.kind == 5 {
            lamps.push(p.position - Vec3::Y * 0.9);
        }
    }
    add(
        kit::slab(Vec2::splat(-30.0), Vec2::splat(30.0), -0.05, 2.0),
        wall,
        Mat4::IDENTITY,
    );
    light::physical_light_under(&mut scene, Vec3::new(0.75, 0.5, 0.25));
    for position in lamps {
        scene.lighting.lights.push(LightDesc {
            position,
            color: Vec3::new(1.0, 0.76, 0.5),
            intensity: 4.0,
            range: 9.0,
            cast_shadows: true,
            ..Default::default()
        });
    }
    scene.frame.camera = Camera {
        position: Vec3::new(-2.5, 1.7, 2.1),
        target: Vec3::new(0.75, 1.2, -1.6),
        projection: Projection::Perspective {
            fov_y_degrees: 62.0,
        },
        ..Default::default()
    };
    g.scene = scene;
    Ok(())
}

//! Copies placed on the GPU over one terrain and over the tiles it is cut
//! into ([`crate::TerrainData::start`], [`crate::TerrainData::halo`]).

use super::*;
use crate::terrain_edit::{Brush, apply};
use crate::{
    Camera, RenderScene, Renderer, Terrain, TerrainControl, TerrainData, TerrainHalo, TerrainLayer,
};

/// Samples (of 1 m) a tile's side spans, and the tiles along each axis.
pub(super) const TILE: i64 = 64;
pub(super) const TILES: i64 = 2;
/// The halo the covers need, in samples.
const HALO: i64 = 48;

fn height(c: i64, r: i64) -> f32 {
    let (x, z) = (c as f32, r as f32);
    6.0 * (x * 0.031).sin() * (z * 0.027).cos() + 1.5 * (x * 0.21 + z * 0.17).sin()
}

/// How much sample (`c`, `r`) is of the first of two layers: patches that
/// cross every tile's edges.
fn weight(c: i64, r: i64) -> u8 {
    let (x, z) = (c as f32, r as f32);
    (127.5 + 127.5 * ((x * 0.13).sin() * (z * 0.11).cos() * 1.6).clamp(-1.0, 1.0)) as u8
}

fn hole(c: i64, r: i64) -> u8 {
    u8::from((c - TILE).pow(2) + (r - 30).pow(2) < 16)
}

/// A field's first sample in the world, and its samples' spacing (m).
#[derive(Clone, Copy, Debug)]
pub(super) struct Field {
    pub start: [i32; 2],
    pub cell: f32,
}

/// The ground of `n` cells from sample (`c0`, `r0`) of `field`.
pub(super) fn ground(c0: i64, r0: i64, n: i64, halo: i64, field: Field) -> TerrainData {
    fn grid<T>(n: i64, halo: i64, f: impl Fn(i64, i64) -> T) -> Vec<T> {
        (-halo..n + halo)
            .flat_map(|r| (-halo..n + halo).map(move |c| (c, r)))
            .map(|(c, r)| f(c, r))
            .collect()
    }
    let side = (n + 1 + 2 * halo) as u32;
    let texels = grid(n + 1, halo, |c, r| {
        let w = weight(c0 + c, r0 + r);
        [w, 255 - w, 0, 0]
    });
    let cut = |halo| Arc::from(grid(n, halo, |c, r| hole(c0 + c, r0 + r)));
    let heights = |halo| Arc::from(grid(n + 1, halo, |c, r| height(c0 + c, r0 + r)));
    TerrainData {
        heights: heights(0),
        control: Some(TerrainControl {
            width: side,
            height: side,
            rgba: texels.concat().into(),
            tracks: false,
        }),
        holes: Some(cut(0)),
        halo: (halo > 0).then(|| TerrainHalo {
            samples: halo as u32,
            heights: heights(halo),
            holes: Some(cut(halo)),
        }),
        start: [field.start[0] + c0 as i32, field.start[1] + r0 as i32],
        ..TerrainData::flat(
            Vec2::splat(n as f32 * field.cell),
            n as u32 + 1,
            n as u32 + 1,
        )
    }
}

/// Three covers: one that keeps the others out of its footprint, one on a
/// painted layer, one in patches.
fn covers() -> [TerrainScatter; 3] {
    let base = TerrainScatter::default();
    [
        TerrainScatter {
            density: 0.02,
            layers: 0,
            priority: 2,
            footprint: 1.5,
            seed: 3,
            ..base
        },
        TerrainScatter {
            density: 0.3,
            layers: 1,
            priority: 1,
            seed: 5,
            ..base
        },
        TerrainScatter {
            density: 0.5,
            layers: 0,
            noise_scale: 9.0,
            noise_threshold: 0.45,
            seed: 7,
            ..base
        },
    ]
}

/// `parts` (each a field and its first sample's place in the whole) under
/// the covers, a clearing and a pond across the edges.
pub(super) fn scene(parts: Vec<(TerrainData, Vec2)>, cell: f32) -> RenderScene {
    let mut scene = RenderScene::new();
    let mesh = scene.add_mesh(og_render_data::shapes::cuboid(Vec3::splat(6.0)));
    let material = scene.add_material(Default::default());
    let middle = Vec2::splat((TILE * TILES) as f32 * 0.5 * cell);
    for (d, corner) in parts {
        let at = corner + d.size * 0.5 - middle;
        let h = scene.add_terrain(d);
        let terrain = scene.world.terrains.len();
        scene.world.terrains.push(Terrain {
            layers: vec![TerrainLayer::default(); 2],
            transform: Mat4::from_translation(Vec3::new(at.x, 0.0, at.y)),
            fade_in: false,
            ..Terrain::new(h)
        });
        for (id, scatter) in covers().into_iter().enumerate() {
            scene.world.scatters.push(ScatterDraw {
                id: id as u64,
                terrain,
                mesh,
                material,
                scatter,
                impostor: None,
                with: None,
                lods: Default::default(),
                lod_materials: Default::default(),
                instances: None,
            });
        }
    }
    scene.world.scatter_clearings.push(crate::ScatterClearing {
        transform: Mat4::from_translation(Vec3::new(1.0, 0.0, 21.0)),
        size: Vec3::new(10.0, 40.0, 6.0),
    });
    scene.world.water.push(crate::WaterBody {
        transform: Mat4::from_translation(Vec3::new(-20.0, 0.5, 2.0)),
        form: crate::WaterForm::Lake(crate::LakeForm {
            outline: crate::LakeOutline::Rect(Vec2::new(30.0, 24.0)),
            ..Default::default()
        }),
        ..Default::default()
    });
    scene.frame.camera = Camera {
        position: Vec3::new(0.0, 60.0, 1.0),
        target: Vec3::ZERO,
        far: 1000.0,
        ..Default::default()
    };
    scene
}

/// Every copy placed for `scene` on the GPU, as its pool holds it: its
/// cover, then its place in the frame.
pub(super) fn placed(renderer: &mut Renderer, scene: &RenderScene) -> Vec<(u64, Vec3)> {
    let id = |(d, at): (usize, Vec3)| (scene.world.scatters[d].id, at);
    drawn(renderer, scene).into_iter().map(id).collect()
}

/// [`placed`], each copy with the scatter that draws it.
fn drawn(renderer: &mut Renderer, scene: &RenderScene) -> Vec<(usize, Vec3)> {
    // The placement's pipelines are made beside the first frames.
    let mut held = (0, 0);
    while held.1 < 4 {
        renderer
            .render(scene, &crate::RenderTarget::Offscreen)
            .unwrap();
        renderer.wait_idle().unwrap();
        let r = renderer.world.scatter.get().unwrap();
        let n = r.chunks.len();
        held = (n, if n > 0 && n == held.0 { held.1 + 1 } else { 0 });
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    let r = renderer.world.scatter.get().unwrap();
    let (device, queue) = (renderer.device(), renderer.queue());
    let mut out = Vec::new();
    for (key, chunk) in &r.chunks {
        // Chunks of a scene drawn before are kept a while.
        let Some(index) = r
            .shared
            .iter()
            .position(|k| k.as_ref() == Some(&key.scatter))
        else {
            continue;
        };
        let d = &scene.world.scatters[index];
        if d.instances.is_some() {
            continue;
        }
        let at = scene.world.terrains[d.terrain].transform.w_axis.truncate();
        let Some(buffer) = &chunk.buffer else {
            continue;
        };
        let read = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("placed copies"),
                size: crate::cover_place::CHUNK_BYTES,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut enc = device.create_command_encoder(&Default::default());
        enc.copy_buffer_to_buffer(buffer, chunk.offset, &read, 0, read.size());
        queue.submit([enc.finish()]);
        let slice = read.slice(..);
        crate::traffic::map_async(&slice, wgpu::MapMode::Read, |r| r.unwrap());
        renderer.wait_idle().unwrap();
        let bytes = slice.get_mapped_range().unwrap();
        let words: &[f32] = bytemuck::cast_slice(&bytes);
        let count = words[crate::cover_place::TAIL as usize / 4 + 1].to_bits() as usize;
        for c in words.as_chunks::<16>().0.iter().take(count) {
            out.push((index, at + Vec3::new(c[9], c[10], c[11])));
        }
    }
    out
}

/// The whole, its own halo the ground the outer tiles' lie on.
fn whole(field: Field) -> Vec<(TerrainData, Vec2)> {
    vec![(ground(0, 0, TILE * TILES, HALO, field), Vec2::ZERO)]
}

fn tiles(field: Field) -> Vec<(TerrainData, Vec2)> {
    (0..TILES * TILES)
        .map(|i| {
            let (c, r) = (i % TILES * TILE, i / TILES * TILE);
            (
                ground(c, r, TILE, HALO, field),
                Vec2::new(c as f32, r as f32) * field.cell,
            )
        })
        .collect()
}

/// The copies of `a` with none of `b` within 2 mm.
pub(super) fn missing(a: &[(u64, Vec3)], b: &[(u64, Vec3)]) -> Vec<(u64, Vec3)> {
    const NEAR: f32 = 0.002;
    let mut b = b.to_vec();
    b.sort_by(|p, q| p.1.x.total_cmp(&q.1.x));
    a.iter()
        .filter(|(cover, p)| {
            let from = b.partition_point(|(_, q)| q.x < p.x - NEAR);
            !b[from..]
                .iter()
                .take_while(|(_, q)| q.x <= p.x + NEAR)
                .any(|(c, q)| c == cover && q.distance(*p) <= NEAR)
        })
        .copied()
        .collect()
}

/// Brushes over the tiles' shared edges and corner: ground raised, a layer
/// painted, cells cut. Each terrain takes those that reach it or its halo.
fn edit(scene: &mut RenderScene) {
    for (mode, x, z, radius) in [
        (0, 3.0, -9.0, 8.0),
        (4, -4.0, 30.0, 9.0),
        (5, -30.0, 1.5, 3.0),
    ] {
        for t in 0..scene.world.terrains.len() {
            let terrain = &scene.world.terrains[t];
            let (handle, at) = (terrain.terrain, terrain.transform.w_axis);
            let mut d = scene.terrain(handle).unwrap().clone();
            let centre = Vec2::new(x - at.x, z - at.z);
            let known = d.size * 0.5 + d.cell() * d.halo_samples() as f32;
            if (centre.abs() - radius).cmpgt(known).any() {
                continue;
            }
            let start = glam::DVec2::new(f64::from(d.start[0]), f64::from(d.start[1]));
            let on_grid = ((centre + d.size * 0.5) / d.cell()).as_dvec2();
            apply(
                &mut d,
                &Brush {
                    mode,
                    center: start + on_grid,
                    height: 0.0,
                    radius,
                    falloff: 0.5,
                    strength: 1.0,
                    layer: 0,
                },
                1,
            );
            assert!(scene.edit_terrain(handle, d, centre - radius, centre + radius));
        }
    }
}

#[test]
#[ignore = "requires GPU; skipped under OG_RENDERER=none"]
fn tiles_grow_the_copies_the_whole_grows() {
    for (start, cell) in [
        ([0, 0], 1.0),
        ([-97, 31], 0.83),
        ([1_000_003, -999_999], 0.83),
    ] {
        let field = Field { start, cell };
        let mut renderer = Renderer::new_blocking(&crate::RenderDesc {
            width: 64,
            height: 64,
            ..Default::default()
        })
        .unwrap();
        let (mut one, mut cut) = (scene(whole(field), cell), scene(tiles(field), cell));
        for edited in [false, true] {
            if edited {
                edit(&mut one);
                edit(&mut cut);
            }
            let (a, b) = (placed(&mut renderer, &one), placed(&mut renderer, &cut));
            assert!(a.len() > 1000, "{} copies", a.len());
            let (missing, extra) = (missing(&a, &b), missing(&b, &a));
            assert!(
                missing.is_empty() && extra.is_empty() && a.len() == b.len(),
                "{field:?}, edited {edited}: {} of {} missing, {} extra: {:?} {:?}",
                missing.len(),
                a.len(),
                extra.len(),
                missing.first(),
                extra.first()
            );
        }
    }
}

/// Copies over ground laid over the field stand on it, the trench under it
/// too steep for them or not, or cut out, and past its edge on the field, where
/// a cut has none.
#[test]
#[ignore = "requires GPU; skipped under OG_RENDERER=none"]
fn copies_stand_on_ground_laid_over_the_field() {
    let mut renderer = Renderer::new_blocking(&crate::RenderDesc {
        width: 64,
        height: 64,
        ..Default::default()
    })
    .unwrap();
    let field = Field {
        start: [0, 0],
        cell: 1.0,
    };
    let mut parts = whole(field);
    let d = &mut parts[0].0;
    let (columns, rows) = (d.columns - 1, d.rows - 1);
    // A strip across the slab's edge.
    let cut = |c: u32| c.abs_diff(columns / 2) < 12;
    d.holes = Some(
        (0..columns * rows)
            .map(|k| u8::from(cut(k % columns)))
            .collect(),
    );
    let mut scene = scene(parts, field.cell);
    let field = scene
        .terrain(scene.world.terrains[0].terrain)
        .unwrap()
        .clone();
    let corners = [
        [-31.3, 12.0, -40.2],
        [22.6, 14.0, -40.2],
        [22.6, 13.0, -9.7],
        [-31.3, 11.0, -9.7],
    ];
    let laid = crate::LaidGround::new(
        field.size,
        [field.columns, field.rows],
        [(&corners[..], &[0u32, 2, 1, 0, 3, 2][..])],
    )
    .unwrap();
    let laid = Arc::new(laid);
    scene.world.terrains[0].laid = Some(laid.clone());
    let (mut on, mut off, mut over) = (0, 0, 0);
    for (_, at) in placed(&mut renderer, &scene) {
        let p = Vec2::new(at.x, at.z);
        let own = field.height(p);
        let y = laid.height(p, own, field.hole(p));
        if y > own {
            on += 1;
            over += u32::from(field.hole(p));
        } else {
            off += 1;
            assert!(!field.hole(p), "{at} stands over a cut");
        }
        assert!((at.y - y).abs() < 0.01, "{at} for {y}, the field at {own}");
    }
    assert!(
        on > 100 && off > 100 && over > 30,
        "{on} on it, {over} of them over the cut, {off} off it"
    );
}

/// Ways this could fail: a copy is drawn by two of a set's plants or by
/// none, one plant takes most, or the set clears its own footprint and moves
/// the copies of the covers placed after it.
#[test]
#[ignore = "requires GPU; skipped under OG_RENDERER=none"]
fn a_set_of_plants_shares_out_the_copies_one_plant_draws() {
    let field = Field {
        start: [0, 0],
        cell: 1.0,
    };
    let mut renderer = Renderer::new_blocking(&crate::RenderDesc {
        width: 64,
        height: 64,
        ..Default::default()
    })
    .unwrap();
    let one = scene(whole(field), 1.0);
    let mut set = scene(whole(field), 1.0);
    let covers = std::mem::take(&mut set.world.scatters);
    for d in covers {
        for which in 0..3 {
            let mesh = set.add_mesh(og_render_data::shapes::cuboid(Vec3::splat(6.0)));
            set.world.scatters.push(ScatterDraw {
                mesh,
                scatter: TerrainScatter {
                    individual: [which, 3],
                    ..d.scatter
                },
                ..d
            });
        }
    }
    let a = placed(&mut renderer, &one);
    let b = drawn(&mut renderer, &set);
    let ids: Vec<_> = b
        .iter()
        .map(|&(d, at)| (set.world.scatters[d].id, at))
        .collect();
    assert!(
        a.len() > 1000 && a.len() == b.len(),
        "{} {}",
        a.len(),
        b.len()
    );
    assert!(missing(&a, &ids).is_empty() && missing(&ids, &a).is_empty());
    for cover in [1, 2] {
        let of = |d: usize| b.iter().filter(|c| c.0 == cover * 3 + d).count() as f32;
        let all = of(0) + of(1) + of(2);
        for d in 0..3 {
            assert!(
                (of(d) / all - 1.0 / 3.0).abs() < 0.08,
                "{cover} {d}: {}",
                of(d)
            );
        }
    }
}

/// Ways this could fail: copies stay where a tree now shades them or keep
/// out of where one stood, every chunk is placed again for one stand, or one
/// that waits for the frame's budget is forgotten.
#[test]
#[ignore = "requires GPU; skipped under OG_RENDERER=none"]
fn trees_that_come_and_go_move_only_the_copies_they_shade() {
    use crate::systems::cover::canopy::stand;
    let field = Field {
        start: [0, 0],
        cell: 1.0,
    };
    let renderer = || {
        Renderer::new_blocking(&crate::RenderDesc {
            width: 64,
            height: 64,
            ..Default::default()
        })
        .unwrap()
    };
    let bare = || {
        let mut s = scene(whole(field), 1.0);
        s.world.terrains[0].fade_in = true;
        // One keeps out of the shade, one keeps to it, one reads none.
        s.world.scatters[1].scatter.shade = [0.0, 0.3];
        s.world.scatters[2].scatter.shade = [0.3, 1.0];
        s
    };
    let copies = |r: &mut Renderer, s: &RenderScene| {
        // The placement's pipelines are made beside the first frames.
        for _ in 0..3000 {
            r.render(s, &crate::RenderTarget::Offscreen).unwrap();
            let held = r.world.scatter.get().unwrap();
            if held.chunks.len() > s.world.instance_sets.len() && !held.placement_pending {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let mut c = placed(r, s);
        c.retain(|(cover, _)| *cover < 100);
        c
    };
    let (a, b) = (Vec3::new(-40.0, 0.0, -40.0), Vec3::new(24.0, 0.0, 12.0));
    let mut r = renderer();
    let mut s = bare();
    stand(&mut s, 1, a);
    let first = copies(&mut r, &s);
    // A second stand comes, then the first goes.
    stand(&mut s, 2, b);
    r.render(&s, &crate::RenderTarget::Offscreen).unwrap();
    let held = r.world.scatter.get().unwrap();
    let (built, all) = (held.built as usize, held.chunks.len());
    assert!(
        built > 0 && built * 4 < all,
        "{built} of {all} placed again"
    );
    let both = copies(&mut r, &s);
    let gone = s.world.scatters.len() - 2;
    s.world.scatters.remove(gone);
    s.world.instance_sets.remove(&1);
    let last = copies(&mut r, &s);
    // Away from both nothing moved, and under them all is as if they had
    // always stood there.
    let away = |c: &[(u64, Vec3)]| {
        let mut c = c.to_vec();
        c.retain(|(_, p)| p.distance(a) > 40.0 && p.distance(b) > 40.0);
        c
    };
    assert!(away(&first).len() > 300 && away(&first).len() == away(&last).len());
    let mut fresh = bare();
    stand(&mut fresh, 2, b);
    let anew = copies(&mut renderer(), &fresh);
    let (lost, extra) = (missing(&anew, &last), missing(&last, &anew));
    assert!(lost.is_empty() && extra.is_empty(), "{lost:?} {extra:?}");
    assert!(!missing(&both, &last).is_empty() && !missing(&first, &both).is_empty());
}

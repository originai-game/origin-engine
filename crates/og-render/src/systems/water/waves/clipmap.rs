//! The clipmap a sea and a rectangular lake are drawn as (after Losasso
//! and Hoppe 2004's geometry clipmaps, and blue-water's `geometry.rs`):
//! levels of `cells` × `cells` cells about the eye, each twice the cell
//! and extent of the one inside it, the outermost reaching [`CLIP_REACH`];
//! each centred on the eye snapped to twice its own cell in the absolute
//! world (in f64), so its points sit on fixed world points as the eye and
//! the origin move and the level inside it lies on its lattice, one cell
//! off its centre or none along each axis.
//!
//! The draw is one indexed list shared by every body ([`ClipIndices`]):
//! each level's cells outside a static hole a cell wider than the level
//! inside it, then the trim, the hole's cells that level leaves uncovered
//! this frame (2 cells + 4 of them, rewritten when its offset changes),
//! and last the ring from the outermost level's even edge points to the
//! horizon. No cell is drawn twice and none collapses. A body clamped to a
//! rectangle ([`Rect`]) draws only the levels from the first that reaches
//! it to the first that holds it, and of each the rows of cells over it.
//!
//! Where the device has compute each body's grid points are displaced once
//! a frame into a texture ([`ClipGrid`], `shaders/water_clip_fill.wgsl`):
//! per level two layers of `(cells + 1)²` points, now and a frame earlier.

use std::ops::Range;

/// Half the edge of the outermost level (m), where the horizon ring takes
/// over.
pub(super) const CLIP_REACH: f64 = 4096.0;

/// The levels' centres (frame xz) and cells (m) for an eye at `eye`
/// (frame) over the frame's `origin` (absolute world).
pub(super) fn levels(
    eye: glam::Vec3,
    origin: glam::DVec3,
    cells: u32,
    count: u32,
) -> Vec<[f32; 4]> {
    let first = 2.0 * CLIP_REACH / f64::from(cells) / f64::from(1u32 << (count - 1));
    let (x, z) = (f64::from(eye.x) + origin.x, f64::from(eye.z) + origin.z);
    (0..count)
        .map(|level| {
            let cell = first * f64::from(1u32 << level);
            let step = 2.0 * cell;
            let snap = |v: f64| (v / step).round() * step;
            [
                (snap(x) - origin.x) as f32,
                (snap(z) - origin.z) as f32,
                cell as f32,
                0.0,
            ]
        })
        .collect()
}

/// A rectangle a body's clipmap is clamped to (frame xz): its centre, its
/// half extents along its axes and its x axis (unit).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
    pub centre: glam::Vec2,
    pub half: glam::Vec2,
    pub axis: glam::Vec2,
}

impl Rect {
    /// The rectangle `size` (along the body's x and z) about the origin of
    /// the body whose frame is `transform`.
    pub fn of(transform: &glam::Mat4, size: glam::Vec2) -> Rect {
        let x = transform.x_axis.truncate();
        let z = transform.z_axis.truncate();
        let flat = glam::Vec2::new(x.x, x.z);
        Rect {
            centre: glam::Vec2::new(transform.w_axis.x, transform.w_axis.z),
            half: glam::Vec2::new(size.x * x.length(), size.y * z.length()) * 0.5,
            axis: flat.try_normalize().unwrap_or(glam::Vec2::X),
        }
    }

    /// Its box (min, max) in the frame's xz.
    pub fn bounds(&self) -> (glam::Vec2, glam::Vec2) {
        let (ax, az) = (self.axis, self.axis.perp());
        let e = ax.abs() * self.half.x + az.abs() * self.half.y;
        (self.centre - e, self.centre + e)
    }

    /// How far `p` lies outside it (m; 0 inside).
    pub fn distance(&self, p: glam::Vec2) -> f32 {
        let q = p - self.centre;
        let local = glam::Vec2::new(q.dot(self.axis), q.dot(self.axis.perp()));
        (local.abs() - self.half).max(glam::Vec2::ZERO).length()
    }
}

/// The shared index list. See the module documentation.
pub(super) struct ClipIndices {
    pub cells: u32,
    pub levels: u32,
    pub buffer: wgpu::Buffer,
    /// Where each level's cells start, and its trim (none for level 0).
    level_start: Vec<u32>,
    trim_start: Vec<u32>,
    /// Where each row of cells starts within a level past the first, and
    /// within the first.
    row_start: Vec<u32>,
    first_row: u32,
    total: u32,
    /// The inner level's offset (in this level's cells) each trim was last
    /// written for.
    trims: Vec<Option<[i32; 2]>>,
}

/// The static hole of a level past the first, in its cells: a cell wider
/// all round than the level inside it at its centre.
fn hole(cells: u32) -> Range<u32> {
    cells / 4 - 1..3 * cells / 4 + 1
}

/// The list's static part and where its pieces start
/// ([`ClipIndices`]'s fields), its trims left zero.
struct Layout {
    data: Vec<u32>,
    level_start: Vec<u32>,
    trim_start: Vec<u32>,
    row_start: Vec<u32>,
    first_row: u32,
}

/// The vertex of level `level`'s grid point (i, j), `cells` cells a side.
fn vertex(cells: u32, level: u32, i: u32, j: u32) -> u32 {
    level * (cells + 1) * (cells + 1) + j * (cells + 1) + i
}

fn layout(cells: u32, levels: u32) -> Layout {
    let s = cells;
    let h = hole(s);
    let mut data: Vec<u32> = Vec::new();
    let mut level_start = Vec::new();
    let mut trim_start = Vec::new();
    let mut row_start = vec![0u32];
    let mut first_row = 0;
    for level in 0..levels {
        level_start.push(data.len() as u32);
        for j in 0..s {
            for i in 0..s {
                if level > 0 && h.contains(&i) && h.contains(&j) {
                    continue;
                }
                cell(&mut data, vertex(s, level, i, j), s + 1);
            }
            let row = data.len() as u32 - level_start[level as usize];
            match level {
                0 if j == 0 => first_row = row,
                1 => row_start.push(row),
                _ => {}
            }
        }
        trim_start.push(data.len() as u32);
        if level > 0 {
            data.resize(data.len() + trim_len(s), 0);
        }
    }
    // The horizon ring: the outermost level's even edge points t (from its
    // (0, 0) corner along -z's edge, then +x's, +z's and -x's) to the far
    // edge's points (water_clipmap.wgsl clip_vertex).
    let ring = 2 * s;
    let last = levels - 1;
    let edge = |t: u32| {
        let (side, along) = (t / (s / 2), 2 * (t % (s / 2)));
        match side {
            0 => vertex(s, last, along, 0),
            1 => vertex(s, last, s, along),
            2 => vertex(s, last, s - along, s),
            _ => vertex(s, last, 0, s - along),
        }
    };
    let far = vertex(s, levels, 0, 0);
    for t in 0..ring {
        let t1 = (t + 1) % ring;
        let (i0, i1) = (edge(t), edge(t1));
        data.extend([i0, far + t1, far + t, i0, i1, far + t1]);
    }
    Layout {
        data,
        level_start,
        trim_start,
        row_start,
        first_row,
    }
}

/// The surface is told from its underside by the side of its triangles
/// (water_surface.wgsl `seen_from_below`): all of them face up.
#[test]
fn every_triangle_of_the_clipmap_faces_up() {
    let (cells, levels) = (8u32, 3u32);
    let row = cells + 1;
    let half = cells as f32 / 2.0;
    let at = |v: u32| {
        let level = v / (row * row);
        if level < levels {
            let (i, j) = (v % row, v / row % row);
            return (glam::Vec2::new(i as f32, j as f32) - half) * (1 << level) as f32;
        }
        // The far edge's points, as water_clipmap.wgsl `clip_vertex` puts them.
        let (t, h) = (v - levels * row * row, half * 4.0);
        let along = (t % (cells / 2)) as f32 * 8.0;
        10.0 * match t / (cells / 2) {
            0 => glam::Vec2::new(along - h, -h),
            1 => glam::Vec2::new(h, along - h),
            2 => glam::Vec2::new(h - along, h),
            _ => glam::Vec2::new(-h, h - along),
        }
    };
    let mut data = layout(cells, levels).data;
    data.extend(trim(cells, 1, [0, 1]));
    let mut drawn = 0;
    for t in data.as_chunks::<3>().0 {
        // (The trims are written each frame.)
        if *t == [0; 3] {
            continue;
        }
        let [a, b, c] = t.map(at);
        assert!((c - a).perp_dot(b - a) > 0.0, "{t:?}: {a} {b} {c}");
        drawn += 1;
    }
    assert!(drawn > 100, "{drawn}");
}

/// The indices of a level's trim (`cells` cells a side) with the level
/// inside it `o` of its cells off its centre: the hole's cells it leaves.
fn trim(cells: u32, level: u32, o: [i32; 2]) -> Vec<u32> {
    let s = cells;
    let h = hole(s);
    let inside = |v: u32, o: i32| {
        let v = v as i32 - o;
        v >= (s / 4) as i32 && v < (3 * s / 4) as i32
    };
    let mut data = Vec::with_capacity(trim_len(s));
    for j in h.clone() {
        for i in h.clone() {
            if !(inside(i, o[0]) && inside(j, o[1])) {
                cell(&mut data, vertex(s, level, i, j), s + 1);
            }
        }
    }
    data
}

/// The indices of a trim: 2 cells + 4 of them.
fn trim_len(cells: u32) -> usize {
    6 * (2 * cells as usize + 4)
}

impl ClipIndices {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue, cells: u32, levels: u32) -> ClipIndices {
        let l = layout(cells, levels);
        let buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water clipmap indices"),
                size: (l.data.len() * 4) as u64,
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        crate::traffic::write_buffer(queue, &buffer, 0, bytemuck::cast_slice(&l.data));
        ClipIndices {
            cells,
            levels,
            buffer,
            level_start: l.level_start,
            trim_start: l.trim_start,
            row_start: l.row_start,
            first_row: l.first_row,
            total: l.data.len() as u32,
            trims: vec![None; levels as usize],
        }
    }

    /// Rewrites the trims whose inner level moved (`centres`: [`levels`]'s).
    pub fn update(&mut self, queue: &wgpu::Queue, centres: &[[f32; 4]]) {
        let s = self.cells;
        for level in 1..self.levels as usize {
            let (outer, inner) = (centres[level], centres[level - 1]);
            let o = [
                ((inner[0] - outer[0]) / outer[2]).round() as i32,
                ((inner[1] - outer[1]) / outer[2]).round() as i32,
            ];
            if self.trims[level] == Some(o) {
                continue;
            }
            self.trims[level] = Some(o);
            let data = trim(s, level as u32, o);
            debug_assert_eq!(data.len(), trim_len(s));
            crate::traffic::write_buffer(
                queue,
                &self.buffer,
                u64::from(self.trim_start[level]) * 4,
                bytemuck::cast_slice(&data),
            );
        }
    }

    /// The whole list: every level and the horizon ring.
    pub fn all(&self) -> Vec<Range<u32>> {
        std::iter::once(0..self.total).collect()
    }

    /// The ranges a body clamped to `rect` draws (`centres`: this frame's
    /// levels): the levels from the first that reaches the rectangle to
    /// the first that holds it, of each its rows of cells over the
    /// rectangle and its trim. Empty when no level reaches it.
    pub fn clamped(&self, centres: &[[f32; 4]], rect: &Rect) -> (Range<u32>, Vec<Range<u32>>) {
        let s = self.cells;
        let half = s as f32 * 0.5;
        let (lo, hi) = rect.bounds();
        let mut ranges: Vec<Range<u32>> = Vec::new();
        let mut push = |r: Range<u32>| {
            if r.is_empty() {
                return;
            }
            match ranges.last_mut() {
                Some(last) if last.end == r.start => last.end = r.end,
                _ => ranges.push(r),
            }
        };
        let mut first = None;
        let mut end = 0;
        for (level, c) in centres.iter().enumerate() {
            let reach = half * c[2];
            let min = glam::Vec2::new(c[0], c[1]) - reach;
            let max = glam::Vec2::new(c[0], c[1]) + reach;
            if max.x < lo.x || max.y < lo.y || min.x > hi.x || min.y > hi.y {
                continue;
            }
            first.get_or_insert(level as u32);
            end = level as u32 + 1;
            let row = |z: f32| ((z - min.y) / c[2]).clamp(0.0, s as f32);
            let (j0, j1) = (row(lo.y).floor() as usize, row(hi.y).ceil() as usize);
            let start = self.level_start[level];
            let at = |j: usize| {
                if level == 0 {
                    start + self.first_row * j as u32
                } else {
                    start + self.row_start[j]
                }
            };
            push(at(j0)..at(j1));
            if level > 0 {
                push(self.trim_start[level]..self.trim_start[level] + trim_len(s) as u32);
            }
            if min.x <= lo.x && min.y <= lo.y && max.x >= hi.x && max.y >= hi.y {
                break;
            }
        }
        (first.unwrap_or(0)..end, ranges)
    }
}

/// Cell `v` (its corner at the lower i and j) of a grid `row` points wide,
/// as two triangles: (0,0) (0,1) (1,1) and (0,0) (1,1) (1,0) in (i, j).
fn cell(data: &mut Vec<u32>, v: u32, row: u32) {
    let (v00, v10, v01, v11) = (v, v + 1, v + row, v + row + 1);
    data.extend([v00, v01, v11, v00, v11, v10]);
}

/// A body's displaced grid points ([`ClipGrid::view`]: per level two
/// layers of `(cells + 1)²` rgba32float points, now and a frame earlier).
pub(super) struct ClipGrid {
    pub cells: u32,
    pub levels: u32,
    pub view: wgpu::TextureView,
}

impl ClipGrid {
    pub fn new(device: &wgpu::Device, cells: u32, levels: u32) -> ClipGrid {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("water clip grid"),
            size: wgpu::Extent3d {
                width: cells + 1,
                height: cells + 1,
                depth_or_array_layers: 2 * levels,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba32Float,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::STORAGE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("water clip grid"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        ClipGrid {
            cells,
            levels,
            view,
        }
    }
}

//! W5: a river's surface ([`crate::Water::river`]): the shared spline
//! ribbon (`og_worldgen::spline::ribbon`) along its centreline, its width
//! across, drawn as a surface over a mesh (uv: u
//! across from the left bank, v down the river), and a flow map of its
//! current (`og_env::river`: along the centreline, slowing to the banks)
//! over that uv. The tick floats bodies on the same record, so a floater
//! drifts with the water it is drawn on.
//!
//! Where the course drops steeper than 45 degrees the ribbon hangs: the
//! water falls there, drawn as a sheet of falling water (water.wgsl), and
//! the pool below churns white, the spray closing over the sheet's last
//! fifth: wholly at the fall's foot, fading to clear
//! water by [`churn_length`] downstream (the flow map's b). Rapids the
//! river's own course names white churn the same way.
//!
//! The width, the speed and the whiteness vary along the course: the flow
//! map's rg carries each row's speed as a share of the river's fastest,
//! which is the flow's length.

use crate::Vertex;
use glam::{Mat4, Vec2, Vec3, Vec3Swizzles};
use og_env::river::{River, bank_profile};
use og_worldgen::spline::{self, Line, Station};
use std::sync::Arc;

/// The flow map's texels across the river.
const ACROSS: u32 = 16;
/// The most rows the flow map has (one per point of the course; a longer
/// course is sampled more coarsely), and the course's sampling (m).
const MAX_ROWS: usize = 4096;
const STEP: f32 = 1.0;
/// A drop over a run steeper than this is a fall (1: 45 degrees).
const FALL_SLOPE: f32 = 1.0;
/// The most a fall's arc runs or drops between two rows (m).
const NAPPE_ROW: f32 = 0.25;

/// How far below a fall of `drop` metres a river `width` across churns
/// white (m). The plunging jet carries air down into its pool and the
/// bubbles rise and clear over a reach that grows with the jet's speed at
/// impact, so with the fall's height (Chanson, *Air Bubble Entrainment in
/// Free-Surface Turbulent Shear Flows*, 1997, ch. 6: the aerated region of
/// a plunging jet lengthens with its impact velocity): three drops here,
/// and never less than one width (a low step still roils the channel
/// across).
pub(crate) fn churn_length(drop: f32, width: f32) -> f32 {
    (3.0 * drop).max(width)
}

/// How far a step's crest or a fall's foot wanders up and down the course
/// across the river, in its widths either way. Boulder steps and the toe of
/// a plunge's jump lie oblique and bowed across a channel, not square to it
/// (Montgomery & Buffington 1997, step-pool morphology).
const CREST: f32 = 0.3;

/// A smooth noise in [-1, 1] over `across` the river (-1 to 1 bank to bank)
/// and `down` it (in widths): value noise, two octaves, so each step down
/// the course bends its own way.
fn crest(across: f32, down: f32) -> f32 {
    let octave = |x: f32, y: f32, salt: u64| {
        let (x0, y0) = (x.floor(), y.floor());
        let (fx, fy) = (x - x0, y - y0);
        let (sx, sy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
        let lattice = |i: f32, j: f32| {
            let h = og_core::hash::mix64(
                ((i as i64 as u64) << 32 ^ (j as i64 as u64 & 0xffff_ffff)) ^ salt,
            );
            og_core::hash::unit24_of64(h) * 2.0 - 1.0
        };
        let a = lattice(x0, y0) + (lattice(x0 + 1.0, y0) - lattice(x0, y0)) * sx;
        let b = lattice(x0, y0 + 1.0) + (lattice(x0 + 1.0, y0 + 1.0) - lattice(x0, y0 + 1.0)) * sx;
        a + (b - a) * sy
    };
    let (x, y) = (across + 1.0, down * 0.6);
    (octave(x * 1.2, y, 0x51) * 0.7 + octave(x * 2.9, y * 2.1, 0xa3) * 0.3).clamp(-1.0, 1.0)
}

/// A ribbon's geometry and flow map ([`ribbon`]).
#[derive(Debug, PartialEq)]
pub(crate) struct Ribbon {
    pub vertices: Vec<Vertex>,
    pub indices: Vec<u32>,
    /// rgba8 rows of [`ACROSS`] texels, the first row the river's mouth
    /// (the image's top at v 1: three.js' flipY, as flow maps are read): rg
    /// the current over the river's fastest speed (`* 0.5 + 0.5`), b how churned the
    /// water is below a fall, a how far down a fall's arc it is (0 at the
    /// lip and off falls, 1 at the foot).
    pub flow: Vec<[u8; 4]>,
    pub rows: u32,
}

fn vertex(position: Vec3, normal: Vec3, uv: Vec2) -> Vertex {
    Vertex {
        position: position.to_array(),
        normal: normal.to_array(),
        uv: uv.to_array(),
        color: [1.0; 4],
        tangent: [0.0; 4],
    }
}

/// The river's ribbon in the surface's frame (`inverse`: the surface's
/// frame from the world), and its flow map.
pub(crate) fn ribbon(river: &River, inverse: Mat4) -> Ribbon {
    // The course every metre at most (one vertex pair and one flow row a
    // point), so a fall's tilted normal and its churn stay where the course
    // falls; a course longer than MAX_ROWS metres is sampled more coarsely.
    let points = river.points();
    let length = river.length() as f32;
    let budget = (MAX_ROWS - 1).saturating_sub(points.len() - 1).max(1);
    let step = (length / budget as f32).max(STEP);
    // A fall's stretch is the arc of the water leaving its lip (a jet
    // thrown level, x = v·t, y = -g·t²/2: down by the run's fraction
    // squared), a row every NAPPE_ROW of it: the brink curves over glassy
    // and steepens into the sheet. Straight from lip to foot, the fall was
    // two flat quads under one hard line across the river. `fallen`: how
    // far down its fall each point is (0 at the lip, 1 at the foot).
    let mut course: Vec<Vec3> = vec![points[0]];
    let mut fallen = vec![0.0f32];
    // Where each course point lies between the river's own points: the
    // segment and how far along it, for its width, speed and whiteness.
    let mut station: Vec<(usize, f32)> = vec![(0, 0.0)];
    let steeper = |w: &[Vec3], slope: f32| w[0].y - w[1].y > slope * w[0].xz().distance(w[1].xz());
    let is_fall = |w: &[Vec3]| steeper(w, FALL_SLOPE);
    let segments: Vec<&[Vec3]> = points.windows(2).collect();
    let mut seg = 0;
    while seg < segments.len() {
        if is_fall(segments[seg]) {
            // A cliff the course crosses in several steep segments is one
            // fall: one arc from its first lip to its last foot, over their
            // runs together. Arced segment by segment, each restarted level
            // at its own lip and its air again from glass: the sheet drew
            // as a stack of falls, banded across. Below its lip it runs on
            // down every segment still steeper than half a fall's slope (the
            // cliff's foot, eased by its talus): the water has left the rock
            // there, and drawn lying on that slope the sheet stopped short.
            let last = (seg..segments.len())
                .take_while(|&i| i == seg || steeper(segments[i], 0.5 * FALL_SLOPE))
                .last()
                .unwrap_or(seg);
            let runs: Vec<f32> = (seg..=last)
                .map(|i| segments[i][0].xz().distance(segments[i][1].xz()))
                .collect();
            let total_run: f32 = runs.iter().sum();
            let n = (last - seg + 1) as f32;
            let top = segments[seg][0].y;
            let total_drop = top - segments[last][1].y;
            let mut before = 0.0f32;
            for (j, i) in (seg..=last).enumerate() {
                let (a, b) = (segments[i][0], segments[i][1]);
                let pieces = (runs[j].max(a.y - b.y) / NAPPE_ROW).ceil().max(1.0) as usize;
                for k in 1..=pieces {
                    let s = k as f32 / pieces as f32;
                    // How far across the whole fall: by its run, or by its
                    // segments where it runs none.
                    let u = if total_run > 1e-4 {
                        (before + runs[j] * s) / total_run
                    } else {
                        (j as f32 + s) / n
                    };
                    let mut p = a.lerp(b, s);
                    p.y = top - total_drop * u * u;
                    course.push(p);
                    fallen.push(u * u);
                    station.push((i, s));
                }
                before += runs[j];
            }
            seg = last + 1;
        } else {
            let (a, b) = (segments[seg][0], segments[seg][1]);
            let run = a.xz().distance(b.xz());
            let pieces = (run / step).ceil().max(1.0) as usize;
            course.extend((1..=pieces).map(|k| a.lerp(b, k as f32 / pieces as f32)));
            fallen.extend((1..=pieces).map(|_| 0.0));
            station.extend((1..=pieces).map(|k| (seg, k as f32 / pieces as f32)));
            seg += 1;
        }
    }
    course.truncate(MAX_ROWS);
    fallen.truncate(MAX_ROWS);
    station.truncate(MAX_ROWS);
    let at = |v: &[f32], i: usize| {
        let (seg, t) = station[i];
        v[seg] + (v[(seg + 1).min(v.len() - 1)] - v[seg]) * t
    };
    let n = course.len();
    // The course as the shared spline's line (og_worldgen::spline), its
    // distance along the water's own path (a fall's arc included), so the
    // surface is that mechanism's ribbon.
    let mut along = vec![0.0f64; n];
    for i in 1..n {
        along[i] = along[i - 1] + f64::from(course[i - 1].distance(course[i]));
    }
    let line = Line::from_stations(
        (0..n)
            .map(|i| {
                let (a, b) = (course[i.saturating_sub(1)], course[(i + 1).min(n - 1)]);
                let t = (b.xz() - a.xz()).normalize_or(Vec2::X);
                Station {
                    at: [course[i].x, course[i].y, course[i].z].map(f64::from),
                    forward: [f64::from(t.x), f64::from(t.y)],
                    distance: along[i],
                }
            })
            .collect(),
    );
    let top = river.top_speed().max(1e-6);
    // How churned the water is at each point: 1 at the foot of a fall,
    // easing to none [`churn_length`] of the whole fall's drop downstream.
    let mut churn = vec![0.0f32; n];
    // Past the last fall's foot: how far (m) and how far it dropped.
    let mut since: Option<(f32, f32)> = None;
    let mut falling = false;
    for i in 1..n {
        let (a, b) = (course[i - 1], course[i]);
        let run = a.xz().distance(b.xz());
        if fallen[i] > 0.0 {
            // A fall over several points drops their sum.
            let above = if falling {
                since.map_or(0.0, |s| s.1)
            } else {
                0.0
            };
            since = Some((0.0, above + (a.y - b.y)));
            falling = true;
        } else {
            falling = false;
            if let Some(s) = since.as_mut() {
                s.0 += run;
            }
        }
        // The pool churns, not the sheet above it (white all down its
        // arc, the sheet drew as one flat sheet of foam), but for the
        // sheet's last fifth, where the spray it throws up off the pool
        // closes around it: churning only below its foot, the sheet ended
        // at a hard line over the pool.
        if fallen[i] > 0.0 && fallen[i] < 1.0 {
            let t = ((fallen[i] - 0.8) / 0.2).clamp(0.0, 1.0);
            churn[i] = t * t * (3.0 - 2.0 * t);
            continue;
        }
        churn[i] = since.map_or(0.0, |(d, drop)| {
            // Thinning fast past the foot and easing out: (1 - t)², no
            // slope where it ends.
            let t = (d / churn_length(drop, at(river.widths(), i))).clamp(0.0, 1.0);
            (1.0 - t) * (1.0 - t)
        });
    }
    // Rapids and a steep stream's steps churn as their course says (the
    // water stage's white: at each step, clearing over the pool below).
    // Their white breaks along the thread of fastest water and thins to
    // the banks (each texel across as 1 - x², a third at the banks):
    // even across, it reached both banks as one hard-edged crust.
    let rapids: Vec<f32> = (0..n)
        .map(|i| {
            if fallen[i] == 0.0 || fallen[i] >= 1.0 {
                at(river.white(), i)
            } else {
                0.0
            }
        })
        .collect();
    // A field's value a distance `s` (m) down the course, between its points.
    let course_at = |v: &[f32], s: f64| {
        if n < 2 {
            return v[0];
        }
        let j = along.partition_point(|&a| a <= s).clamp(1, n - 1);
        let span = (along[j] - along[j - 1]).max(1e-6);
        let t = ((s - along[j - 1]) / span).clamp(0.0, 1.0) as f32;
        v[j - 1] + (v[j] - v[j - 1]) * t
    };
    let mut flow = vec![[128u8, 128, 0, 255]; ACROSS as usize * n];
    for (i, st) in line.stations.iter().enumerate() {
        let t = Vec2::new(st.forward[0] as f32, st.forward[1] as f32);
        let share = at(river.speeds(), i) / top;
        let width = at(river.widths(), i).max(0.1);
        let row = n - 1 - i;
        for k in 0..ACROSS {
            let across = -1.0 + 2.0 * (k as f32 + 0.5) / ACROSS as f32;
            let f = t * (share * bank_profile(across));
            let byte = |x: f32| ((x * 0.5 + 0.5).clamp(0.0, 1.0) * 255.0).round() as u8;
            let thread = 0.3 + 0.7 * (1.0 - across * across);
            // The white read a little up or down the course across the
            // river: a step's crest and a fall's foot wander, so the white
            // begins along a ragged line (read straight across, every step
            // cut the rapids into tiles with a ruled edge). The sheet keeps
            // its own: it churns at its foot alone.
            let churned = if fallen[i] > 0.0 && fallen[i] < 1.0 {
                0.0
            } else {
                let s =
                    along[i] + f64::from(crest(across, along[i] as f32 / width) * CREST * width);
                course_at(&churn, s).max(course_at(&rapids, s) * thread)
            };
            let white = (churned * 255.0).round() as u8;
            let down = (fallen[i] * 255.0).round() as u8;
            flow[row * ACROSS as usize + k as usize] = [byte(f.x), byte(f.y), white, down];
        }
    }
    // The surface: a level section the river's waterline across (u 0 at
    // the left bank, 1 at the right), at the water's height, its v each
    // point's flow-map row, and a skirt either side sloping down under the
    // bank, so the water's edge is where the bank rises through it and
    // never a line lying on ground at the water's height.
    let mesh = spline::ribbon(
        &line,
        &spline::Ribbon {
            profile: vec![[-0.65, -0.35], [-0.5, 0.0], [0.5, 0.0], [0.65, -0.35]],
            u: vec![-0.15, 0.0, 1.0, 1.15],
            u_scale: 1.0,
            v_scale: 1.0,
            from: 0.0,
            to: 0.0,
            drape: false,
            grounded: Vec::new(),
            lift: 0.0,
            follow: Vec::new(),
            widths: (0..n)
                .map(|i| [along[i], f64::from(at(river.widths(), i))])
                .collect(),
            v: (0..n)
                .map(|i| [along[i], (i as f64 + 0.5) / n as f64])
                .collect(),
        },
        None,
    )
    .unwrap_or_default();
    let vertices = mesh
        .positions
        .as_chunks::<3>()
        .0
        .iter()
        .zip(mesh.normals.as_chunks::<3>().0)
        .zip(mesh.uvs.as_chunks::<2>().0)
        .map(|((p, nn), uv)| {
            let ln = inverse
                .transform_vector3(Vec3::from(*nn))
                .normalize_or(Vec3::Y);
            vertex(
                inverse.transform_point3(Vec3::from(*p)),
                ln,
                Vec2::from(*uv),
            )
        })
        .collect();
    Ribbon {
        vertices,
        indices: mesh.indices,
        flow,
        rows: n as u32,
    }
}

/// A river's ribbon on the GPU, for the surface's frame it was built in.
pub(crate) struct RiverMesh {
    pub river: Arc<River>,
    pub model: Mat4,
    pub vertices: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    pub count: u32,
    _flow: wgpu::Texture,
    pub flow: wgpu::TextureView,
}

impl RiverMesh {
    pub(crate) fn new(
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        river: Arc<River>,
        model: Mat4,
    ) -> RiverMesh {
        use wgpu::util::DeviceExt;
        let r = ribbon(&river, model.inverse());
        let vertices = crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("river"),
                contents: bytemuck::cast_slice(&r.vertices),
                usage: wgpu::BufferUsages::VERTEX,
            },
        );
        let indices = crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("river"),
                contents: bytemuck::cast_slice(&r.indices),
                usage: wgpu::BufferUsages::INDEX,
            },
        );
        let flow = device.create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("river flow"),
                size: wgpu::Extent3d {
                    width: ACROSS,
                    height: r.rows,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytemuck::cast_slice(&r.flow),
        );
        let view = flow.create_view(&Default::default());
        RiverMesh {
            river,
            model,
            vertices,
            indices,
            count: r.indices.len() as u32,
            _flow: flow,
            flow: view,
        }
    }

    /// Whether this ribbon is `river`'s in the frame `model`.
    pub(crate) fn fits(&self, river: &Arc<River>, model: Mat4) -> bool {
        Arc::ptr_eq(&self.river, river) && self.model == model
    }
}

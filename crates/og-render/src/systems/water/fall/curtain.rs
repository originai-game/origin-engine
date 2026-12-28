//! A fall's curtain as a body with thickness (`water_curtain.wgsl`): rings
//! of vertices around the jet's cross-section laid along its flight. A ring
//! is the section's outline, a stadium: its front face (the upper nappe,
//! away from the rock behind it), a rounded side, its back face (the lower
//! nappe, towards the rock) and the other side, the sides' radius half its
//! thickness. The water is as thick across the jet as the lip's rock lets it
//! over ([`Jet::share`]): its front face is the water's own level surface,
//! its back face nearer or further behind it, so the fall is threads of
//! unequal water, the thin ones white and torn first, and none where the
//! rock stands out. Its rows start a few critical depths upstream of the lip,
//! where the water begins to draw down, so the brink bends down over the
//! lip in the arc the water takes ([`super::jet`]), and run on a little
//! under the pool's surface, so the curtain meets the water it lands in
//! with no gap at any view. In the body's frame; the vertex shader lifts
//! its faces where the jet lumps with air.

use super::jet::Jet;
use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use std::ops::Range;

/// One vertex of a curtain (`CurtainIn` in water_curtain.wgsl).
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub(crate) struct CurtainVertex {
    /// In the body's frame.
    pub position: [f32; 3],
    /// Out of the curtain, in the body's frame.
    pub normal: [f32; 3],
    /// xyz which way the water moves (unit, the body's frame), w its speed
    /// (m/s).
    pub flow: [f32; 4],
    /// The water's own coordinates: x across from the jet's middle (m), y
    /// down its flight from the lip (m; negative over the brink), z the
    /// seconds since it left the lip (negative over the brink), w the
    /// metres it has fallen.
    pub sheet: [f32; 4],
    /// x its thickness (m), y its half width (m), z the share of its
    /// thickness aerated, w how far it has torn into strands (0 to 1).
    pub jet: [f32; 4],
    /// x the fall's own number (0 to 1), y the receiving pool's level (m).
    pub fall: [f32; 2],
}

/// The curtain's vertex buffer: one [`CurtainVertex`] a vertex.
pub(crate) const CURTAIN_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<CurtainVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4, 5 => Float32x2
    ],
};

/// Which of a fall's water a curtain draws (`CurtainIn::part`): what left the
/// lip between so many and so many seconds ago, an instance a fall.
pub(crate) const PART_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<[f32; 2]>() as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![6 => Float32x2],
};

/// All of it: longer ago, and longer to come, than any water falls.
pub(super) const WHOLE: [f32; 2] = [-1e6, 1e6];

/// The seconds of its water a curtain breaks up over where a fluid's begins
/// or ends, CURTAIN_PART in water_curtain.wgsl: the first of a fluid falls
/// some 0.15 s behind the last of its curtain.
const PART: f32 = 0.35;

/// The rows down the flight: one every this many metres of it, within
/// [`ROWS`], evenly in time (so closest over the brink, where it bends).
const ROW: f32 = 0.25;
const ROWS: [usize; 2] = [12, 96];
/// The rows over the brink's drawdown.
const BRINK_ROWS: usize = 5;
/// The columns across a face: one every this many metres, within
/// [`COLUMNS`]: the lip's cobbles are a quarter of a metre across.
const COLUMN: f32 = 0.125;
const COLUMNS: [usize; 2] = [8, 96];
/// The vertices round each of the section's rounded sides, between the
/// faces' last ones.
const SIDE: usize = 3;
/// How far the curtain runs on under its pool's surface (m).
const UNDER: f32 = 0.4;

/// One row of the curtain: the jet's section at a point of its flight.
struct Row {
    /// The middle of the section, which way the water moves, out of the
    /// front face, and across (left to right seen from the front).
    mid: Vec3,
    forward: Vec3,
    out: Vec3,
    across: Vec3,
    speed: f32,
    /// The flight's length (m) and seconds from the lip, the metres fallen.
    along: f32,
    seconds: f32,
    fallen: f32,
    /// Its thickness where the mid-stream's discharge falls (m).
    thickness: f32,
    half_width: f32,
    /// Over the brink, how much of the lip's rock the water has met (0
    /// where it starts drawing down, to 1 at the lip); None in flight.
    brink: Option<f32>,
}

/// The faces' frame for water moving along `forward`: out of the front
/// face (upward and downstream, in the plane of the motion and the
/// vertical; `heading` where the jet falls plumb) and across, so that a
/// ring's order runs anticlockwise seen from outside.
fn frame(forward: Vec3, heading: Vec3) -> (Vec3, Vec3) {
    let out = (Vec3::Y - forward * forward.y)
        .try_normalize()
        .unwrap_or(heading);
    (out, forward.cross(out).normalize_or(Vec3::X))
}

/// The rows over the brink and down the flight.
fn rows(jet: &Jet) -> Vec<Row> {
    let fall = &jet.fall;
    let heading = jet.toward();
    let (lip_mid, launch) = jet.at(0.0);
    let flat = Vec3::new(launch.x, 0.0, launch.z).normalize_or(heading);
    let mut out = Vec::new();
    // Over the brink: the bed level, the water drawing down to the brink
    // depth over it.
    let bed = fall.lip.y - jet.depth;
    let run = jet.brink_run();
    let mut seconds = 0.0;
    let mut last = None;
    for k in 0..BRINK_ROWS {
        let d = run * (1.0 - k as f32 / BRINK_ROWS as f32);
        let level = jet.drawdown(d);
        let mid = Vec3::new(lip_mid.x, bed + 0.5 * level, lip_mid.z) - flat * d;
        let slope = 2.0 * (jet.depth - jet.brink) * (1.0 - d / run) / run;
        let forward = (flat - Vec3::Y * (0.5 * slope)).normalize_or(flat);
        let speed = jet.q / level;
        if let Some((pd, pv)) = last {
            seconds += (pd - d) * 2.0 / (pv + speed);
        }
        last = Some((d, speed));
        let (o, a) = frame(forward, heading);
        out.push(Row {
            mid,
            forward,
            out: o,
            across: a,
            speed,
            along: -d,
            seconds,
            fallen: 0.0,
            thickness: level,
            half_width: jet.half_width(0.0),
            brink: Some(1.0 - d / run),
        });
    }
    // The brink rows' seconds counted back from the lip.
    let to_lip = last.map_or(0.0, |(d, v)| d / v.max(1e-3));
    for r in &mut out {
        r.seconds -= seconds + to_lip;
    }
    // The flight, on under the pool's surface by UNDER.
    let drop = jet.drop().max(1e-3);
    let end = ((drop + UNDER) / drop).sqrt();
    let length = {
        let mut l = 0.0;
        let mut p = jet.at(0.0).0;
        for i in 1..=32 {
            let q = jet.at(end * i as f32 / 32.0).0;
            l += p.distance(q);
            p = q;
        }
        l
    };
    let n = (length / ROW).ceil().clamp(ROWS[0] as f32, ROWS[1] as f32) as usize;
    let mut along = 0.0;
    let mut prev = lip_mid;
    for r in 0..=n {
        let s = end * r as f32 / n as f32;
        let (mid, forward) = jet.at(s);
        along += prev.distance(mid);
        prev = mid;
        let t = s * jet.time;
        let speed = jet.speed(t);
        let fallen = (fall.lip.y - jet.depth + 0.5 * jet.brink - mid.y).max(0.0);
        let (o, a) = frame(forward, heading);
        out.push(Row {
            mid,
            forward,
            out: o,
            across: a,
            speed,
            along,
            seconds: t,
            fallen,
            thickness: jet.thickness(speed, fallen, 1.0),
            half_width: jet.half_width(fallen),
            brink: None,
        });
    }
    out
}

/// One vertex of a section's outline.
struct Point {
    /// Where across the lip it left (-1 its left bank, 1 its right).
    across: f32,
    /// Its offset from the middle across and out of the front face (m).
    x: f32,
    y: f32,
    /// The water's thickness there (m).
    thickness: f32,
    /// The outline's normal as (across, out).
    normal: [f32; 2],
}

/// The section's outline at one row, in order round it, for a face of
/// `cols` columns: its front face level, half the `datum` thickness out of
/// the middle; its back face `thick(across)` behind that; its sides rounded
/// at half their own thickness.
fn ring(cols: usize, half_width: f32, datum: f32, thick: impl Fn(f32) -> f32) -> Vec<Point> {
    let top = 0.5 * datum;
    let (left, right) = (0.5 * thick(-1.0), 0.5 * thick(1.0));
    let inner = (half_width - left.max(right)).max(0.0);
    let mut ring = Vec::with_capacity(2 * (cols + 1 + SIDE));
    for c in 0..=cols {
        let across = 2.0 * c as f32 / cols as f32 - 1.0;
        ring.push(Point {
            across,
            x: across * inner,
            y: top,
            thickness: thick(across),
            normal: [0.0, 1.0],
        });
    }
    let side = |ring: &mut Vec<Point>, across: f32, r: f32, from: f32| {
        for k in 1..=SIDE {
            let phi = from - std::f32::consts::PI * k as f32 / (SIDE + 1) as f32;
            let (sin, cos) = phi.sin_cos();
            ring.push(Point {
                across,
                x: across * inner + r * cos,
                y: top - r + r * sin,
                thickness: 2.0 * r,
                normal: [cos, sin],
            });
        }
    };
    side(&mut ring, 1.0, right, std::f32::consts::FRAC_PI_2);
    for c in 0..=cols {
        let across = 1.0 - 2.0 * c as f32 / cols as f32;
        let thickness = thick(across);
        ring.push(Point {
            across,
            x: across * inner,
            y: top - thickness,
            thickness,
            normal: [0.0, -1.0],
        });
    }
    side(&mut ring, -1.0, left, -std::f32::consts::FRAC_PI_2);
    ring
}

/// One fall's rows in the curtains' indices.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Sheet {
    /// Its [`og_env::river::Fall::point`].
    pub point: usize,
    /// Its first vertex.
    pub base: u32,
    /// Its first index, and how many lie between two of its rows.
    first: u32,
    strip: u32,
    /// The seconds since each row's water left the lip.
    seconds: Vec<f32>,
}

impl Sheet {
    /// The indices of the water that left the lip between `mesh` seconds
    /// ago, and of what it breaks up into, over the brink too if that reaches the lip or it is told to.
    pub fn of(&self, mesh: [f32; 2], brink: bool) -> [Range<u32>; 2] {
        let strips = |from: usize, to: usize| {
            self.first + from as u32 * self.strip..self.first + to.max(from) as u32 * self.strip
        };
        let brink = if brink || mesh[0] <= 0.0 {
            BRINK_ROWS
        } else {
            0
        };
        // The strips that hold any of it: its ends lie within one.
        let falling = &self.seconds[BRINK_ROWS..];
        let from = falling.partition_point(|&s| s <= mesh[0] - PART).max(1) - 1;
        let to = falling
            .partition_point(|&s| s < mesh[1] + PART)
            .min(falling.len() - 1);
        [strips(0, brink), strips(BRINK_ROWS + from, BRINK_ROWS + to)]
    }
}

/// The vertices of `jet`'s curtain, ring after ring of so many. Its rows
/// and rings are as many whatever a solved river runs over its lip.
pub(super) fn vertices(jet: &Jet) -> (Vec<CurtainVertex>, u32) {
    let rows = rows(jet);
    let widest = rows.iter().map(|r| r.half_width).fold(0.0, f32::max);
    let cols = (2.0 * widest / COLUMN)
        .ceil()
        .clamp(COLUMNS[0] as f32, COLUMNS[1] as f32) as usize;
    let mut vertices = Vec::new();
    let mut stride = 0;
    for row in &rows {
        // Over the brink the water shallows onto the lip's rock; in
        // flight each thread is as thick as the water that left there.
        let thick = |across: f32| match row.brink {
            Some(met) => row.thickness * (1.0 + (jet.lip_depth(across) - 1.0) * met),
            None => jet.thickness(row.speed, row.fallen, jet.share(across)),
        };
        let ring = ring(cols, row.half_width, row.thickness, thick);
        stride = ring.len() as u32;
        for point in ring {
            let share = jet.share(point.across);
            let [nx, ny] = point.normal;
            let position = row.mid + row.across * point.x + row.out * point.y;
            let normal = (row.across * nx + row.out * ny).normalize_or(row.out);
            vertices.push(CurtainVertex {
                position: position.to_array(),
                normal: normal.to_array(),
                flow: row.forward.extend(row.speed).to_array(),
                sheet: [point.x, row.along, row.seconds, row.fallen],
                jet: [
                    point.thickness,
                    row.half_width,
                    jet.air(row.fallen, share),
                    jet.torn(row.fallen, share),
                ],
                fall: [jet.seed, jet.pool()],
            });
        }
    }
    (vertices, stride)
}

/// The curtains of a river's falls (`jets`, in the body's frame): their
/// vertices, their triangles' indices, each wound anticlockwise seen from
/// outside the curtain, and where each fall's lie.
pub(super) fn curtains(jets: &[Jet]) -> (Vec<CurtainVertex>, Vec<u32>, Vec<Sheet>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    let mut sheets = Vec::with_capacity(jets.len());
    for jet in jets {
        let (of, stride) = self::vertices(jet);
        let base = vertices.len() as u32;
        let rows = rows(jet);
        vertices.extend(of);
        sheets.push(Sheet {
            point: jet.fall.point,
            base,
            first: indices.len() as u32,
            strip: 6 * stride,
            seconds: rows.iter().map(|r| r.seconds).collect(),
        });
        for r in 0..rows.len() as u32 - 1 {
            for i in 0..stride {
                let a = base + r * stride + i;
                let b = base + r * stride + (i + 1) % stride;
                let (c, d) = (a + stride, b + stride);
                indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
    }
    (vertices, indices, sheets)
}

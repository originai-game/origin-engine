//! A fall's curtain as a body with thickness (`water_curtain.wgsl`): rings
//! of vertices around the jet's cross-section laid along its flight. A ring
//! is the section's outline, a stadium: its front face (the upper nappe,
//! away from the rock behind it), a rounded side, its back face (the lower
//! nappe, towards the rock) and the other side, the sides' radius half its
//! thickness. Its rows start a few critical depths upstream of the lip,
//! where the water begins to draw down, so the brink bends down over the
//! lip in the arc the water takes ([`super::jet`]), and run on a little
//! under the pool's surface, so the curtain meets the water it lands in
//! with no gap at any view. In the body's frame; the vertex shader lifts
//! its faces where the jet lumps with air.

use super::jet::Jet;
use bytemuck::{Pod, Zeroable};
use glam::{Vec3, Vec3Swizzles};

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
    /// x the fall's own number (0 to 1), y its drop (m).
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

/// The rows down the flight: one every this many metres of it, within
/// [`ROWS`], evenly in time (so closest over the brink, where it bends).
const ROW: f32 = 0.25;
const ROWS: [usize; 2] = [12, 96];
/// The rows over the brink's drawdown.
const BRINK_ROWS: usize = 5;
/// The columns across a face: one every this many metres, within
/// [`COLUMNS`].
const COLUMN: f32 = 0.5;
const COLUMNS: [usize; 2] = [4, 48];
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
    thickness: f32,
    half_width: f32,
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
    let heading = fall.heading.extend(0.0).xzy().normalize_or(Vec3::X);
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
            thickness: jet.thickness(speed, fallen),
            half_width: jet.half_width(fallen),
        });
    }
    out
}

/// The section's outline at one row, in order round it: (offset from the
/// middle across, offset out of the front face, the outline's normal as
/// (across, out)), for a face of `cols` columns.
fn ring(cols: usize, half_width: f32, thickness: f32) -> Vec<(f32, f32, [f32; 2])> {
    let r = 0.5 * thickness;
    let inner = (half_width - r).max(0.0);
    let mut ring = Vec::with_capacity(2 * (cols + 1 + SIDE));
    for c in 0..=cols {
        let a = 2.0 * c as f32 / cols as f32 - 1.0;
        ring.push((a * inner, r, [0.0, 1.0]));
    }
    for k in 1..=SIDE {
        let phi = std::f32::consts::FRAC_PI_2 - std::f32::consts::PI * k as f32 / (SIDE + 1) as f32;
        let (sin, cos) = phi.sin_cos();
        ring.push((inner + r * cos, r * sin, [cos, sin]));
    }
    for c in 0..=cols {
        let a = 1.0 - 2.0 * c as f32 / cols as f32;
        ring.push((a * inner, -r, [0.0, -1.0]));
    }
    for k in 1..=SIDE {
        let phi =
            -std::f32::consts::FRAC_PI_2 - std::f32::consts::PI * k as f32 / (SIDE + 1) as f32;
        let (sin, cos) = phi.sin_cos();
        ring.push((-inner + r * cos, r * sin, [cos, sin]));
    }
    ring
}

/// The curtains of a river's falls (`jets`, in the body's frame): their
/// vertices and their triangles' indices, each wound anticlockwise seen
/// from outside the curtain.
pub(super) fn curtains(jets: &[Jet]) -> (Vec<CurtainVertex>, Vec<u32>) {
    let mut vertices = Vec::new();
    let mut indices = Vec::new();
    for jet in jets {
        let rows = rows(jet);
        let widest = rows.iter().map(|r| r.half_width).fold(0.0, f32::max);
        let cols = (2.0 * widest / COLUMN)
            .ceil()
            .clamp(COLUMNS[0] as f32, COLUMNS[1] as f32) as usize;
        let base = vertices.len() as u32;
        let mut stride = 0;
        for row in &rows {
            let ring = ring(cols, row.half_width, row.thickness);
            stride = ring.len() as u32;
            let air = jet.air(row.fallen);
            let torn = jet.torn(row.fallen);
            for (x, y, [nx, ny]) in ring {
                let position = row.mid + row.across * x + row.out * y;
                let normal = (row.across * nx + row.out * ny).normalize_or(row.out);
                vertices.push(CurtainVertex {
                    position: position.to_array(),
                    normal: normal.to_array(),
                    flow: row.forward.extend(row.speed).to_array(),
                    sheet: [x, row.along, row.seconds, row.fallen],
                    jet: [row.thickness, row.half_width, air, torn],
                    fall: [jet.seed, jet.drop()],
                });
            }
        }
        for r in 0..rows.len() as u32 - 1 {
            for i in 0..stride {
                let a = base + r * stride + i;
                let b = base + r * stride + (i + 1) % stride;
                let (c, d) = (a + stride, b + stride);
                indices.extend_from_slice(&[a, b, c, b, d, c]);
            }
        }
    }
    (vertices, indices)
}

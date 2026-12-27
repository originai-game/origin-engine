//! A strand of water in the air: what left one place over a moment, each part of
//! it at its own speed and flying free since, so it is drawn out, bends over and
//! comes apart ([`Strand`]). Drawn as a ribbon turned to the eye
//! (`water_strand.wgsl`), which is a jet of broken water from any side of it.

use glam::{Vec2, Vec3};
use og_env::ocean::GRAVITY;

/// The water a strand is followed by, from its last to its first.
pub(super) const PARCELS: usize = 11;
/// How fast it opens, over how fast it flies.
const OPENS: f32 = 0.11;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(super) struct StrandVertex {
    position: [f32; 3],
    across: [f32; 3],
    along: [f32; 3],
    place: [f32; 4],
    state: [f32; 4],
}

pub(super) const STRAND_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<StrandVertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![
        0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32x4, 4 => Float32x4
    ],
};

/// Water that left at once: when (s), from where and how fast.
#[derive(Clone, Copy)]
pub(super) struct Parcel {
    pub left: f32,
    pub from: Vec3,
    pub moves: Vec3,
}

pub(super) struct Strand {
    /// Each part of its water, the first to leave last.
    pub parcels: [Parcel; PARCELS],
    /// Half as wide as it is where it starts (m).
    pub wide: f32,
    /// Its share of a full one's water, and its own number (0 to 1).
    pub much: f32,
    pub seed: f32,
}

impl Strand {
    /// Lays it out `age` seconds in, for an eye at `eye`, over water at `level`.
    pub fn lay(
        &self,
        age: f32,
        eye: Vec3,
        level: f32,
        vertices: &mut Vec<StrandVertex>,
        indices: &mut Vec<u32>,
    ) {
        let first = self.parcels[PARCELS - 1];
        let fast = first.moves.length();
        // Apart by about when it is over the top of its flight.
        let breaks = 0.12 + 1.1 * first.moves.y / GRAVITY;
        let since = |i: usize| (age - self.parcels[i].left).max(0.0);
        if since(PARCELS - 1) <= 0.0 {
            return;
        }
        let at = |i: usize| {
            let s = since(i);
            let p = &self.parcels[i];
            p.from + p.moves * s - Vec3::Y * (0.5 * GRAVITY * s * s)
        };
        let base = vertices.len() as u32;
        // Its pattern is laid in its widths as they are, down from its first water:
        // clots keep their shape there, and more come out below as it draws out.
        let grown = self.wide + OPENS * fast * 0.5 * since(PARCELS - 1);
        let mut down = [0.0; PARCELS];
        for i in (0..PARCELS - 1).rev() {
            down[i] = down[i + 1] + at(i).distance(at(i + 1)) / grown;
        }
        // Once the last of it has left, that end is as ragged as the other.
        let left = (since(0) / 0.12).min(1.0);
        for i in 0..PARCELS {
            let (low, high) = (i.saturating_sub(1), (i + 1).min(PARCELS - 1));
            let s = since(i);
            let share = i as f32 / (PARCELS - 1) as f32;
            let moves = self.parcels[i].moves - Vec3::Y * (GRAVITY * s);
            let along = (at(high) - at(low)).try_normalize();
            let along = along.unwrap_or(moves.normalize_or(Vec3::Y));
            let place = at(i);
            let across = along.cross(eye - place).normalize_or(Vec3::X);
            // Its first water runs out to a point.
            let wide = (self.wide + OPENS * fast * s) * (0.15 + 0.85 * (1.0 - share).sqrt());
            let torn = s / breaks;
            for side in [-1.0f32, 1.0] {
                let position = place + across * (side * wide);
                vertices.push(StrandVertex {
                    position: position.to_array(),
                    across: across.to_array(),
                    along: along.to_array(),
                    place: [side, down[i], self.seed, self.much],
                    state: [
                        torn,
                        ((1.0 - share) * 2.5).min(1.0)
                            * (1.0 - left * (1.0 - 4.0 * share).max(0.0)),
                        (0.45 + 5.0 * s).min(1.0),
                        position.y - level,
                    ],
                });
            }
        }
        for r in 0..PARCELS as u32 - 1 {
            // What has not left yet lies in one place.
            if since(r as usize + 1) <= 0.0 {
                continue;
            }
            let a = base + 2 * r;
            indices.extend_from_slice(&[a, a + 1, a + 2, a + 1, a + 3, a + 2]);
        }
    }

    /// Where its middle is `age` seconds in, near enough to sort by.
    pub fn middle(&self, age: f32) -> Vec3 {
        let p = &self.parcels[PARCELS / 2];
        p.from + p.moves * (age - p.left).max(0.0)
    }
}

/// Which way over a footprint's edge, `lean` over `up` and `along` with it.
pub(super) fn thrown(up: f32, way: Vec2, lean: f32, along: Vec2) -> Vec3 {
    let over = way * (lean * up) + along;
    Vec3::new(over.x, up, over.y)
}

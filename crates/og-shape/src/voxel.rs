//! Greedy voxel surface meshing.

/// A rectangle in voxel units with outward winding and a single colour.
pub struct Quad<C> {
    /// Counter-clockwise as seen from outside the solid.
    pub corners: [[f32; 3]; 4],
    /// Unit axis pointing into the adjacent empty cell.
    pub normal: [f32; 3],
    /// Shared value of every cell under this rectangle.
    pub color: C,
}

/// Emit exposed rectangles of equal colour from an X-fastest grid, then Y, then Z.
/// The default colour denotes an empty voxel.
pub fn surface<C: Copy + Default + Eq, E>(
    [sx, sy, sz]: [usize; 3],
    grid: &[C],
    mut emit: impl FnMut(Quad<C>) -> Result<(), E>,
) -> Result<(), E> {
    let empty = C::default();
    let idx = |x: usize, y: usize, z: usize| x + sx * (y + sy * z);
    let at = |x: i64, y: i64, z: i64| {
        if x < 0 || y < 0 || z < 0 || x >= sx as i64 || y >= sy as i64 || z >= sz as i64 {
            empty
        } else {
            grid[idx(x as usize, y as usize, z as usize)]
        }
    };
    let dims = [sx, sy, sz];
    for axis in 0..3 {
        let u = (axis + 1) % 3;
        let v = (axis + 2) % 3;
        let mut mask = vec![empty; dims[u] * dims[v]];
        for dir in [-1i64, 1] {
            for slice in 0..dims[axis] {
                // Consuming a rectangle clears its entries for the next slice.
                for j in 0..dims[v] {
                    for i in 0..dims[u] {
                        let mut p = [0i64; 3];
                        p[axis] = slice as i64;
                        p[u] = i as i64;
                        p[v] = j as i64;
                        let c = at(p[0], p[1], p[2]);
                        if c == empty {
                            continue;
                        }
                        let mut q = p;
                        q[axis] += dir;
                        if at(q[0], q[1], q[2]) == empty {
                            mask[i + dims[u] * j] = c;
                        }
                    }
                }
                let mut j = 0;
                while j < dims[v] {
                    let mut i = 0;
                    while i < dims[u] {
                        let c = mask[i + dims[u] * j];
                        if c == empty {
                            i += 1;
                            continue;
                        }
                        let mut w = 1;
                        while i + w < dims[u] && mask[i + w + dims[u] * j] == c {
                            w += 1;
                        }
                        let mut h = 1;
                        'rows: while j + h < dims[v] {
                            for k in 0..w {
                                if mask[i + k + dims[u] * (j + h)] != c {
                                    break 'rows;
                                }
                            }
                            h += 1;
                        }
                        for jj in 0..h {
                            for ii in 0..w {
                                mask[i + ii + dims[u] * (j + jj)] = empty;
                            }
                        }
                        let face = if dir > 0 {
                            slice as f32 + 1.0
                        } else {
                            slice as f32
                        };
                        let corner = |du: f32, dv: f32| {
                            let mut p = [0f32; 3];
                            p[axis] = face;
                            p[u] = i as f32 + du;
                            p[v] = j as f32 + dv;
                            p
                        };
                        let mut n = [0f32; 3];
                        n[axis] = dir as f32;
                        let (wf, hf) = (w as f32, h as f32);
                        // Counter-clockwise seen from outside.
                        let corners = if dir > 0 {
                            [
                                corner(0.0, 0.0),
                                corner(wf, 0.0),
                                corner(wf, hf),
                                corner(0.0, hf),
                            ]
                        } else {
                            [
                                corner(0.0, 0.0),
                                corner(0.0, hf),
                                corner(wf, hf),
                                corner(wf, 0.0),
                            ]
                        };
                        emit(Quad {
                            corners,
                            normal: n,
                            color: c,
                        })?;
                        i += w;
                    }
                    j += 1;
                }
            }
        }
    }
    Ok(())
}

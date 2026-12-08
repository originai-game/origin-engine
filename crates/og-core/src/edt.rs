//! Exact 2D Euclidean distance transform (Felzenszwalb & Huttenlocher, 2012),
//! deterministic across hosts (`+ - * /` in `f64` only).

/// Lower envelope of parabolas over `f` (squared distances along one line of
/// samples `spacing` apart), written into `out` (reusing `v` and `z`).
fn edt_1d(
    f: &[f64],
    spacing: f64,
    far: f64,
    v: &mut [usize],
    z: &mut [f64],
    out: &mut [f64],
) {
    let n = f.len();
    if n == 0 {
        return;
    }
    let mut k = 0usize;
    z[0] = f64::NEG_INFINITY;
    z[1] = f64::INFINITY;
    let mut has_any = false;
    for (q, &fq) in f.iter().enumerate() {
        if fq >= far {
            continue;
        }
        if !has_any {
            has_any = true;
            v[0] = q;
            continue;
        }
        let pq = q as f64 * spacing;
        loop {
            let r = v[k];
            let pr = r as f64 * spacing;
            let s = ((fq + pq * pq) - (f[r] + pr * pr)) / (2.0 * (pq - pr));
            if s <= z[k] && k > 0 {
                k -= 1;
                continue;
            }
            if s <= z[k] {
                v[0] = q;
                z[1] = f64::INFINITY;
                break;
            }
            k += 1;
            v[k] = q;
            z[k] = s;
            z[k + 1] = f64::INFINITY;
            break;
        }
    }
    if !has_any {
        out[..n].fill(far);
        return;
    }
    let mut j = 0usize;
    for (q, o) in out.iter_mut().enumerate().take(n) {
        let pq = q as f64 * spacing;
        while z[j + 1] < pq {
            j += 1;
        }
        let d = pq - v[j] as f64 * spacing;
        *o = d * d + f[v[j]];
    }
}

/// Squared Euclidean distance from every sample of a `cols` × `rows` grid
/// (row-major, axis spacings `spacing = [dx, dy]`) to the nearest `true` entry
/// in `target`. Samples with no reachable target receive `far`.
pub fn distance_squared_2d(
    target: &[bool],
    cols: usize,
    rows: usize,
    spacing: [f64; 2],
    far: f64,
) -> Vec<f64> {
    assert_eq!(target.len(), cols * rows);
    let mut g = vec![far; cols * rows];
    if cols == 0 || rows == 0 {
        return g;
    }
    let max_n = cols.max(rows);
    let mut line = vec![0.0f64; max_n];
    let mut out = vec![0.0f64; max_n];
    let mut v = vec![0usize; max_n];
    let mut z = vec![0.0f64; max_n + 1];

    for r in 0..rows {
        let row_start = r * cols;
        for c in 0..cols {
            line[c] = if target[row_start + c] { 0.0 } else { far };
        }
        edt_1d(&line[..cols], spacing[0], far, &mut v, &mut z, &mut out);
        g[row_start..row_start + cols].copy_from_slice(&out[..cols]);
    }
    for c in 0..cols {
        for r in 0..rows {
            line[r] = g[r * cols + c];
        }
        edt_1d(&line[..rows], spacing[1], far, &mut v, &mut z, &mut out);
        for r in 0..rows {
            g[r * cols + c] = out[r];
        }
    }
    g
}

#[cfg(test)]
mod tests {
    use super::distance_squared_2d;

    #[test]
    fn anisotropic_grid_exact() {
        let mut mask = vec![false; 9];
        mask[0] = true; // (0, 0)
        let d2 = distance_squared_2d(&mask, 3, 3, [2.0, 3.0], 1e18);
        // (2, 2) -> (4)^2 + (6)^2 = 52
        assert!((d2[8] - 52.0).abs() < 1e-9);
    }

    #[test]
    fn empty_target_returns_far() {
        let d2 = distance_squared_2d(&[false; 4], 2, 2, [1.0, 1.0], 1e12);
        assert!(d2.iter().all(|&v| v == 1e12));
    }
}

p='/tmp/wl/crates/og-render/src/systems/water/shore.rs'
s=open(p).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("""/// it, the swash's film height of each cell (the trains' run-up at their
/// mean group over the mean slope from the waterline of its wet samples
/// near the shore, as og_env shoals them), carried to the cells without
/// such samples from the nearest that has them; the cells inland of the
""","""/// it, the swash's film height of each cell (the trains' run-up at their
/// mean group over the beach's slope there, as og_env shoals them); the
/// cells inland of the
""")
r("""    // Per cell: is any sample wet, and the slopes of its wet samples within
    // the inner shore (some 20 m of the waterline).
    let mut wet = [false; N * N];
    let mut slope = [(0.0f32, 0u32); N * N];
    for r in 0..rows {
        for c in 0..cols {
            let t = field.texels[r * cols + c];
            let k = cell_of(c, r);
            if t.x > 0.0 {
                wet[k] = true;
                if t.y > 0.5 && t.y < 20.0 {
                    let s = &mut slope[k];
                    s.0 += (t.x / t.y).clamp(0.01, 1.0);
                    s.1 += 1;
                }
            }
        }
    }
""","""    // Per cell: is any sample wet.
    let mut wet = [false; N * N];
    for r in 0..rows {
        for c in 0..cols {
            if field.texels[r * cols + c].x > 0.0 {
                wet[cell_of(c, r)] = true;
            }
        }
    }
""")
a=s.index("    // The film of the cells with shore samples; the distance")
b=s.index("    let highest = film.iter()")
s=s[:a]+"""    // Each cell's film, and its distance (m) from the sea's water.
    let step = Vec2::new(
        (cols - 1) as f32 * field.cell / (N - 1) as f32,
        (rows - 1) as f32 * field.cell / (N - 1) as f32,
    );
    let film: [f32; N * N] = std::array::from_fn(|k| {
        let at = field.origin + Vec2::new((k % N) as f32, (k / N) as f32) * step;
        let slope = field.sample(at).map_or(0.0, |sp| sp.slope);
        trains.run_up(height, slope)
    });
    let mut dist = sea.map(|sea| if sea { 0.0 } else { f32::INFINITY });
    chamfer(&mut dist, step);
"""+s[b:]
r("film.iter().map(|f| f.1).fold(0.0f32, f32::max)","film.iter().copied().fold(0.0f32, f32::max)")
r("film[k].1 / highest","film[k] / highest")
a=s.index("/// Two-pass 8-connected chamfer"); b=s.index("use og_core::math::smoothstep;")
s=s[:a]+"""/// Two-pass 8-connected chamfer distances from the zeros of `dist`, over a
/// 64 × 64 grid of cells `step` metres apart.
fn chamfer(dist: &mut [f32], step: Vec2) {
    const N: usize = MASK_RES;
    let diagonal = step.length();
    let mut pass = |order: &mut dyn Iterator<Item = usize>, s: isize| {
        for k in order {
            let (x, z) = ((k % N) as isize, (k / N) as isize);
            for (dx, dz, d) in [
                (s, 0, step.x),
                (0, s, step.y),
                (s, s, diagonal),
                (-s, s, diagonal),
            ] {
                let (nx, nz) = (x + dx, z + dz);
                if (0..N as isize).contains(&nx) && (0..N as isize).contains(&nz) {
                    dist[k] = dist[k].min(dist[nz as usize * N + nx as usize] + d);
                }
            }
        }
    };
    pass(&mut (0..N * N), -1);
    pass(&mut (0..N * N).rev(), 1);
}

"""+s[b:]
open(p,'w').write(s)

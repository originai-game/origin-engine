//! Points spread over a mesh.
use super::Mesh;
use glam::DVec3;
use og_core::rng::Rng;

/// `n` points spread evenly over the mesh by its vertices' `weight`: each a
/// triangle, and its second and third corners' shares. None where the mesh
/// weighs nothing.
pub(super) fn scatter(
    mesh: &Mesh,
    weight: impl Fn(usize) -> f64,
    n: u32,
    rng: &mut Rng,
) -> Vec<(u32, [f32; 2])> {
    let p = |i: u32| DVec3::from(mesh.positions[i as usize].map(f64::from));
    let mut total = 0.0;
    let sums: Vec<f64> = (mesh.indices.as_chunks::<3>().0.iter())
        .map(|t| {
            let area = (p(t[1]) - p(t[0])).cross(p(t[2]) - p(t[0])).length();
            let [a, b, c] = t.map(|i| weight(i as usize));
            total += area * (a + b + c);
            total
        })
        .collect();
    if total <= 0.0 {
        return Vec::new();
    }
    (0..n)
        .map(|i| {
            let at = (f64::from(i) + rng.next_f64()) / f64::from(n) * total;
            let t = sums.partition_point(|&s| s <= at).min(sums.len() - 1);
            let r = rng.next_f64().sqrt();
            let s = rng.next_f64();
            (t as u32, [(r * (1.0 - s)) as f32, (r * s) as f32])
        })
        .collect()
}

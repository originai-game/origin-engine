//! The corners a clustered mesh's clusters share, over every thread the
//! lanes have.
use og_render_data::meshlet::{Cluster, share_corners};

#[test]
fn every_corner_names_the_first_of_its_cluster_at_its_vertex() {
    // Two meshes of a model, the second's clusters past a gap at its start
    // and of every size; a third whose clusters leave a gap between them.
    let mesh = |count: u32, start: u32, gap: u32| {
        let (mut clusters, mut indices) = (Vec::new(), vec![9; start as usize]);
        for k in 0..count {
            let triangles = if start == 0 { 64 } else { 1 + k * 7 % 64 };
            clusters.push(Cluster {
                first: indices.len() as u32,
                triangles,
                ..Default::default()
            });
            indices.extend((0..triangles * 3).map(|c| k * 31 + (c * 5 + c / 3) % 40));
            indices.extend((0..gap).map(|_| 9));
        }
        (clusters, indices)
    };
    let mut meshes = [mesh(1500, 0, 0), mesh(700, 6, 0), mesh(90, 0, 3)];
    let expected = meshes.clone().map(|(clusters, mut indices)| {
        let source = indices.clone();
        for c in &clusters {
            let range = c.first as usize..(c.first + c.triangles * 3) as usize;
            for at in range.clone() {
                let first = source[range.clone()].iter().position(|v| *v == source[at]);
                indices[at] |= (first.unwrap() as u32) << 24;
            }
        }
        indices
    });
    share_corners(meshes.iter_mut().map(|(c, i)| (&c[..], &mut i[..])));
    assert!(meshes.map(|m| m.1) == expected);
}

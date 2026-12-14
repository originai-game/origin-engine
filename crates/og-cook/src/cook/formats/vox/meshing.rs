use super::VoxModel;

pub(crate) type Quad = og_shape::voxel::Quad<u8>;

pub(crate) fn mesh_model(m: &VoxModel) -> Vec<Quad> {
    let dims @ [sx, sy, sz] = m.size.map(|v| v as usize);
    let mut grid = vec![0u8; sx * sy * sz];
    for &[x, y, z, color] in &m.voxels {
        grid[x as usize + sx * (y as usize + sy * z as usize)] = color;
    }
    let mut quads = Vec::new();
    let Ok(()) = og_shape::voxel::surface(dims, &grid, |quad| {
        quads.push(quad);
        Ok::<_, std::convert::Infallible>(())
    });
    quads
}

//! A sprite atlas becomes one static mesh, independent of the view and lighting.

use super::wire::SpriteStackGeometryDesc;
use glam::Vec3;
use og_render::{MeshData, Vertex};

pub(super) fn mesh(d: SpriteStackGeometryDesc) -> Result<MeshData, String> {
    let [width, height, w, h] = [d.width, d.height, d.cell_width, d.cell_height];
    if [width, height, w, h].contains(&0) || !width.is_multiple_of(w) || !height.is_multiple_of(h) {
        return Err(
            "width and height must be positive multiples of cellWidth and cellHeight".into(),
        );
    }
    if width
        .checked_mul(height)
        .and_then(|n| n.checked_mul(4))
        .map(|n| n as usize)
        != Some(d.rgba.len())
    {
        return Err("rgba must hold width × height × 4 bytes".into());
    }
    let columns = width / w;
    let cells = columns * (height / h);
    let layers = d.layers.unwrap_or(cells);
    if !(1..=cells).contains(&layers) {
        return Err(format!("layers must be in 1..={cells}"));
    }
    let scale = Vec3::new(
        d.pixel_size,
        d.layer_height.unwrap_or(d.pixel_size),
        d.pixel_size,
    );
    let size = Vec3::new(w as f32, layers as f32, h as f32);
    if scale.min_element() <= 0.0 || !(size * scale).is_finite() {
        return Err("pixelSize and layerHeight must give positive finite extents".into());
    }
    // Bound both the working volume and the worst-case checkerboard surface.
    if w * h * layers > 16_777_216 {
        return Err("sprite stack exceeds 16777216 pixels".into());
    }
    let mut grid = vec![[0; 4]; (w * h * layers) as usize];
    let pixels: &[[u8; 4]] = og_core::bytemuck::cast_slice(&d.rgba);
    for y in 0..layers {
        let start = y / columns * h * width + y % columns * w;
        for z in 0..h {
            let row = (start + z * width) as usize;
            let dst = ((z * layers + y) * w) as usize;
            for (x, &[r, g, b, a]) in pixels[row..row + w as usize].iter().enumerate() {
                if a != 0 {
                    grid[dst + x] = [r, g, b, 255];
                }
            }
        }
    }
    let mut mesh = MeshData::default();
    let pivot = Vec3::new(size.x * 0.5, 0.0, size.z * 0.5);
    og_shape::voxel::surface([w as usize, layers as usize, h as usize], &grid, |quad| {
        let base = mesh.vertices.len() as u32;
        if base >= 1_048_576 {
            return Err("sprite stack exceeds 262144 exposed rectangles".to_owned());
        }
        let color = quad
            .color
            .map(|v| og_core::color::srgb_to_linear(f32::from(v) / 255.0));
        mesh.vertices.extend(quad.corners.map(|p| Vertex {
            position: ((Vec3::from_array(p) - pivot) * scale).to_array(),
            normal: quad.normal,
            color,
            uv: [0.0; 2],
            tangent: [0.0; 4],
        }));
        mesh.indices
            .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
        Ok(())
    })?;
    if mesh.vertices.is_empty() {
        return Err("sprite stack has no solid pixels".into());
    }
    Ok(mesh)
}

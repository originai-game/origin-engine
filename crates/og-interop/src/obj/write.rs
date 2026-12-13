//! Wavefront OBJ of a scene's meshes.

use og_shape_tools::export::*;
use og_shape_tools::surface::y_up;

/// Wavefront OBJ text: one object per part, in metres, Y up.
pub fn obj(scene: &Scene) -> Result<String, ExportError> {
    check(scene)?;
    let mut out = format!("# {} - written by og-shape, metres, Y up\n", scene.name);
    let mut base = 1u64;
    for part in &scene.parts {
        out.push_str(&format!("o {}\n", part.name));
        for p in &part.solid.positions {
            let q = y_up(*p * METRES);
            out.push_str(&format!("v {} {} {}\n", q.x as f32, q.y as f32, q.z as f32));
        }
        for t in &part.solid.triangles {
            out.push_str(&format!(
                "f {} {} {}\n",
                base + u64::from(t[0]),
                base + u64::from(t[1]),
                base + u64::from(t[2])
            ));
        }
        base += part.solid.positions.len() as u64;
    }
    Ok(out)
}

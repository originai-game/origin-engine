// What last frame's light may still be once the light has fallen
// (ssgi.wgsl, ssr.wgsl). Both take a surface's light from last frame's
// image. Where the light went since (a clock set to night, a lamp put out,
// a cut into a cave), that image, stored in this frame's far wider
// exposure, outshines all that is lit now.

// How far the auto exposure may open in a frame for last frame's light to
// be taken as it is. Farther, the light fell by at least as much.
const LIGHT_LEAP: f32 = 2.0;

// `metered`: 0 under a manual exposure, 1 under auto, 2 under auto when the
// frame before's was lost. `exposure`: the frame's (x its scale, z the
// inverse of the frame before's).
fn light_leapt(metered: f32, exposure: vec4<f32>) -> bool {
  return metered > 1.5 || (metered > 0.5 && exposure.x * exposure.z > LIGHT_LEAP);
}

// The most a diffuse surface about `uv` sends under this frame's light: a
// white one's luminance there times `scale`, from the incident meter's
// cells (exposure_incident_cells.wgsl). 0 where no surface was metered.
fn light_explained(cells: texture_2d<f32>, uv: vec2<f32>, scale: f32) -> f32 {
  let size = vec2<i32>(textureDimensions(cells));
  let at = uv * vec2<f32>(size) - 0.5;
  let f = fract(at);
  var sum = vec2<f32>(0.0);
  for (var k = 0; k < 4; k++) {
    let o = vec2<i32>(k & 1, k >> 1u);
    let cell = textureLoad(cells, clamp(vec2<i32>(floor(at)) + o, vec2<i32>(0), size - 1), 0);
    if (cell.z <= 0.0) { continue; }
    sum += cell.xz * (select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1));
  }
  if (sum.y <= 0.0) { return 0.0; }
  return exp2(sum.x / sum.y) * scale;
}

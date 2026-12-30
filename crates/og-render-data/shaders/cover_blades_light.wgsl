// Grass's light grid (blades.rs): each frame, the irradiance field's
// harmonics (gi_sample.wgsl `gi_gather`) over the ground a field's blades
// stand on, for the blades' fragments to read (cover_blades.wgsl
// `grass_light`). A blade is a pixel or two wide, its fragments many, and
// the field's probes stand a metre and more apart: a gather a fragment
// weighs eight probes and reads each one's moments for what a cell of
// the ground says as well. The grid is as many cells a side as its
// texture is high, along the frame's x and z, round the camera, its corner
// on a whole cell so it does not swim as the camera moves. A cell is four texels side by
// side: the red, green and blue harmonics times the gather's weight, then
// the weight, so the cells round a point blend by their share of the
// field. 32-bit floats, read unfiltered: a night's light and a noon's are
// eleven orders apart, and the frame's exposure is not known this early.
//
// Gathered a blade's half height over the ground along the upward normal
// (the probes under the ground hold nothing), towards the eye as a
// fragment's. The terrain stands level: a cell's place in its space does
// not depend on its height. Needs terrain.wgsl (group 1),
// cover_blades_common.wgsl, cover_blades_view.wgsl, gi_common.wgsl and
// gi_sample.wgsl before it.

@group(0) @binding(0) var<uniform> grass: GrassUniform;
// The field's buffer and moments atlas (field.rs: the frame group's
// bindings 8 and 4).
@group(0) @binding(1) var<storage, read> probe_data: ProbeWords;
@group(0) @binding(2) var gi_moments: texture_2d_array<f32>;
@group(0) @binding(3) var gi_moments_sampler: sampler;
@group(0) @binding(4) var grass_light_out: texture_storage_2d<rgba32float, write>;

fn gi_moment_read(uv: vec2<f32>, layer: u32) -> vec2<f32> {
  return textureSampleLevel(gi_moments, gi_moments_sampler, uv, layer, 0.0).rg;
}

@compute @workgroup_size(8, 8)
fn light(@builtin(global_invocation_id) id: vec3<u32>) {
  if (any(id.xy >= vec2<u32>(textureDimensions(grass_light_out).y))) { return; }
  let at = grass.light.xy + (vec2<f32>(id.xy) + 0.5) * grass.light.z;
  let local = (grass.unmodel * vec4<f32>(at.x, 0.0, at.y, 1.0)).xz;
  let rel = clamp(local + terrain.extent.xy * 0.5, vec2<f32>(0.0), terrain.extent.xy);
  let height = terrain_root_height(rel / terrain_cell());
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let p = (grass.model * vec4<f32>(local.x, height, local.y, 1.0)).xyz + up * grass.light.w;
  let v = select(safe_normalize(grass.eye.xyz - p, up), -grass.forward.xyz, grass.eye.w > 0.5);
  let s = gi_gather(p, up, v, 0.0, true);
  let to = vec2<i32>(vec2<u32>(id.x * 4u, id.y));
  textureStore(grass_light_out, to, s.r * s.w);
  textureStore(grass_light_out, to + vec2<i32>(1, 0), s.g * s.w);
  textureStore(grass_light_out, to + vec2<i32>(2, 0), s.b * s.w);
  textureStore(grass_light_out, to + vec2<i32>(3, 0), vec4<f32>(s.w, 0.0, 0.0, 0.0));
}

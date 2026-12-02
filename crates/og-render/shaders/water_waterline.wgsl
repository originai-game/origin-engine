// The waterline across the lens (systems/water/underwater.rs; a part of the surface's module, after
// water_surface.wgsl).
//
// Where the camera's near plane crosses a body's surface, each pixel is above or under the water by where its point
// on the near plane lies against the surface there (Crest's underwater curtain and meniscus, MIT, third_party/ocean/):
// the frame was drawn with the air's fog (camera.rs), and here what lies under the surface is seen through the body's
// water as media.wgsl `underwater_path` sees it from an eye at the surface (its scattering and extinction colour by
// colour, the daylight falling off with depth), with a meniscus along the line between them, the thin, dark lens of
// water the surface draws up on a lens. The blend takes one share of what lies under it: its luminance's.

struct LineOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) ndc: vec2<f32>,
};

@vertex
fn vs_waterline(@builtin(vertex_index) vi: u32) -> LineOut {
  var o: LineOut;
  o.clip = fullscreen_clip(vi);
  o.ndc = o.clip.xy;
  return o;
}

// The meniscus's width (px).
const MENISCUS: f32 = 2.0;

// The daylight's diffuse attenuation over the water's extinction (systems/water/underwater.rs DIFFUSE_SHARE).
const WATER_DIFFUSE: f32 = 0.45;

// The surface's height (world y) at frame point q as the vertices draw it: over the clipmap the rest point whose
// displaced point lies over q (found as og_env::ocean::Ocean::surface finds it, at the finest level's spacing) with
// og.WaterSurface's heights and the disturbance over it; over a mesh (a river, a lake's outline) its level at the eye
// (body.clock.z, the tick's: extent.rs surface_height).
fn waterline_height(q: vec2<f32>) -> f32 {
  if (water_is(FORM_RIVER) || water_is(FORM_LAKE_MESH)) { return water.body.clock.z; }
  let cell = water.waves.levels[0].z;
  var rest = q;
  for (var i = 0; i < 6; i++) {
    rest = q - wave_vertex(rest, cell).d.xz;
  }
  let lift = surface_height(body_local(rest)) + stir_at(rest).x;
  return water.body.model[3].y + lift + wave_vertex(rest, cell).d.y;
}

@fragment
fn fs_waterline(in: LineOut) -> @location(0) vec4<f32> {
  let n4 = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
  let near = n4.xyz / n4.w;
  let s = near.y - waterline_height(near.xz);
  // Its distance from the line in pixels (the height's change across a pixel).
  let px = s / max(fwidthFine(s), 1e-7);
  let under = 1.0 - smoothstep(-0.5, 0.5, px);
  // What lies under it: seen through the water over its distance (the view depth along the view's ray of what lies
  // under the surfaces), lit as deep as it lies.
  let dir = pixel_ray(in.ndc);
  let depth = textureLoad(under_depth, under_texel(in.clip.xy * water.body.screen.zw), 0).r;
  let dist = min(depth / max(dot(dir, frame.view_forward.xyz), 1e-3), 1e5);
  let level = near.y - s;
  let b = water.body.scattering.rgb;
  let c = max(water.body.absorption.rgb + b, vec3<f32>(1e-5));
  let k = WATER_DIFFUSE * c;
  let slant = max(c - k * dir.y, 0.2 * c);
  let below = max(level - (frame.view_pos.y + dir.y * dist), 0.0);
  let through = exp(-k * below - c * dist);
  let light = b * underwater_daylight(0.0) * (1.0 - exp(-slant * dist)) / slant;
  let fog = (1.0 - luma(through)) * under;
  // The meniscus: a dark band along the line, the water's own colour seen edge on through the lens of it.
  let colour = b / c * underwater_daylight(0.0);
  let band = (1.0 - smoothstep(0.5 * MENISCUS, MENISCUS, abs(px))) * 0.85;
  return vec4<f32>(exposed(mix(light * under, colour * 0.25, band)), mix(fog, 1.0, band));
}

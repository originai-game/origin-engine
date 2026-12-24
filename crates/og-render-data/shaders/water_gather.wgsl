// The irradiance field's light on the water's surface: what the screen gathered for it (probe_light.wgsl
// `cs_water_light`) where the frame did, else each pixel's own gather.

// Whether a pipeline reads the screen's: the main camera's in a frame that made it (systems/water/pipelines.rs).
override OG_WATER_GATHERED: bool = false;
@group(1) @binding(12) var water_gathered: texture_2d<f32>;

// The field's harmonics at the surface's point `p`, seen in pixel `frag`, for the level.
fn water_gather(frag: vec2<f32>, p: vec3<f32>) -> GiSample {
  if (!OG_WATER_GATHERED) { return gi_sample_at(p, vec3<f32>(0.0, 1.0, 0.0)); }
  return gathered_at(frag, dot(p - frame.view_pos.xyz, frame.view_forward.xyz));
}

// The coordinate in tile `tile` of the half-size texel coordinate `at`.
fn gathered_tile(tile: vec2<f32>, at: vec2<f32>, half_size: vec2<f32>) -> vec2<f32> {
  return (tile * half_size + at) / vec2<f32>(textureDimensions(water_gathered));
}

// The light gathered round pixel `frag` for a surface `d` deep: blended over the four texels round it where all lie on
// its surface (within their reach of its depth); else, across an edge (a crest before the trough behind it, a hull, a
// pier), the one of those that do with the largest share; and where none does, the one nearest in depth. The four
// hold the pixel and all those next to it, so one of them has water wherever the prepass drew any there; with several
// samples a pixel, a sliver none of whose neighbours' centres meet water takes the open sky's light.
fn gathered_at(frag: vec2<f32>, d: f32) -> GiSample {
  let size = floor(vec2<f32>(textureDimensions(water_gathered)) * 0.5);
  let at = clamp(frag * 0.5 - 0.5, vec2<f32>(0.0), size - 1.0);
  let base = min(floor(at), max(size - 2.0, vec2<f32>(0.0)));
  let f = at - base;
  // The four texels in textureGather's order: (0, 1), (1, 1), (1, 0), (0, 0).
  let info = gathered_tile(vec2<f32>(1.0), base + 1.0, size);
  let depth = textureGather(2, water_gathered, water_clamp, info);
  let reach = textureGather(3, water_gathered, water_clamp, info);
  let held = depth >= vec4<f32>(0.0);
  if (!any(held)) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0); }
  let off = abs(depth - d);
  let on = held & (off <= reach);
  var texel = at;
  if (!all(on)) {
    let share = vec4<f32>((1.0 - f.x) * f.y, f.x * f.y, f.x * (1.0 - f.y), (1.0 - f.x) * (1.0 - f.y));
    let w = select(vec4<f32>(-3.4e38), select(-off, share, on), held);
    let best = max(max(w.x, w.y), max(w.z, w.w));
    if (w.x == best) { texel = base + vec2<f32>(0.0, 1.0); }
    else if (w.y == best) { texel = base + 1.0; }
    else if (w.z == best) { texel = base + vec2<f32>(1.0, 0.0); }
    else { texel = base; }
  }
  let c = texel + 0.5;
  let e = frame.exposure.y;
  return GiSample(
    textureSampleLevel(water_gathered, water_clamp, gathered_tile(vec2<f32>(0.0, 0.0), c, size), 0.0) * e,
    textureSampleLevel(water_gathered, water_clamp, gathered_tile(vec2<f32>(1.0, 0.0), c, size), 0.0) * e,
    textureSampleLevel(water_gathered, water_clamp, gathered_tile(vec2<f32>(0.0, 1.0), c, size), 0.0) * e,
    textureSampleLevel(water_gathered, water_clamp, gathered_tile(vec2<f32>(1.0, 1.0), c, size), 0.0).x);
}

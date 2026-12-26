// After the material's textures (material_maps.wgsl or
// material_physical.wgsl), which define dissolve_noise.

// Whether a pipeline has the dissolve (a material's `dissolve`, or an
// instance's over its own surface: pipeline_features.rs): its noise and
// edge fold away without it.
override OG_DISSOLVE: bool = true;

// The dissolve at a fragment: rgb the glowing edge's emission, w 1 when
// the fragment is dissolved. Callers fold w into their entry point's one
// `discard`: on Metal a second discard in an entry point did not take
// effect, and dissolved pixels drew black.
fn dissolve_at(uv: vec2<f32>, local_pos: vec3<f32>) -> vec4<f32> {
  let amount = material.rim.w;
  if (!OG_DISSOLVE || amount <= 0.0) { return vec4<f32>(0.0); }
  let noise = dissolve_noise(uv, local_pos);
  if (noise < amount) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  let width = max(material.flash.w, 1e-4);
  let edge = 1.0 - clamp((noise - amount) / width, 0.0, 1.0);
  return vec4<f32>(material.dissolve.rgb * edge * edge, 0.0);
}

// Whether a fading instance is cut at a fragment, `at` of its mesh at rest:
// `bits` is its look's packed fx word (or the prepass's `object`, which keeps
// those bits). The lit pass, the prepass and the shadows cut alike.
fn look_cut(bits: u32, at: vec3<f32>, pixel: vec2<f32>, turn: u32) -> bool {
  let steps = (bits >> 16u) & 511u;
  let grain = look_grain(bits);
  if (!OG_DISSOLVE || grain == 0u) { return dither_cut(hidden_share(steps), pixel, turn); }
  return grain_noise(at, grain) < f32(steps & 255u) / 255.0;
}

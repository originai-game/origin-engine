// Distortion (particle_draw.wgsl, a distortion look): a billboard drawn
// as the scene copy behind it, shifted along the texture's red and green
// (a normal map), an effect material's, or a smooth wavering field in
// screen space that rises over time (heat haze), by up to its look's
// strength of the screen's height. A shifted tap on a foreground surface
// in front of the particle falls back to the particle's own pixel.

fn distort_fx(in: ParticleOut, front: bool) -> FxOut {
  let tex = particle_tex(in);
  let r = length(in.local) * 2.0;
  let soft_dot = smoothstep(0.0, 0.6, clamp(1.0 - r, 0.0, 1.0));
  let size_f = max(vec2<f32>(textureDimensions(scene_color)), vec2<f32>(1.0));
  var bend: vec2<f32>;
  var w: f32;
  if (effect_on()) {
    let fx = particle_effect_color(in, soft_dot, billboard_normal(in.facing), front);
    w = fx.a;
    if ((effect.flags.x & FX_MAIN) != 0u || emitter.sheet2.y > 0.5) {
      bend = fx.rg * 2.0 - 1.0;
    } else {
      let cells = in.clip.xy / size_f.y * 18.0;
      let q = vec3<f32>(cells.x, cells.y + frame.time.x * 1.2, frame.time.x * 0.6);
      bend = vec2<f32>(value_noise3(q, 11u), value_noise3(q, 23u)) * 2.0 - 1.0;
    }
  } else if (emitter.sheet2.y > 0.5) {
    bend = tex.rg * 2.0 - 1.0;
    w = in.color.a * tex.a;
  } else {
    w = in.color.a * soft_dot;
    let cells = in.clip.xy / size_f.y * 18.0;
    let q = vec3<f32>(cells.x, cells.y + frame.time.x * 1.2, frame.time.x * 0.6);
    bend = vec2<f32>(value_noise3(q, 11u), value_noise3(q, 23u)) * 2.0 - 1.0;
  }
  w *= particle_soft(in, true) * particle_near(in);
  if (w <= 0.0) { discard; }
  // Screen rows run down: the bend's +y is up.
  let shift = vec2<f32>(bend.x, -bend.y) * emitter.look.y * size_f.y * w;
  let target_px = clamp(in.clip.xy + shift, vec2<f32>(0.5), size_f - vec2<f32>(0.5));
  let d_size = vec2<i32>(textureDimensions(scene_depth));
  let d_at = clamp(
    vec2<i32>(target_px * (vec2<f32>(d_size) / size_f)),
    vec2<i32>(0),
    max(d_size - vec2<i32>(1), vec2<i32>(0)),
  );
  let refracted_depth = textureLoad(scene_depth, d_at, 0).r;
  let safe_px = select(in.clip.xy, target_px, refracted_depth + 0.05 >= in.depth.x);
  let half_tex = vec2<f32>(0.5) / size_f;
  let uv = clamp(safe_px / size_f, half_tex, vec2<f32>(1.0) - half_tex);
  return particle_debugged(fx_covering(textureSampleLevel(scene_color, sprite_sampler, uv, 0.0).rgb, w), in.clip.xy);
}

@fragment
fn fs_distort(in: ParticleOut, @builtin(front_facing) front: bool) -> Marked {
  return fx_marked(distort_fx(in, front), FX_DISTORT);
}

// A distortion's mark: how much it bends, as the scene drawn over it.
@fragment
fn fs_distort_reactive(in: ParticleOut) -> @location(0) vec4<f32> {
  let r = length(in.local) * 2.0;
  let soft_dot = smoothstep(0.0, 0.6, clamp(1.0 - r, 0.0, 1.0));
  return vec4<f32>(in.color.a * soft_dot * particle_soft(in, true), 0.0, 0.0, 0.0);
}

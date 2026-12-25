// Distortion (particle_draw.wgsl, a distortion look): a billboard drawn
// as the scene copy behind it, shifted along the texture's red and green
// (a normal map), an effect material's, or a smooth wavering field in
// screen space that rises over time (heat haze), by up to its look's
// strength of the screen's height. A shifted tap on a foreground surface
// in front of the particle falls back to the particle's own pixel.

fn distort_fx(in: ParticleOut, front: bool) -> FxOut {
  let tex = particle_tex(in);
  let r = length(in.place.xy) * 2.0;
  let soft_dot = smoothstep(0.0, 0.6, clamp(1.0 - r, 0.0, 1.0));
  let rows = max(f32(textureDimensions(scene_color).y), 1.0);
  var bend: vec2<f32>;
  var w: f32;
  if (effect_on()) {
    let fx = particle_effect_color(in, soft_dot, billboard_normal(in.place.zw), front);
    w = fx.a;
    if ((effect.flags.x & FX_MAIN) != 0u || emitter.sheet2.y > 0.5) {
      bend = fx.rg * 2.0 - 1.0;
    } else {
      bend = fx_waver(in.clip.xy, rows);
    }
  } else if (emitter.sheet2.y > 0.5) {
    bend = tex.rg * 2.0 - 1.0;
    w = in.color.a * tex.a;
  } else {
    w = in.color.a * soft_dot;
    bend = fx_waver(in.clip.xy, rows);
  }
  w *= particle_soft(in, true) * particle_near(in);
  if (w <= 0.0) { discard; }
  return particle_debugged(fx_bent(scene_color, sprite_sampler, scene_depth, in.clip.xy, in.depth.x, bend, emitter.look.y, w), in.clip.xy);
}

@fragment
fn fs_distort(in: ParticleOut, @builtin(front_facing) front: bool) -> Marked {
  return fx_marked(distort_fx(in, front), FX_DISTORT);
}

// A distortion's mark: how much it bends, as the scene drawn over it.
@fragment
fn fs_distort_reactive(in: ParticleOut) -> @location(0) vec4<f32> {
  let r = length(in.place.xy) * 2.0;
  let soft_dot = smoothstep(0.0, 0.6, clamp(1.0 - r, 0.0, 1.0));
  return vec4<f32>(in.color.a * soft_dot * particle_soft(in, true), 0.0, 0.0, 0.0);
}

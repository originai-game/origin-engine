// The scene's light on effects (fx_look.wgsl's lit looks), after the lit
// prelude (lit_prelude.rs) and fx_look.wgsl: particles, strips and effect
// meshes drawn as a medium, mesh particles drawn as a surface.

// How much of a matte ball's face lit from `l` the eye at `v` sees: all of
// it with the light behind the eye, little with the light behind the ball
// (its rim, which the forward scattering lights).
fn lit_face(v: vec3<f32>, l: vec3<f32>) -> f32 {
  return 0.15 + 0.85 * (0.5 + 0.5 * dot(v, l));
}

const AROUND_FIELD: u32 = 0u;
const AROUND_SKY: u32 = 1u;
const AROUND_OPEN: u32 = 2u;

// The diffuse light around a medium at `p` seen along `v`, from every side
// evenly: the mean of what arrives from above and from below, one gather of
// the probe GI (`around`: AROUND_FIELD, or a cheaper one of `medium_light`).
fn medium_around(p: vec3<f32>, v: vec3<f32>, frag: vec2<f32>, around: u32) -> vec3<f32> {
  if (around != AROUND_FIELD) {
    var mean = sky_mean() * frame.params.x;
    if (OG_GI && around == AROUND_OPEN) {
      let s = gi_gather(p, vec3<f32>(0.0), vec3<f32>(0.0), 0.0, false);
      mean = mix(mean, max(vec3<f32>(s.r.w, s.g.w, s.b.w), vec3<f32>(0.0)), s.w);
    }
    return mean;
  }
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let gi = gi_sample_at(p, up);
  let above = surface_irradiance(ShadeAt(p, up, up, v, frag, false, false, false), up, gi);
  let below = surface_irradiance(ShadeAt(p, -up, -up, v, frag, false, false, false), -up, gi);
  return 0.5 * (above + below);
}

// The light a medium of unit albedo at `p` sends to the eye along `v`
// (unit, towards the eye) at pixel `frag`, `thin` its transmittance there
// (one minus its coverage); a puff (a billboard standing for a ball of
// medium) gives `toward` (-1 to 1), how far towards the sun the point lies
// across it, `chord`, the depth of the ball along the view there, and
// `radius`, the ball's (each 0 where it has no shape of its own):
// - the sun through the cascades, at four points about it (one bilinear
//   comparison each), two nearer along the chord and two farther, each pair
//   a third of the ball's radius to either side: a shadow's edge falls
//   through the puffs' depth instead of slicing each at one line, and the
//   sun a wood lets through in spots lights the dust softly, as light the
//   medium scatters on does, instead of printing the leaves on every puff,
//   the clouds and the other puffs before it (frame.wgsl `puff_depth`);
//   scattered forwards by Henyey-Greenstein's `g` where
//   the medium is thin (single scattering), and where it is dense as a
//   matte ball (1/π: the light it scattered many times) whose lit face
//   turns away as the light goes behind it (`lit_face`), more on the
//   side towards the sun;
// - the diffuse light around it from every side evenly (`medium_around`):
//   `held` where the vertex stage found it (w 1), else gathered here;
// `around`: AROUND_SKY (a low effects budget: particles/budget.rs) takes
// one shadow lookup at the point and the sky's light around it without the
// GI; AROUND_OPEN the same with the GI's mean from the probes round it,
// untested for walls between: distant rain, all of it in the open.
// - the local lights of the pixel's cluster through their shadows,
//   scattered as the sun is, each light's falloff taken over the ball (its
//   distance squared plus the radius squared), so a puff drifting through
//   a fire's light is lit as a volume round it, never as the light's
//   singular point.
// `thick`: how far it is lit as dense whatever its own coverage, a piece of
// a cloud of many (FxLook::Medium).
fn medium_light(p: vec3<f32>, v: vec3<f32>, frag: vec2<f32>, g: f32, thick: f32, thin: f32, toward: f32, chord: f32, radius: f32, around: u32, held: vec4<f32>) -> vec3<f32> {
  let t = clamp(thin, 0.0, 1.0);
  let own = -log(max(t, 0.004)) * (1.0 - g * g) * 0.5 * (1.0 - clamp(toward, -1.0, 1.0));
  let light = medium_ends(p, v, frag, g, own, toward, chord, radius, around, held);
  return mix(light.dense, light.thin, t * (1.0 - thick));
}

// That light where the medium lets all through and where it lets none: it goes
// evenly from the one to the other. `own`: the point's own puff's optical depth
// on the sun's side of it, which the puffs' map holds too.
struct MediumEnds {
  thin: vec3<f32>,
  dense: vec3<f32>,
};

fn medium_ends(p: vec3<f32>, v: vec3<f32>, frag: vec2<f32>, g: f32, own: f32, toward: f32, chord: f32, radius: f32, around: u32, held: vec4<f32>) -> MediumEnds {
  let l = normalize(frame.light_dir.xyz);
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5) {
    if (chord > 0.0 && around == AROUND_FIELD) {
      let d = v * (0.25 * chord);
      let x = normalize(cross(v, select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(v.y) > 0.9))) * (0.35 * radius);
      let y = cross(v, x);
      shadow = 0.25 * (sun_past_casters(p + d + x, l, false) + sun_past_casters(p + d - x, l, false)
        + sun_past_casters(p - d + y, l, false) + sun_past_casters(p - d - y, l, false));
    } else {
      shadow = sun_past_casters(p, l, false);
    }
  }
  // The other puffs between it and the sun: the map holds this one too, as
  // much of it as lies on the sun's side of the point. The beam falls off as
  // Beer has it; the light they scattered on reaches far deeper, as through
  // a layer that absorbs none of it (two streams).
  let before = max(puff_depth(p) - own, 0.0);
  let beam = exp(-before);
  let spread = 1.0 / (1.0 + 0.75 * before / (1.0 + max(g, 0.0)));
  let sun = sun_radiance_at(p) * shadow;
  var side = held.rgb;
  if (held.w <= 0.0) { side = medium_around(p, v, frag, around); }
  // Deep in a cloud less of the sky comes in from round it, too.
  side /= 1.0 + 0.3 * before;
  var o: MediumEnds;
  o.thin = side + sun * (beam * hg_phase(dot(-v, l), g));
  o.dense = side + sun * (spread / PI * lit_face(v, l) * (1.0 + 0.7 * clamp(toward, -1.0, 1.0)));
  if (OG_LOCAL_LIGHTS) {
    let lights = frame_lights(frag, p);
    for (var k = 0u; k < lights.y; k++) {
      let one = frame_light(lights, k);
      let r = local_reach(one, 1.0, p, v);
      if (!r.lit) { continue; }
      let to = one.position_range.xyz - p;
      let d2 = dot(to, to) + one.source.x * one.source.x;
      let falloff = d2 / (d2 + radius * radius);
      let lamp = r.radiance * falloff * light_visibility(ShadowLight(one, false), p, r.l, INTEGRATED);
      o.thin += lamp * hg_phase(dot(-v, r.l), g);
      o.dense += lamp * (lit_face(v, r.l) / PI);
    }
  }
  return o;
}

// A matte surface of albedo 1 at `n`: what a surface look's light falls on.
fn fx_surface_of(albedo: vec3<f32>, n: vec3<f32>, roughness: f32) -> Surface {
  var s: Surface;
  s.albedo = albedo;
  s.metallic = 0.0;
  s.roughness = clamp(roughness, 0.02, 1.0);
  s.f0 = vec3<f32>(0.04);
  s.coat = 0.0;
  s.coat_roughness = 1.0;
  s.coat_normal = n;
  return s;
}

// The light a matte piece at `p` facing `n` sends along `v`: the sun with
// its cascades (one bilinear comparison), the caustics, the local lights
// and the diffuse light around it, per unit albedo.
fn surface_light(frag: vec2<f32>, p: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
  let s = fx_surface_of(vec3<f32>(1.0), n, 1.0);
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = max(dot(n, l), 0.0);
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5) { shadow = light_visibility(SUN_LIGHT, p, n, OFF_SURFACE); }
  let at = ShadeAt(p, n, n, v, frag, false, false, false);
  return surface_matte(s, at, brdf(s, n, v, l) * frame.light_color.rgb * shadow, n_dot_l * shadow);
}

// A surface look's piece of colour `c` (c.a its coverage) at `p` facing
// `n`, `look` its numbers (y roughness, z translucency): matte, lit as
// `surface_light`; smooth (roughness below 1), its diffuse light under its
// coverage and its reflection (the sun's highlight, the lights', the
// sky's) at full strength, so a clear shard glints where it faces the
// light; translucent, the light on its far side through its colour.
fn surface_look(frag: vec2<f32>, p: vec3<f32>, n: vec3<f32>, c: vec4<f32>, look: vec4<f32>) -> FxOut {
  let v = toward_eye(p);
  var o: FxOut;
  if (look.y < 1.0) {
    let s = fx_surface_of(c.rgb * c.a, n, look.y);
    let l = normalize(frame.light_dir.xyz);
    let n_dot_l = max(dot(n, l), 0.0);
    var shadow = 1.0;
    if (frame.light_dir.w > 0.5) { shadow = light_visibility(SUN_LIGHT, p, n, OFF_SURFACE); }
    let at = ShadeAt(p, n, n, v, frag, false, false, false);
    let lit = surface_shade(s, at, StyleSun(brdf(s, n, v, l) * frame.light_color.rgb * shadow, 1.0, 1.0), n_dot_l * shadow, vec3<f32>(0.0), 1.0, 1.0);
    var spec_s = s;
    spec_s.albedo = vec3<f32>(0.0);
    let spec = lit.specular + brdf(spec_s, n, v, l) * sun_radiance_at(p) * shadow;
    let a = clamp(c.a + max(spec.r, max(spec.g, spec.b)), 0.0, 1.0);
    o = fx_covering((lit.direct + lit.diffuse + lit.specular) / max(a, 1e-4), a);
  } else {
    o = fx_covering(c.rgb * surface_light(frag, p, n, v), c.a);
  }
  if (look.z > 0.0) {
    o.over = vec4<f32>(o.over.rgb + c.rgb * look.z * surface_light(frag, p, -n, v), o.over.a);
  }
  return o;
}

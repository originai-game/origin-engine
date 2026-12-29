// A river fall's curtain (fall/curtain.rs, fall/jet.rs): the jet as a body of water with thickness, drawn with its
// river's group after the surfaces, premultiplied, its faces turned from the eye culled, tested against the depth and
// writing none. Its water is shaded as aerated water: a clear part and a part full of bubbles.
//
// The clear water is the surface shader's optics (water_optics.wgsl, water_reflect.wgsl, water_glitter.wgsl): what lies
// behind the curtain seen through it, bent by its rippled face and dimmed and coloured by the river's own water over
// the path through its thickness; the light that water scatters; the sky and the scene mirrored by Fresnel over its
// facets; and the key light's highlight.
//
// The bubbles scatter light many times and nearly without loss: a layer of them of optical depth tau passes e^-tau
// of the light straight through and scatters the rest. Their scattering per metre is 3 alpha / (2 r) for a void
// fraction alpha of bubbles of radius r (geometric optics: twice their cross-section), here [CURTAIN_BUBBLES]. Of what
// they scatter, a slab of them sends back R = 1 - T and passes on T = 1 / (1 + 3/4 tau (1 - g)) less what crossed
// unscattered (the two-stream slab of a conservative, forward-scattering medium, asymmetry g: Kubelka–Munk), so a
// thin veil of air in a sunlit curtain is grey from the sun's side and glows from the far side, and a curtain white
// through is white from both. How much of its thickness is aerated is the jet's (jet.rs air: none over the brink,
// all of it by its break-up length), broken into streaks by the water's turbulence.
//
// The turbulence is noise fixed in the water: read across the jet (m) and at the time its parcel left the lip, so it
// falls with the water at the water's own speed, stretched down the jet as it speeds up, and tumbling slowly on the
// water's clock. Past its break-up length the sheet tears into strands along the same field (jet.rs torn). Its sides
// thin out over the bank in tongues as uneven as that field, and fray as the air widens them.

// The bubbles' scattering per metre of aerated water (1/m): a void fraction of 0.08 in bubbles 1.5 mm across (3 alpha
// / (2 r), r 0.75 mm).
const CURTAIN_BUBBLES: f32 = 160.0;
// Their asymmetry: bubbles in water scatter forward (Mie, refractive index 0.75).
const CURTAIN_BUBBLE_G: f32 = 0.85;

// How high its foot boils (m) over its speed there squared: half the head it falls with, v^2 / 2g.
const CURTAIN_BOIL: f32 = 0.025;

struct CurtainIn {
  @location(0) position: vec3<f32>,
  @location(1) normal: vec3<f32>,
  // xyz which way the water moves (the body's frame), w its speed (m/s)
  @location(2) flow: vec4<f32>,
  // x across from the jet's middle (m), y down its flight (m), z the seconds since it left the lip, w metres fallen
  @location(3) sheet: vec4<f32>,
  // x its thickness (m), y its half width (m), z the share of its thickness aerated, w how far it has torn (0 to 1)
  @location(4) jet: vec4<f32>,
  // x the fall's own number (0 to 1), y its pool level (m)
  @location(5) fall: vec2<f32>,
  // which of the fall's water it draws: what left the lip from x to y seconds ago (a fluid's before and after)
  @location(6) part: vec2<f32>,
};

struct CurtainOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) normal: vec3<f32>,
  // xyz which way the water moves (world), w its speed
  @location(2) flow: vec4<f32>,
  @location(3) sheet: vec4<f32>,
  @location(4) jet: vec4<f32>,
  @location(5) fall: vec2<f32>,
  @location(6) part: vec2<f32>,
};

// The seconds of its water a curtain breaks up over where a fluid's begins or ends (curtain.rs PART).
const CURTAIN_PART: f32 = 0.35;

// The seconds since the water at a point left the lip, as the noise reads it (the water's clock less its flight).
fn curtain_left(sheet: vec4<f32>) -> f32 {
  return water.body.clock.x - sheet.z;
}

// The jet's turbulence at across `x` (m), its parcel having left the lip at `left` (s), with the finer octave weighed
// by `fine`: x its value (-1 to 1), y its slope across (per m), z its rate along the parcels (per second of water).
// The turbulence's two octaves: the coarser's frequencies across and along (per m, per second of water), the
// finer's over the coarser's (across, along, in time) and its offset.
const CURTAIN_K: vec2<f32> = vec2<f32>(1.8, 2.6);
const CURTAIN_FINE: vec3<f32> = vec3<f32>(2.9, 3.1, 1.7);
const CURTAIN_FINE_AT: vec3<f32> = vec3<f32>(5.2, 1.3, 9.1);

fn curtain_turbulence(x: f32, left: f32, seed: f32, fine: f32) -> vec3<f32> {
  let tumble = water.body.clock.x * 0.4 + seed * 61.0;
  let q = vec3<f32>(x * CURTAIN_K.x, left * CURTAIN_K.y, tumble);
  let a = grad_noise3_deriv(q, 71u);
  let b = grad_noise3_deriv(q * CURTAIN_FINE + CURTAIN_FINE_AT, 72u);
  let w0 = 0.65;
  let w1 = 0.35 * fine;
  return vec3<f32>(
    w0 * a.x + w1 * b.x,
    (w0 * a.y + w1 * b.y * CURTAIN_FINE.x) * CURTAIN_K.x,
    (w0 * a.z + w1 * b.z * CURTAIN_FINE.y) * CURTAIN_K.y,
  );
}

@vertex
fn vs_curtain(in: CurtainIn) -> CurtainOut {
  // Its faces lump outward where the air bulks the water: the turbulence's large scale, as high as the aerated
  // water is thick, more the further it has fallen.
  let left = curtain_left(in.sheet);
  let seed = in.fall.x;
  let tumble = water.body.clock.x * 0.25;
  let lump = grad_noise3(vec3<f32>(in.sheet.x * 0.9 + seed * 17.0, left * 1.3, tumble), 74u) * 0.6
    + grad_noise3(vec3<f32>(in.sheet.x * 2.3 - seed * 5.0, left * 3.1, tumble * 1.6), 75u) * 0.4;
  let amp = (0.6 * in.jet.x + 0.015 * in.sheet.w) * in.jet.z;
  let local = in.position + in.normal * ((0.5 + 0.5 * lump) * amp);
  let world = water.body.model * vec4<f32>(local, 1.0);
  var o: CurtainOut;
  o.clip = frame.view_proj * world;
  o.world = world.xyz;
  o.normal = normalize((water.body.model * vec4<f32>(in.normal, 0.0)).xyz);
  o.flow = vec4<f32>(normalize((water.body.model * vec4<f32>(in.flow.xyz, 0.0)).xyz), in.flow.w);
  o.sheet = in.sheet;
  o.jet = in.jet;
  o.fall = vec2f(seed, local.y - in.fall.y);
  o.part = in.part;
  return o;
}

// The local lights on broken water at `p` seen along `v`, as a matte piece of albedo 1 that lets half through would
// send them on.
fn spray_lamps(pixel: vec2<f32>, p: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
  var sum = vec3<f32>(0.0);
  if (OG_LOCAL_LIGHTS) {
    let lights = frame_lights(pixel, p);
    for (var k = 0u; k < lights.y; k++) {
      let one = frame_light(lights, k);
      let r = local_reach(one, 1.0, p, v);
      if (!r.lit) { continue; }
      sum += r.radiance * light_visibility(ShadowLight(one, false), p, r.l, INTEGRATED) * (0.75 + 0.25 * dot(r.l, v));
    }
  }
  return sum / PI;
}

@fragment
fn fs_curtain(in: CurtainOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  // The water's own coordinates, and how much of them a pixel covers (every derivative here, before any branch).
  let x = in.sheet.x;
  let left = curtain_left(in.sheet);
  let seed = in.fall.x;
  let fx = fwidthFine(x);
  let fl = fwidthFine(left);
  let fine = 1.0 - smoothstep(0.2, 0.5, max(fx * 1.8 * 2.9, fl * 2.6 * 3.1));
  let strands_held = 1.0 - smoothstep(0.2, 0.5, max(fx * 3.6, fl * 0.9));

  let thick = in.jet.x;
  let half_width = in.jet.y;
  let torn = in.jet.w;
  let speed = max(in.flow.w, 0.1);
  let turb = curtain_turbulence(x, left, seed, fine);
  let streak = 0.5 + 0.5 * turb.x;
  // Where it strikes, what it drives under boils back up its foot, white and uneven, however clear it fell.
  let boil = CURTAIN_BOIL * speed * speed;
  // Its froth rolls upward in lumps as wide as high, not drawn out as the falling water is.
  let rolls = vec3f(x, in.fall.y - 0.5 * water.body.clock.x, water.body.clock.x * 0.6 + seed * 43.0);
  let froth_held = 1.0 - smoothstep(0.2, 0.6, max(fx, fwidthFine(in.fall.y)) * 9.0);
  let froth = 0.6 * grad_noise3(rolls * vec3f(3.0, 3.0, 1.0), 78u) + 0.4 * froth_held * grad_noise3(rolls * vec3f(9.0, 9.0, 2.0), 79u);
  let boiling = clamp((speed - 1.0) / 3.0, 0.0, 1.0) * smoothstep(0.0, 0.03, thick)
    * (1.0 - smoothstep(0.0, boil, in.fall.y - boil * froth));
  let air = max(in.jet.z, boiling);

  // How much of the sheet is there: past the break-up length the strands the turbulence draws out (narrow across,
  // seconds of water long), fewer the further it tears, their pattern fading to its mean where a pixel holds several;
  // and its sides, fraying as the air widens them.
  let strand = mix(0.5, 0.5 + 0.5 * grad_noise3(vec3<f32>(x * 3.6 + seed * 13.0, left * 0.9, water.body.clock.x * 0.24), 73u), strands_held);
  // Narrow shear layers split off the surface before the core breaks.
  // Follow parcels down the jet, displacing the fine threads sideways
  // by the large eddies. Filter their footprint before opening gaps.
  let thread_x = x + air * turb.x * 0.08;
  let thread_resolved = 1.0 - smoothstep(0.2, 0.65, max(fwidthFine(thread_x) * 14.0, fl * 8.0));
  let thread = grad_noise3(vec3f(thread_x * 14.0, left * 8.0, seed * 77.0 + water.body.clock.x * 0.7), 76u);
  // Air entrainment breaks the ropes into shorter packets. At impact the
  // last part of the mesh extends below the pool, which (like the jet)
  // writes no depth. Blend into the advected foam over a local jet width.
  let packet_uv = vec2f(thread_x * 29.0, left * 38.0);
  let footprint = fwidthFine(packet_uv);
  let packet = grad_noise3(vec3f(packet_uv, seed * 31.0 + water.body.clock.x), 77u)
    * (1.0 - smoothstep(0.25, 0.85, max(footprint.x, footprint.y)));
  let core = mix((strand - 0.5) * 2.0 + turb.x + thread * thread_resolved + air * packet, 2.0 * froth, boiling);
  let mixing_depth = clamp(max(thick * 1.5, 0.6 * boil * boiling), 0.08, 0.5);
  let above_pool = mix(1.0, smoothstep(-0.15, 1.0, in.fall.y / mixing_depth + 0.45 * core), smoothstep(0.0, 0.1, in.sheet.w));
  let gaps = mix(0.12, 1.0 - smoothstep(-0.62, -0.26, core), strands_held);
  let sheet_cover = (1.0 - air * air * gaps) * clamp(1.0 - torn * (1.6 - 2.4 * strand), 0.0, 1.0);
  let fray = 0.02 + 0.08 * half_width + (0.04 * half_width + 0.1) * air;
  let side = clamp((half_width - abs(x) + (streak - 0.5) * fray) / fray, 0.0, 1.0);
  // And none where the lip's rock let no water over (jet.rs share). A film holds down to a few millimetres over the
  // glassy brink; in the air, and the sooner once it takes some, the turbulence tears one of a few centimetres, first
  // between its streaks, so the edge of a thread frays as the jet's sides do.
  let film = smoothstep(0.0, 1.0, thick / (0.004 + 0.05 * max(air, smoothstep(0.0, 0.3, in.sheet.w)) * (1.2 - streak)));
  // Where a fluid's water follows it or runs ahead of it, it breaks up among that water along the same turbulence.
  let since = in.sheet.z - in.part.x + CURTAIN_PART;
  let until = in.part.y + min(in.part.y, CURTAIN_PART) - in.sheet.z;
  let whole = clamp(min(since, until) / CURTAIN_PART, 0.0, 1.0);
  let parted = smoothstep(0.0, 0.3, 1.3 * whole - (0.5 - 0.35 * clamp(core, -1.4, 1.4)));
  let drawn = style_toon();
  // A drawn curtain is one whole sheet with a clean edge.
  let sheet = side * film * above_pool * parted;
  let cover = select(sheet_cover * sheet, smoothstep(0.3, 0.45, sheet), drawn);
  if (cover < 0.003) { discard; }

  let p = in.world;
  let v = toward_eye(p);
  let l = normalize(frame.light_dir.xyz);
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let px = in.clip.xy;
  let uv = px * water.body.screen.zw;
  let ng = normalize(select(-in.normal, in.normal, front));
  let along = normalize(in.flow.xyz);
  let across = normalize(cross(along, ng) + vec3<f32>(1e-5, 0.0, 0.0));
  // The face rippled by the turbulence: its height across and down the jet (a second of water is `speed` metres).
  let relief = 0.25 * thick * (0.6 + 0.6 * air);
  let facet = normalize(ng - across * (turb.y * relief) + along * (turb.z * relief / speed));
  // The same visible facets as on the river above the lip.
  let n = normalize(facet + v * max(0.05 - dot(facet, v), 0.0));

  // The light on it.
  var sun = 1.0;
  if (frame.light_dir.w > 0.5) {
    let nl = select(-ng, ng, dot(ng, l) >= 0.0);
    sun = light_visibility(SUN_LIGHT, p, nl, OFF_SURFACE);
  }
  let sun_e = frame.light_color.rgb * sun;
  let gi = gi_sample_at(p, ng);
  let sky_e = surface_irradiance(ShadeAt(p, up, up, v, px, false, false, false), up, gi);
  // The light around a point in the open, half of it the sky's (surface_irradiance is what a matte face of albedo 1
  // returns of it, as fx_light.wgsl reads it).
  let around = sky_e * 0.5;
  if (drawn) {
    // A few broad bands down the fall, of its water's two tones and white, the more white the further it has fallen,
    // and white where it strikes and along its sides.
    let light = sun_e * (0.35 + 0.65 * max(dot(ng, l), 0.0)) / PI + sky_e;
    let bend = 0.12 * turb.x;
    let lane = value_noise2(vec2<f32>(x * 0.9 + bend + seed * 37.0, left * 0.5), 53);
    let narrow = value_noise2(vec2<f32>(x * 3.4 + 2.0 * bend - seed * 19.0, left * 0.9), 54);
    let run = 0.5 * lane + 0.5 * narrow;
    let soft = clamp(1.7 * fx, 0.03, 0.2);
    let deep = drawn_water(water.body.absorption.rgb, water.body.scattering.rgb, 1.0, 0.01);
    let light_tone = drawn_water(water.body.absorption.rgb, water.body.scattering.rgb, 0.0, 0.01);
    let shade = 0.35 + 0.4 * smoothstep(-soft, soft, run - 0.42);
    let edge = smoothstep(0.86, 0.9, abs(x) / max(half_width, 1e-3) + 0.06 * turb.x);
    let stroke = smoothstep(-soft, soft, run - mix(0.72, 0.52, smoothstep(0.0, 3.0, in.sheet.w)));
    let foot = smoothstep(0.45, 0.55, boiling);
    let white = max(max(edge, stroke), foot);
    let color = mix(mix(deep, light_tone, shade), water.body.foam_color.rgb, white) * light;
    return vec4<f32>(apply_fog_over(color, p) * cover, cover);
  }

  // The bubbles: how many the view crosses, the streaks the turbulence draws in them (and strands are air through).
  // Its edges take air from the side as well as the faces, so they whiten first and fray into spray.
  // Coverage already accounts for the gaps between strands in the premultiplied result. A ray hitting a
  // strand crosses its whole thickness, at the angle *inside* the water (Snell on the mean face).
  let nv = dot(ng, v);
  let path = thick * inverseSqrt(1.0 - (1.0 - nv * nv) / (WATER_IOR * WATER_IOR));
  let rim = (1.0 - smoothstep(0.0, 1.5 * fray, half_width - abs(x))) * min(4.0 * air, 1.0);
  // The clear channels between ropes carry fewer bubbles; avoid the
  // uniform opaque slab from clamping the aeration of every parcel to 1.
  let aerated = max(air * smoothstep(-0.55, 0.25, core), max(torn, rim));
  // What boils at its foot is a mound of froth, thicker than the sheet that drives it up.
  let tau = CURTAIN_BUBBLES * (path + 0.5 * boil * boiling) * aerated;
  let direct = exp(-tau);
  let passed = 1.0 / (1.0 + 0.75 * tau * (1.0 - CURTAIN_BUBBLE_G));
  let back_share = 1.0 - passed;
  let through_share = max(passed - direct, 0.0);
  // The sun on the face the eye sees, wrapped round as light crosses bubbly water; the sun on the far face, carried
  // through; the sky on both. The hollows between the streaks see less of it.
  let toward = dot(n, l);
  let near_side = max((toward + 0.35) / 1.35, 0.0) * back_share;
  let far_side = max(-dot(ng, l), 0.0) * through_share;
  let hollow = mix(0.7, 1.0, clamp(streak + air * (0.45 * thread * thread_resolved + 0.6 * packet), 0.0, 1.0));
  let white = water.body.foam_color.rgb * hollow * (sun_e * ((near_side + far_side) / PI) + (around + spray_lamps(px, p, v)) * back_share);

  // The clear water: what lies behind, bent by the face and seen through the water's path; the light it scatters;
  // its reflection and the key light's highlight.
  let here = view_depth_of(p);
  let under_here = textureLoad(under_depth, under_texel(uv), 0).r;
  let straight = max(under_here - here, 0.0) / max(dot(-v, frame.view_forward.xyz), 0.05);
  var ruv = refracted_uv(uv, p, v, n, ng, straight, path);
  if (textureLoad(under_depth, under_texel(ruv), 0).r < here) { ruv = uv; }
  let behind = unexposed(textureSampleLevel(scene_color, water_clamp, ruv, 0.0).rgb);
  let thin = water_thin(water.body.absorption.rgb, water.body.scattering.rgb, path, -dot(l, v), sun_e, around);
  let sigma = 0.08 + 0.2 * air;
  let fresnel = water_fresnel(dot(n, v), sigma);
  let rough = clamp(sqrt(sigma), 0.0, 1.0);
  let reflected = water_environment(reflect(-v, n), p, rough, gi);
  let body = behind * thin.passes + thin.sends;
  let clear = mix(body, reflected, fresnel);
  // The highlight in the face's own frame (its normal up): its facets' slopes spread by the turbulence finer than
  // the face holds.
  let span = orthonormal_basis(n);
  let basis = mat3x3<f32>(span[0], n, span[1]);
  let spread = 0.004 + 0.02 * air;
  let glint = water_glitter(vec2<f32>(0.0), vec3<f32>(spread, spread, 0.0), v * basis, l * basis, sun_e);

  // What the bubbles pass on they hardly turn: a thin veil of them shows what lies behind it, not the sky before it.
  let color = (clear + glint) * direct + body * through_share + white;
  return vec4<f32>(apply_fog_over(color, p) * cover, cover);
}

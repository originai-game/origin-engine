// A fall's curtain (water_fall.rs): the sheets through the jet's thickness, premultiplied over the river's surface,
// tested against the depth and writing none. Each sheet is water as thick as the jet's share of it: glassy and
// refracting what lies behind over the brink, streaked white as it takes air, and drawn out into strands past its
// break-up length, with the rock showing between them. Its streaks and lumps are noise fixed in the water itself: read
// at the time each parcel left the lip (the frame's time less how long it has fallen), so they fall with the jet at its
// own speed, faster as it falls, never sliding over a still sheet. A short fall's lip breaks into chutes over the rock
// of its step: noise fixed across the lip, not in the water, so the chutes stand where the rock lets them.

struct FallOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) normal: vec3<f32>,
  // x across (0 to 1), y metres down its flight
  @location(2) uv: vec2<f32>,
  // x the share of its flight, y the seconds since it left the lip, z which sheet (0 to 1), w how far through its
  // break-up length
  @location(3) flight: vec4<f32>,
  // x its speed (m/s), y its thickness, z its width (m), w its drop in whole decimetres plus its own hash (0 to 1)
  @location(4) jet: vec4<f32>,
};

// The fall's drop (m) and its own hash, out of the curtain's `jet.w`.
fn fall_drop(jet: vec4<f32>) -> f32 {
  return floor(jet.w) * 0.1;
}

fn fall_seed(jet: vec4<f32>) -> f32 {
  return fract(jet.w);
}

// The share of the lip's width water runs over at `x` metres across (0 to 1): all of a tall fall's, a short fall's in
// chutes between the rock of its step (wider the more water it carries), as noise fixed across the lip.
fn fall_chutes(x: f32, jet: vec4<f32>) -> f32 {
  let seed = fall_seed(jet);
  let n = foam_noise(vec2<f32>(x * 0.55 + seed * 97.0, seed * 31.0)) * 0.7
    + foam_noise(vec2<f32>(x * 1.7 + seed * 53.0, 7.0 + seed * 11.0)) * 0.3;
  // A short fall breaks over its step's rock; past some 3 m of drop the jet leaves its lip whole.
  let cascade = 1.0 - smoothstep(1.0, 3.0, fall_drop(jet));
  let open = smoothstep(0.36, 0.48, n);
  return mix(1.0, open, cascade);
}

@vertex
fn vs_fall(
  @location(0) position: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) flight: vec4<f32>,
  @location(15) jet: vec4<f32>,
) -> FallOut {
  let n = normalize((water.model * vec4<f32>(normal, 0.0)).xyz);
  // The lumps a falling jet throws out of its plane: in the water's own coordinates (across, the time it left the
  // lip), growing as it falls and takes air, the faces further than the core. A plane curtain read as a pane of glass.
  let seed = fall_seed(jet);
  let x = uv.x * jet.z;
  let left = frame.time.x - flight.y;
  let face = abs(flight.z * 2.0 - 1.0);
  let lump = foam_noise(vec2<f32>(x * 0.7 + seed * 17.0, left * 1.4)) * 0.65
    + foam_noise(vec2<f32>(x * 2.1 - seed * 5.0, left * 3.3)) * 0.35 - 0.5;
  let grow = (0.6 * jet.y + 0.035 * uv.y) * (0.6 + 0.8 * face) * smoothstep(0.0, 0.6, uv.y);
  let world = water.model * vec4<f32>(position, 1.0) + vec4<f32>(n * lump * grow, 0.0);
  var o: FallOut;
  o.clip = frame.view_proj * world;
  o.world = world.xyz;
  o.normal = n;
  o.uv = uv;
  o.flight = flight;
  o.jet = jet;
  return o;
}

@fragment
fn fs_fall(in: FallOut, @builtin(front_facing) front: bool) -> @location(0) vec4<f32> {
  let sheet = in.flight.z;
  let seed = fall_seed(in.jet);
  let salt = sheet * 37.0 + seed * 113.0;
  // Across in metres, and the time the parcel here left the lip (s): the material coordinates of the water.
  let x = in.uv.x * in.jet.z;
  let left = frame.time.x - in.flight.y;
  // The streaks: long along the fall (a parcel's air comes in strands), narrow across, two octaves.
  let streak = foam_noise(vec2<f32>(x * 2.3 + salt, left * 3.1)) * 0.65
    + foam_noise(vec2<f32>(x * 7.9 - salt, left * 9.7)) * 0.35;
  // The strands a breaking jet draws out into: narrow across and long down it (the water stretches as it speeds up,
  // so a strand is seconds of water long and centimetres wide).
  let strand = foam_noise(vec2<f32>(x * 3.4 + salt * 1.3, left * 0.8)) * 0.6
    + foam_noise(vec2<f32>(x * 11.0 - salt, left * 2.2)) * 0.4;
  // How much air it holds: none over the brink, its faces first, white nearly through by the break-up length. A jet
  // entrains air only once its surface turbulence has grown through it (Ervine & Falvey 1987: metres of fall, not a
  // share of it), so a short step falls glassy, white only at its foot.
  let core = 1.0 - abs(sheet * 2.0 - 1.0);
  let air = smoothstep(0.02, 0.9, in.flight.w) * smoothstep(0.2, 3.0, in.uv.y) * mix(1.0, 0.7, core);
  // The foot boils white where the jet strikes the pool, whatever its height.
  let foot = smoothstep(0.82, 1.0, in.flight.x) * smoothstep(0.1, 0.5, in.uv.y);
  let white = max(smoothstep(1.0 - air, 1.2 - air, streak), foot * smoothstep(0.25, 0.6, streak));
  // Past its break-up length the jet is strands and drops, not a sheet: what is left of it is the strands, thinner the
  // further it falls (the drops between them are the particles').
  let torn = smoothstep(0.35, 1.5, in.flight.w);
  let keep = mix(0.0, 0.66, torn);
  let cover = smoothstep(keep, keep + 0.12, strand);
  // The lip's chutes, softened by the water's own streaks so their edges fray as they fall.
  let chute = smoothstep(0.15, 0.6, fall_chutes(x + (streak - 0.5) * 0.25 * in.uv.y, in.jet));
  // The sides fray: strands with the rock between them.
  let side = min(in.uv.x, 1.0 - in.uv.x) * in.jet.z / max(0.15 * in.jet.z, 0.2) + (streak - 0.5) * 0.8;
  let fray = smoothstep(0.1, 0.7, side);
  // The water's own opacity through its share of the thickness (Beer–Lambert for clear water is slight; the bubbles
  // a white jet carries scatter nearly all of it).
  let path = in.jet.y / 3.0 / max(abs(dot(normalize(frame.view_pos.xyz - in.world), in.normal)), 0.15);
  let glass = 1.0 - exp(-path * 2.5);
  // The core sheet is the water itself: it draws what lies behind refracted through it, so it covers; the faces
  // add only the air they carry over it.
  let a = clamp(mix(mix(0.04, 0.9, core * core), 0.97, white) * cover * chute * fray, 0.0, 1.0);
  if (a < 0.002) { discard; }
  // Lit: the white as white water, the glassy part refracting what lies behind it and mirroring the sky.
  let n = select(-in.normal, in.normal, front);
  let l = normalize(frame.light_dir.xyz);
  let v = normalize(frame.view_pos.xyz - in.world);
  var sun = 1.0;
  if (water.extra.x > 0.0 && frame.light_dir.w > 0.5) {
    sun = mix(1.0, cascade_shadow(in.world, n, max(dot(n, l), 0.0)), water.extra.x);
  }
  // The white is brightest where it is thickest: strands at the edge of their cover are thin water, greyed by what
  // shows through them.
  let body = smoothstep(keep, keep + 0.35, strand);
  let whitewater = water.foam.rgb * white_water_light(n, l, sun) * mix(0.7, 1.0, body);
  let px = in.clip.xy * water.screen.zw;
  let bent = clamp(px + n.xz * 0.02 * (0.5 + streak), vec2<f32>(0.0), vec2<f32>(1.0));
  let behind = textureSampleLevel(scene_color, water_sampler, bent, 0.0).rgb;
  let fresnel = 0.02 + 0.98 * pow(1.0 - max(dot(n, v), 0.0), 5.0);
  let sky = ambient_light_level(reflect(-v, n), in.world) * frame.params.x;
  // The sun on its moving surface: a tight glint that the streaks break up.
  let glint = pow(max(dot(reflect(-l, n), v), 0.0), 180.0) * sun * (0.4 + 0.6 * streak) * 6.0;
  let clear = mix(behind * mix(vec3<f32>(1.0), water.shallow.rgb, glass), sky, fresnel)
    + frame.light_color.rgb * glint * fresnel;
  let lit = mix(clear, whitewater, white);
  return vec4<f32>(apply_fog(lit, in.world) * a, a);
}

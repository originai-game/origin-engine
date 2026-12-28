// A particle's quad (particle_draw.wgsl): camera-facing, upright on or
// lying across the emitter's axis, or stretched along the velocity; sized
// and coloured by the emitter's curves, animated through a sprite sheet,
// no larger than SCREEN_CAP of the view.

// Where a drop of a distant rain particle lies from it, by the drop's own
// random number: the same all its life.
fn rain_scatter(drop: u32) -> vec3<f32> {
  let b = pcg(drop);
  return (2.0 * vec3<f32>(hash_to_unit(drop), hash_to_unit(b), hash_to_unit(pcg(b))) - 1.0) * RAIN_SCATTER;
}

// Whether any of a distant drop's streak can show: most of the rain round
// the eye is beside or behind the view, and ends here.
fn rain_in_view(at: vec3<f32>, vel: vec3<f32>) -> bool {
  let range = distance(at, view.cam_pos.xyz);
  if (range <= RAIN_NEAR || range >= RAIN_FAR) { return false; }
  let clip = view.view_proj * vec4<f32>(at, 1.0);
  let reach = view.view_proj * vec4<f32>(vel * max(emitter.render.y, 0.0), 0.0);
  return all(abs(clip.xy) <= vec2<f32>(1.02 * clip.w) + abs(reach.xy) + abs(reach.w));
}

// The least width (pixels of the target) of a puff whose corners gather the
// light around it (`corner_around`). Under it six vertices' gathers cost more
// than the fragments': 40 000 specks took three times as long at 4 pixels, as
// long at 16 to 24.
const CORNER_PIXELS: f32 = 20.0;
// Where on the way from the puff's middle to a corner it gathers it: within its
// medium, which thins to nothing at the quad's edge.
const CORNER_REACH: f32 = 0.5;

// `p` brought before what hides it from the eye, as `puff_lit` does at a
// fragment, and how far behind that it was (m into the view). Past the view's
// edge, where the scene's depth is not known, from the edge.
fn before_scene(p: vec3<f32>) -> vec4<f32> {
  let at = view.view_proj * vec4<f32>(p, 1.0);
  if (at.w <= 1e-4) { return vec4<f32>(p, 0.0); }
  let right = view.cam_right.xyz;
  let up = view.cam_up.xyz;
  let ndc = at.xy / at.w;
  let on = clamp(ndc, vec2<f32>(-1.0), vec2<f32>(1.0));
  let metres = (on - ndc) * at.w / max(abs(vec2<f32>((view.view_proj * vec4<f32>(right, 0.0)).x, (view.view_proj * vec4<f32>(up, 0.0)).y)), vec2<f32>(1e-6));
  let shown = p + right * metres.x + up * metres.y;
  let size = vec2<i32>(textureDimensions(scene_depth));
  let texel = min(vec2<i32>((on * vec2<f32>(0.5, -0.5) + 0.5) * vec2<f32>(size)), size - vec2<i32>(1));
  let hidden = max(dot(shown - view.cam_pos.xyz, view.cam_forward.xyz) - textureLoad(scene_depth, texel, 0).r, 0.0);
  let v = toward_eye(shown);
  return vec4<f32>(shown - v * (hidden / dot(v, view.cam_forward.xyz)), hidden);
}

// Where a corner of a puff round `center` takes the light around it: before
// the wall or the ground it lies behind, whose far side is another room's. A
// corner that something nearer than the puff's ball hides takes the light at
// its middle.
fn corner_point(corner: ParticleOut, center: vec3<f32>) -> vec3<f32> {
  let p = mix(center, corner.world, CORNER_REACH);
  if (corner.depth.z >= 0.0) { return p; }
  let reach = 2.0 * corner.depth.y;
  let own = before_scene(p);
  if (own.w <= reach) { return own.xyz; }
  let middle = before_scene(center);
  return select(center, middle.xyz, middle.w <= reach);
}

fn vs_billboard(vi: u32, slot: ParticleIn, res_scale: f32) -> ParticleOut {
  var o: ParticleOut;
  o.clip = vec4f(2.0, 2.0, 2.0, 1.0);
  var p = slot;
  var splash = 1.0;
  let ws = frame.weather_shelter;
  var d: Drawn;
  if (vi >= 6u && emitter.info.w == 2u) {
    // The extra draw after the ordinary quad's six indices. A 19.2 m
    // square covers the 6 m ball sheared by up to 45 degrees of wind.
    if (ws.x < 0.5 || frame.weather.w <= 0.0) { return o; }
    let index = i32(vi / 6u) - 1;
    let fall = rain_fall();
    let base = vec2i(floor(rain_grid(frame.view_pos.xyz, fall))) - 32;
    let cell = base + vec2i(index % 64, (index / 64) % 64);
    let hit = rain_impact(cell, index / 4096, fall, true);
    if (hit.weight <= 0.0) { return o; }
    let elapsed = hit.age;
    var velocity = fall * ((3.6 + 1.6 * hit.seed) / -fall.y);
    var pos = hit.pos + velocity * elapsed;
    var width = 0.001 + 0.0009 * hit.seed;
    splash = hit.weight * smoothstep(-0.25, -0.12, elapsed);
    if (elapsed >= 0.0) {
      let launch = 0.48 + 0.72 * hit.seed;
      let duration = 2.0 * launch / 9.81;
      if (elapsed >= duration) { return o; }
      let angle = TAU * fract(hit.seed * 47.0);
      let eject = vec3f(0.5 * cos(angle), launch, 0.5 * sin(angle));
      pos = hit.pos + eject * elapsed - vec3f(0.0, 4.905 * elapsed * elapsed, 0.0);
      velocity = eject - vec3f(0.0, 9.81 * elapsed, 0.0);
      width = 0.008;
      splash *= 1.0 - smoothstep(0.45, 1.0, elapsed / duration);
    }
    // Evaluated at the drawn instant already; do not interpolate again.
    p = ParticleIn(vec4f(pos, 0.5), vec4f(velocity, 1.0), vec4f(width, 0.0, 0.0, hit.seed));
    d = Drawn(pos, 0.5, true);
  } else {
    d = drawn_particle(p.pos_age, p.vel_life);
    if (!d.alive) { return o; }
    if (emitter.info.w == 3u) {
      let lens = 0.5 * view.screen.y * abs((view.view_proj * vec4<f32>(view.cam_up.xyz, 0.0)).y);
      let kept = rain_kept((view.view_proj * vec4<f32>(p.pos_age.xyz, 1.0)).w, lens, p.misc.x);
      if (!rain_drawn(Particle(p.pos_age, p.vel_life, p.misc), kept)) { return o; }
      let drop = pcg(bitcast<u32>(p.misc.w) + vi / 6u);
      d.pos += rain_scatter(drop);
      if (!rain_in_view(d.pos, p.vel_life.xyz)) { return o; }
      p.misc.x /= kept;
      // The quad past its drops stands for them all, as wide as they are
      // together: what a view or a probe draws (particles_gpu/renderer.rs).
      if (vi >= 6u * RAIN_DROPS) { p.misc.x *= f32(RAIN_DROPS); }
    }
  }
  let q = quad_corner(vi);
  let c = vec2<f32>(
    mix(emitter.crop.x, emitter.crop.z, q.x) - 0.5,
    0.5 - mix(emitter.crop.w, emitter.crop.y, q.y),
  );
  o.oit_key = oit_key4(p.pos_age, vec3<f32>(f32(vi / 3u), p.misc.x, 0.0));
  let age = d.age;
  let t = clamp(age / max(p.vel_life.w, 1e-6), 0.0, 1.0);
  var size = particle_size(p.misc.x, t);
  var center = d.pos;
  var vel = p.vel_life.xyz;
  if (emitter.sheet2.w > 0.5) {
    center = (emitter.transform * vec4<f32>(center, 1.0)).xyz;
    vel = (emitter.transform * vec4<f32>(vel, 0.0)).xyz;
  }
  let blown = emitter.info.w == 4u;
  if (blown && p.misc.w >= blown_in(center)) { return o; }
  // A drop may be born under a roof. Test its world position, not
  // just crossings, against the first surface along the fall.
  if ((vi < 6u || emitter.info.w == 3u) && emitter.info.w != 0u && !blown && ws.x > 0.5) {
    let clip = frame.weather_view_proj * vec4f(center, 1.0);
    let outer = p.misc.w >= shelter_weight(center);
    let uv = clip.xy * vec2f(0.5, -0.5) * select(1.0, 0.25, outer) + 0.5;
    if (all(uv >= vec2f(0.0)) && all(uv < vec2f(1.0)) && clip.z <= 1.0) {
      let at = uv * ws.z;
      let layer = u32(outer);
      let open = shelter_reached(at, layer, clip.z);
      if (!open && p.misc.w < shelter_far(center)) { return o; }
      // The resolved drops take over the last metre above a close hit.
      if (open && emitter.info.w == 2u && frame.weather.w > 0.0) {
        let fall = rain_fall();
        let dz = (frame.weather_view_proj * vec4f(fall, 0.0)).z;
        let end = clip.z - dz / fall.y;
        if (!shelter_reached(at, layer, end)) {
          let gap = (shelter_depth(at, layer, clip.z, end, 7) - clip.z) / dz;
          splash -= rain_near(center + fall * gap) * (1.0 - smoothstep(0.45, 1.0, -gap * fall.y));
        }
      }
    }
  }
  var right = view.cam_right.xyz;
  var up = view.cam_up.xyz;
  // The view's height in world units at the particle (orthographic: the
  // same everywhere): the cap on its size.
  let at = view.view_proj * vec4<f32>(center, 1.0);
  let per_unit = abs((view.view_proj * vec4<f32>(up, 0.0)).y);
  let view_height = 2.0 * max(at.w, 1e-4) / max(per_unit, 1e-6);
  // The sun's view (vs_sun) has no eye for a puff to come close to.
  let cap = select(SCREEN_CAP, 1e6, view.cam_forward.w > 0.0);
  size *= min(1.0, cap * view_height / max(max(size.x, size.y), 1e-6));
  var offset: vec3<f32>;
  let v2 = vec2<f32>(dot(vel, right), dot(vel, up));
  let speed = length(v2);
  let align = particle_align();
  // Behind glass (oit_arena.wgsl OIT_BEHIND), what stands whole before the
  // nearest pane ends here and not fragment by fragment. A quad that faces
  // the camera, streaks included, is as deep as its centre throughout.
  if (at.w + select(0.0, max(size.x, size.y), align >= 2u) < view.cam_right.w) { return o; }
  // A subpixel quad can fall between sample centres. Widen its footprint
  // in target pixels and preserve its integrated coverage, not its peak.
  let pixel = view_height * res_scale / view.screen.y;
  var coverage = 1.0;
  var profile_scale = 1.0;
  var diameter = max(size.x, size.y);
  var centered_offset = vec3<f32>(0.0);
  if (align == 1u && speed > 1e-4) {
    let axis = v2 / speed;
    let len = size.y + speed * max(emitter.render.y, 0.0);
    let along = right * axis.x + up * axis.y;
    let across = right * -axis.y + up * axis.x;
    // A streak narrower than a pixel (a raindrop, a far spark) is drawn a
    // pixel wide at the share of it it covers (Persson's phone-wire
    // anti-aliasing, 2011): thinner than that it would fall between the
    // pixel centres and flicker in and out along its length.
    let width = max(size.x, pixel);
    let height = max(len, pixel);
    profile_scale = size.x / width;
    coverage = profile_scale * (len / height);
    offset = along * (c.y * height - emitter.pivot.y * len) + across * (c.x * width - emitter.pivot.x * size.x);
    centered_offset = along * (c.y * height) + across * (c.x * width);
  } else {
    if (align >= 2u) {
      let b = particle_basis(align, center);
      right = b[0];
      up = b[1];
    }
    let rot = particle_rotation(p.misc, age, p.vel_life.w, t);
    let cs = cos(rot);
    let sn = sin(rot);
    // A radial profile reaches zero at its edge. Give it a sample on
    // either side of the centre even when it straddles four pixels.
    let footprint = max(size, vec2<f32>(2.0 * pixel));
    diameter = max(footprint.x, footprint.y);
    let ratio = size / footprint;
    coverage = ratio.x * ratio.y;
    let x = right * cs + up * sn;
    let y = up * cs - right * sn;
    centered_offset = x * (c.x * footprint.x) + y * (c.y * footprint.y);
    offset = centered_offset - x * (emitter.pivot.x * size.x) - y * (emitter.pivot.y * size.y);
  }
  let world = center + offset;
  o.clip = frame.view_proj * vec4<f32>(world, 1.0);
  // Centred on the quad whatever its pivot or rotation.
  let facing = vec2<f32>(dot(centered_offset, view.cam_right.xyz), dot(centered_offset, view.cam_up.xyz)) / max(diameter, 1e-6);
  // The sprite sheet frame.
  let columns = max(emitter.sheet.x, 1.0);
  let rows = max(emitter.sheet.y, 1.0);
  let views = max(f32(emitter.info.z), 1.0);
  let frames = max(emitter.sheet.z / views, 1.0);
  let mode = u32(emitter.sheet.w);
  // Where it is in the frames played so far (a blended sheet fades by
  // its fraction into the next; one playing once holds its last frame).
  var played = 0.0;
  var total = frames;
  if (mode == 1u) {
    let cycles = max(emitter.sheet2.x, 0.0);
    total = max(cycles * frames, 1.0);
    played = clamp(t * cycles * frames, 0.0, max(total - 1e-4, 0.0));
  }
  if (mode == 2u) { played = age * max(emitter.sheet2.x, 0.0); }
  var f = floor(played) % frames;
  if (mode == 3u) { f = min(floor(p.misc.w * frames), frames - 1.0); }
  // Directions and time wrap independently. Directional sheets have no
  // effect material, so their two view bases can use its flat varying.
  var base = 0.0;
  if (views > 1.0) {
    let eye = particle_eye(center);
    let local = vec2<f32>(dot(eye, normalize(emitter.transform[0].xyz)), dot(eye, normalize(emitter.transform[2].xyz)));
    var angle = 0.0;
    if (dot(local, local) > 1e-8) { angle = atan2(local.x, local.y); }
    let index = fract(angle / TAU) * views;
    base = (floor(index) % views) * frames;
    o.fx_a = vec4<f32>(((floor(index) + 1.0) % views) * frames, fract(index), f, (f + 1.0) % frames);
  }
  o.uv = sheet_uv(base + f, c, columns, rows);
  var fade = 0.0;
  if (emitter.sheet2.z > 0.5 && (mode == 1u || mode == 2u)) {
    fade = fract(played);
    if (mode == 1u && played >= total - 1.0) { fade = 0.0; }
  }
  o.uv_next = vec4<f32>(sheet_uv(base + (f + 1.0) % frames, c, columns, rows), fade, select(-1.0, base + f, frames > 1.0 || views > 1.0));
  // A streak drawn wider than it is keeps its own width's place across
  // it (its round fall-off across a pixel-wide quad left it dashed), and
  // along it: a drop crossing the exposure at its speed is as bright all
  // along its streak, its ends rounded over its own width, which is under
  // a pixel (the dot's fall-off along it drew a short dash).
  o.place = vec4<f32>(c * profile_scale, facing);
  o.shape_uv = vec2<f32>(c.x + 0.5, 0.5 - c.y);
  // A torn puff along its velocity is torn into threads that way.
  if ((emitter.info.w == 0u || blown) && (align != 1u || emitter.look.w > 0.0)) {
    puff_density(&o, t, p.misc.w, diameter / pixel);
  }
  particle_effect(&o, t, p.misc.w);
  o.color = color_curve(t, p.misc.w) * emitter.color;
  if (emitter.info.w == 3u) {
    let range = distance(center, view.cam_pos.xyz);
    // Keep the first 80 m populated, then fade before the emitter ends at 92 m.
    coverage *= smoothstep(RAIN_NEAR, 14.0, range) * (1.0 - smoothstep(80.0, RAIN_FAR, range));
  }
  o.color.a *= coverage * splash;
  let r = 0.5 * max(size.x, size.y);
  o.depth = vec4<f32>(dot(world - view.cam_pos.xyz, view.cam_forward.xyz), r, particle_fades(r));
  // A puff of medium that faces the camera stands for a ball. Its quad meets
  // the depth test at the ball's front where scene_depth holds what cuts the
  // rest.
  if (fx_kind(emitter.look) == FX_MEDIUM && align == 0u && o.depth.z > 0.0) {
    if (view.cam_up.w > 0.0) {
      let ahead = clamp(o.depth.x * 0.5, 0.0, max(r, 0.5 * o.depth.z));
      let front = frame.view_proj * vec4<f32>(world - view.cam_forward.xyz * ahead, 1.0);
      o.clip.z = front.z / front.w * o.clip.w;
    }
    o.depth.z = -o.depth.z;
  }
  o.world = world;
  o.normal = -view.cam_forward.xyz;
  // The light around a puff turns slowly across it: its corners carry it, for
  // a gather of the probes at each of millions of fragments. (The sun's view
  // draws no light.)
  if (fx_kind(emitter.look) == FX_MEDIUM && u32(emitter.render.w) == AROUND_FIELD && emitter.info.w == 0u
    && diameter >= CORNER_PIXELS * pixel && view.cam_forward.w == 0.0) {
    o.around = corner_around(o, world - centered_offset);
  }
  return o;
}

@vertex
fn vs(@builtin(vertex_index) vi: u32, p: ParticleIn) -> ParticleOut {
  return vs_billboard(vi, p, 1.0);
}

// Lights a streak of mist (AROUND_OPEN) whole at its corners. It is a few
// pixels wide and lies under dozens of others: every fragment found the same
// light and marched the same air again.
fn streak_lit(o: ptr<function, ParticleOut>) {
  if (!STREAK_CORNERS || (*o).color.a <= 0.0 || particle_align() != 1u || u32(emitter.render.w) != AROUND_OPEN) { return; }
  if (fx_kind(emitter.look) != FX_MEDIUM || emitter.info.w != 0u || emitter.sheet2.y > 0.5 || effect_on()) { return; }
  let at = (*o).clip;
  let frag = (at.xy / max(at.w, 1e-4) * vec2<f32>(0.5, -0.5) + 0.5) * view.screen.xy;
  let c = particle_hue((*o).color);
  let shown = streak_ends((*o).world, frag, (*o).depth.y, c);
  (*o).around = vec4<f32>(shown.thin, 2.0);
  (*o).fx_b = vec4<f32>(shown.dense, 0.0);
}

@vertex
fn vs_half(@builtin(vertex_index) vi: u32, p: ParticleIn) -> ParticleOut {
  var o = vs_billboard(vi, p, 2.0);
  streak_lit(&o);
  return o;
}

// From the sun (puff_depth.rs), whose view is not the frame's. A particle
// that draws nothing has its corners in one point.
@vertex
fn vs_sun(@builtin(vertex_index) vi: u32, p: ParticleIn) -> ParticleOut {
  var o = vs_billboard(vi, p, 1.0);
  o.clip = view.view_proj * vec4<f32>(o.world, 1.0);
  return o;
}

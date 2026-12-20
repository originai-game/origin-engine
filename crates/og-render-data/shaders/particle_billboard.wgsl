// A particle's quad (particle_draw.wgsl): camera-facing, upright on or
// lying across the emitter's axis, or stretched along the velocity; sized
// and coloured by the emitter's curves, animated through a sprite sheet,
// no larger than SCREEN_CAP of the view.

fn vs_billboard(vi: u32, p: ParticleIn, res_scale: f32) -> ParticleOut {
  var o: ParticleOut;
  let d = drawn_particle(p.pos_age, p.vel_life);
  if (!d.alive) {
    o.clip = vec4<f32>(2.0, 2.0, 2.0, 1.0);
    return o;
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
  // A drop may be born under a roof. Test its world position, not
  // just crossings, against the first surface along the fall.
  let ws = frame.weather_shelter;
  var splash = 1.0;
  if (emitter.info.w != 0u && ws.x > 0.5) {
    let clip = frame.weather_view_proj * vec4f(center, 1.0);
    let uv = clip.xy * vec2f(0.5, -0.5) + 0.5;
    if (all(uv >= vec2f(0.0)) && all(uv < vec2f(1.0)) && clip.z <= 1.0) {
      let depth = textureLoad(shadow_atlas, vec2i(uv * ws.z), i32(ws.x - 0.5), 0);
      if (clip.z > depth && p.misc.w < shelter_weight(center)) {
        // Trace back along the drop, never farther than its birth. Only
        // close liquid rain breaks into spray at the first receiver.
        let dz = (frame.weather_view_proj * vec4f(vel, 0.0)).z;
        let elapsed = (clip.z - depth) / max(dz, 1e-7);
        let launch = 0.48 + 0.72 * p.misc.w;
        let duration = 2.0 * launch / 9.81;
        if (emitter.info.w != 2u || dz <= 0.0 || elapsed >= min(duration, age)) {
          o.clip = vec4f(2.0, 2.0, 2.0, 1.0);
          return o;
        }
        let angle = TAU * fract(p.misc.w * 47.0);
        let eject = vec3f(0.5 * cos(angle), launch, 0.5 * sin(angle));
        center += (eject - vel) * elapsed - vec3f(0.0, 4.905 * elapsed * elapsed, 0.0);
        vel = eject - vec3f(0.0, 9.81 * elapsed, 0.0);
        // A bead of aerated spray catches a broader highlight than the
        // incoming transparent streak, including at the top of its arc.
        size = max(size * 3.5, vec2f(0.008));
        splash = 1.0 - smoothstep(0.45, 1.0, elapsed / duration);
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
  size *= min(1.0, SCREEN_CAP * view_height / max(max(size.x, size.y), 1e-6));
  var offset: vec3<f32>;
  let v2 = vec2<f32>(dot(vel, right), dot(vel, up));
  let speed = length(v2);
  let align = particle_align();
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
  o.facing = vec2<f32>(dot(centered_offset, view.cam_right.xyz), dot(centered_offset, view.cam_up.xyz)) / max(diameter, 1e-6);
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
    let eye = toward_eye(center);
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
  o.local = c * profile_scale;
  o.shape_uv = vec2<f32>(c.x + 0.5, 0.5 - c.y);
  particle_effect(&o, t, p.misc.w);
  o.color = color_curve(t, p.misc.w) * emitter.color;
  if (emitter.info.w == 3u) {
    let range = distance(center, view.cam_pos.xyz);
    coverage *= smoothstep(7.0, 14.0, range) * (1.0 - smoothstep(65.0, 82.0, range));
  }
  o.color.a *= coverage * splash;
  let r = 0.5 * max(size.x, size.y);
  o.depth = vec4<f32>(dot(world - view.cam_pos.xyz, view.cam_forward.xyz), r, particle_fades(r));
  o.world = world;
  o.normal = -view.cam_forward.xyz;
  return o;
}

@vertex
fn vs(@builtin(vertex_index) vi: u32, p: ParticleIn) -> ParticleOut {
  return vs_billboard(vi, p, 1.0);
}

@vertex
fn vs_half(@builtin(vertex_index) vi: u32, p: ParticleIn) -> ParticleOut {
  return vs_billboard(vi, p, 2.0);
}

// The waterline across the lens (systems/water/underwater.rs; a part of the surface's module, after
// water_surface.wgsl).
//
// Where the camera's near plane crosses a body's surface, each pixel is above or under the water by where its point
// on the near plane lies against the surface there (after Crest's underwater curtain and meniscus, MIT):
// the frame was drawn with the air's fog (camera.rs), and here what lies under the surface is seen through the body's
// water as media.wgsl `water_path` sees it from an eye at the surface (its scattering and extinction colour by
// colour, the daylight falling off with depth), with a meniscus along the line between them, the thin, dark lens of
// water the surface draws up on a lens. It is drawn twice: once to take from each colour what the water takes of it,
// then to add the water's light. (One blend has one share for all three, and the reds of the bed came through it.)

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

// The samples of each local light: many and in one place, since no history averages what is drawn this late.
const LINE_LAMP_TAPS: u32 = 8u;

// The surface's height (world y) at frame point q as the vertices draw it: over the clipmap the rest point whose
// displaced point lies over q (found as og_env::ocean::Ocean::surface finds it, at the finest level's spacing) with
// og.WaterSurface's heights over it; over a mesh (a river, a lake's outline) as it lies at the eye (extent.rs lens).
// It is the tick's: the renderer's own relief stays off the lens (water_surface.wgsl off_lens).
fn waterline_height(q: vec2<f32>) -> f32 {
  if (water_is(FORM_RIVER) || water_is(FORM_LAKE_MESH)) {
    let lens = water.body.lens;
    return lens.x + dot(lens.yz, q - frame.view_pos.xz);
  }
  let cell = water.waves.levels[0].z;
  var rest = q;
  for (var i = 0; i < 6; i++) {
    rest = q - wave_vertex(rest, cell).d.xz;
  }
  let lift = surface_height(body_local(rest));
  return water.body.model[3].y + lift + wave_vertex(rest, cell).d.y;
}

// What the waterline finds at a pixel: the ray it is seen along and the water's level there; how much of the pixel
// is under the surface, and how much of it the meniscus.
struct LineAt {
  ray: FogRay,
  level: f32,
  under: f32,
  band: f32,
};

fn waterline_at(in: LineOut) -> LineAt {
  let n4 = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
  let near = n4.xyz / n4.w;
  let s = near.y - waterline_height(near.xz);
  // Its distance from the line in pixels (the height's change across a pixel).
  let px = s / max(fwidthFine(s), 1e-7);
  // What lies under it: seen through the water over its distance (the view depth along the view's ray of what lies
  // under the surfaces), lit as deep as it lies.
  let dir = pixel_ray(in.ndc);
  let depth = textureLoad(under_depth, under_texel(in.clip.xy * water.body.screen.zw), 0).r;
  let dist = min(depth / max(dot(dir, frame.view_forward.xyz), 1e-3), 1e5);
  return LineAt(
    FogRay(frame.view_pos.xyz, dir, dist), near.y - s, 1.0 - smoothstep(-0.5, 0.5, px),
    (1.0 - smoothstep(0.5 * MENISCUS, MENISCUS, abs(px))) * 0.85,
  );
}

fn waterline_path(ray: FogRay, level: f32) -> MediaPath {
  let b = water.body.scattering.rgb;
  let c = max(water.body.absorption.rgb + b, vec3<f32>(1e-5));
  return water_path(ray, level, b, c, 0.0, 0.0);
}

// What of the frame drawn so far still comes through, colour by colour: multiplied into it.
@fragment
fn fs_waterline_through(in: LineOut) -> @location(0) vec4<f32> {
  let at = waterline_at(in);
  let through = mix(vec3<f32>(1.0), waterline_path(at.ray, at.level).through, at.under);
  return vec4<f32>(through * (1.0 - at.band), 1.0);
}

// The light the water adds.
@fragment
fn fs_waterline(in: LineOut) -> @location(0) vec4<f32> {
  let at = waterline_at(in);
  let dir = at.ray.dir;
  let path = waterline_path(at.ray, at.level);
  var lamps = vec3<f32>(0.0);
  if (at.under > 0.0) {
    let eye = vec3<f32>(frame.view_pos.x, min(frame.view_pos.y, at.level), frame.view_pos.z);
    let wet = select(at.ray.d, min(at.ray.d, (at.level - eye.y) / max(dir.y, 1e-6)), dir.y > 0.0);
    lamps = water_lamps(every_light(), water_medium(), eye, dir, at.level, wet, 0.5, LINE_LAMP_TAPS, 0.5);
  }
  // The meniscus: a dark band along the line, the water's own colour seen edge on through the lens of it.
  let colour = waterline_path(FogRay(frame.view_pos.xyz, vec3<f32>(dir.x, 0.0, dir.z), 1e5), at.level).light;
  return vec4<f32>(exposed(mix((path.light + lamps) * at.under, colour * 0.25, at.band)), 0.0);
}

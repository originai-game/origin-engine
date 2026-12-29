// Authored aging, independent of OG_WEATHER and the current WeatherState.
// After lighting.wgsl and weather_rain.wgsl (the shared, frozen rain runs).
override OG_MATERIAL_WEAR: bool = true;

// What an opaque mesh's vertex alpha says runs down it from a ledge above.
// (A blended, cut or thinned surface's alpha is its coverage.)
fn material_ledge(alpha: f32) -> f32 {
  let solid = (u32(material.flags.w) & 4u) == 0u && material.emissive.w < 0.0 && material.uv[5].z <= 0.0;
  return select(0.0, clamp(1.0 - alpha, 0.0, 1.0), solid);
}

fn material_wear(s_in: Surface, uv: vec2<f32>, alpha: f32, geo: vec3<f32>, p_frame: vec3<f32>, footprint: f32) -> Surface {
  var s = s_in;
  if (!OG_MATERIAL_WEAR) { return s; }
  let dirt = material.grime.w;
  let height = material.variation.x;
  let scuffs = floor(material.variation.y * 0.5) / 64.0;
  let stains = material.variation.y - 128.0 * scuffs;
  if (max(max(dirt, stains), scuffs) <= 0.0) { return s; }
  ledge_run = material_ledge(alpha);
  let p = p_frame + frame.origin.xyz;
  if (style_toon()) {
    // A toon wall is painted: one wash of its dirt up from the ground, its
    // edge a slow wave, and none of the years' knocks and runs.
    let across = dot(p.xz, normalize(vec2<f32>(-geo.z, geo.x) + vec2<f32>(1e-5, 0.0)));
    let top = height * (0.32 + 0.2 * weather_noise(vec2<f32>(across * 0.55, 3.0)));
    let foot = 1.0 - smoothstep(0.75 * top, top, max(-uv.y, 0.0));
    let cover = 0.4 * dirt * foot * step(abs(geo.y), 0.5);
    s.albedo = mix(s.albedo, material.grime.rgb + 0.35 * s.albedo, cover);
    return s;
  }
  let wall = 1.0 - smoothstep(0.35, 0.75, abs(geo.y));
  // One house has stood wetter than the next.
  let aged = mix(0.6, 1.0, weather_noise(p.xz * 0.11 + 5.0));
  // Metric input, never the map's scaled, rotated or translated uv.
  let up = max(-uv.y, 0.0);
  if (max(dirt, scuffs) > 0.0 && up < height && wall > 0.0) {
    let across = dot(p.xz, normalize(vec2<f32>(-geo.z, geo.x) + vec2<f32>(1e-5, 0.0)));
    if (scuffs > 0.0) {
      // Knocks a hand or two wide, close together at the foot.
      let knocks = weather_fbm(vec2<f32>(across * 3.1 + 7.0, p.y * 4.3));
      let edge = mix(0.95, 0.42, sqrt(scuffs) * (1.0 - smoothstep(0.1, 0.9, up / height)));
      let soft = max(0.012, 2.0 * footprint);
      let bare = smoothstep(edge - soft, edge + soft, knocks) * wall;
      // Sand and lime under the paint, in the shade of the coat still whole
      // a centimetre above.
      let over = weather_fbm(vec2<f32>(across * 3.1 + 7.0, (p.y + 0.012) * 4.3));
      let lip = 1.0 - smoothstep(edge - soft, edge + soft, over);
      let grey = luma(s.albedo);
      let under = mix(vec3<f32>(grey), s.albedo, 0.2) * vec3<f32>(0.86, 0.78, 0.68) * (1.0 - 0.45 * lip);
      s.albedo = mix(s.albedo, under, bare);
      s.roughness = mix(s.roughness, max(s.roughness, 0.95), bare);
    }
    if (dirt > 0.0) {
      // Damp climbs unevenly: its edge is ragged, and never past the
      // authored height.
      let damp = weather_fbm(vec2<f32>(across * 1.3 + 31.0, p.y * 0.7));
      let top = height * clamp(0.1 + 1.5 * damp * aged, 0.3, 1.0);
      // Dirt thrown up from the ground thins out; damp ends at a line.
      let falloff = 1.0 - mix(smoothstep(0.0, top, up), smoothstep(0.7 * top, top, up), 0.4);
      let cover = dirt * falloff * wall * (0.65 + 0.35 * weather_noise(p.xz * 2.3));
      s.albedo = mix(s.albedo, material.grime.rgb, cover);
      s.metallic *= 1.0 - cover;
      s.roughness = mix(s.roughness, max(s.roughness, 0.9), cover);
      s.f0 = mix(s.f0, vec3<f32>(0.04), cover);
    }
  }
  if (stains > 0.0 && wall > 0.0) {
    // Years of sun and rain leave no wall one tone: broad patches, paler
    // where it dries first.
    let side = normalize(vec2<f32>(-geo.z, geo.x) + vec2<f32>(1e-5, 0.0));
    let patchy = weather_fbm(vec2<f32>(dot(p.xz, side) * 0.55 + 61.0, p.y * 0.8)) - 0.5;
    s.albedo *= 1.0 + 1.3 * stains * wall * patchy;
    let stain = weather_streaks(p, geo, 0.0, footprint) * min(stains * (1.0 + 2.5 * ledge_run), 1.0) * wall * aged;
    s.albedo *= 1.0 - stain;
  }
  return s;
}

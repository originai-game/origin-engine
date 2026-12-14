// The clouds' high sheet (clouds.rs `CirrusLayer`): where it lies and how
// deep it is (`cirrus_at`, which the sky draws and the shadow bake bakes),
// and how its ice crystals scatter the key (`cirrus_phase`, its halo). In
// the sky's module and the shadow bake's, after clouds_shape.wgsl.

// The high layer's optical depth at the field's point `xz` (metres): its two
// kinds mixed by the map's kinds field, each a weight of fibres (cirrus:
// streaks drawn out along the wind and hooked by the curl), a veil
// (cirrostratus: even, faintly banded) and ripples (cirrocumulus: grains in
// rows across the wind), placed by broad patches of its cover. The wind's
// heading is a whole-number turn of the field (CLOUD_HIGH + 2: a Gaussian
// integer, as the detail's lattices), so the sheet repeats with the field.
// `fine`: its finest fibres too (near, and at the quality that keeps them).
fn cirrus_at(xz: vec2<f32>, fine: bool) -> f32 {
  let high = frame.clouds[CLOUD_HIGH];
  if (high.x <= 0.0) { return 0.0; }
  let u = xz / cloud_period();
  let turn = frame.clouds[CLOUD_HIGH + 2u].xy;
  // Along the wind (x) and across it (y), some three turns to the period.
  let w = vec2<f32>(turn.x * u.x - turn.y * u.y, turn.y * u.x + turn.x * u.y);
  // Its kinds' patches read blurred, as its cover (below).
  let kinds = textureSampleLevel(cloud_map, cloud_sampler, u, 0, 5.0).b;
  let k = mix(frame.clouds[CLOUD_HIGH + 3u], frame.clouds[CLOUD_HIGH + 4u], cloud_share(kinds, high.w));
  // Where the sheet lies, its cover the share of the sky: broad patches
  // some ten kilometres round, read blurred. (The map's broad field read
  // sharp drew its curl's swirls in the sheet), spread back to an even
  // field (blurred, it gathered round its middle and a thin cover drew
  // nothing).
  let patches = clamp(0.5 + 2.2 * (textureSampleLevel(cloud_map, cloud_sampler, u + vec2<f32>(0.31, 0.57), 0, 5.0).r - 0.5), 0.0, 1.0);
  let lie = cloud_remap(patches, 1.0 - high.x, 1.0 - high.x + 0.35);
  if (lie <= 0.0) { return 0.0; }
  var shape = 0.0;
  // A dense cover of it is a veil more than fibres: the fibres give way to
  // a veil as the cover closes. (Strands laid over every patch of a dense
  // cover read in perspective as hatching to the horizon.)
  let veiled = smoothstep(0.45, 0.95, high.x);
  if (k.x > 0.0) {
    // Fibres: bundles of parallel strands along the wind, every field that
    // shapes them read stretched along it (whole multiples of `w`, so they
    // repeat with the field). The bundles are the map's great heaps drawn
    // out three to one along the wind: lenses some 2 to 4 km long, each of
    // its own size and strength, a few together where the cover's patches
    // are and none between them. In each the strands are some 300 m apart
    // and parallel, wandering across the wind a little, never as far as the
    // next strand, so no strand closes on itself, and swelling and thinning
    // over kilometres, a soft streak more than lines. (Masked by round heaps the strands were cut into arcs
    // and rings; by small blobs everywhere, into a sky of even dashes.)
    let lens = textureSampleLevel(cloud_map, cloud_sampler, vec2<f32>(w.x, w.y * 3.0) + vec2<f32>(0.13, 0.71), 1, 1.0).b;
    let wander = textureSampleLevel(cloud_map, cloud_sampler, vec2<f32>(w.x, w.y * 2.0), 0, 3.0).r;
    let swell = textureSampleLevel(cloud_noise, cloud_sampler, vec3<f32>(w.x, w.y * 2.0, 0.29), 3.0).r;
    let coarse = 0.5 + 0.5 * cos(2.0 * PI * (w.y * 22.0 + 0.3 * wander));
    var strands = mix(0.4, 1.0, coarse * coarse);
    if (fine) {
      let thin = 0.5 + 0.5 * cos(2.0 * PI * (w.y * 61.0 + 0.6 * wander));
      strands *= mix(0.55, 1.0, thin);
    }
    // The bundles gather in the cores of the cover's patches, so a sky of
    // them has a few clusters and wide clear gaps.
    let cluster = cloud_remap(patches, 1.0 - 0.6 * high.x, 1.0 - 0.6 * high.x + 0.2);
    let fibres = cluster * smoothstep(0.62, 0.95, lens) * strands * mix(0.35, 1.0, smoothstep(0.7, 0.3, swell));
    shape += k.x * mix(fibres, 0.45 * (0.75 + 0.5 * (cirrus_bands(w) - 0.5)) + 0.4 * fibres, veiled);
  }
  if (k.y > 0.0) {
    // A veil: even, with faint broad bands along the wind.
    shape += k.y * (0.75 + 0.5 * (cirrus_bands(w) - 0.5));
  }
  if (k.z > 0.0) {
    // Ripples: small grains in rows across the wind.
    let grains = textureSampleLevel(cloud_noise, cloud_sampler, vec3<f32>(w.x * 27.0, w.y * 17.0, 0.11), 0.0).b;
    let rows = 0.5 + 0.5 * cos(2.0 * PI * (w.x * 40.0) + 6.0 * grains);
    shape += k.z * smoothstep(0.45, 0.8, grains) * (0.4 + 0.6 * rows);
  }
  return high.y * lie * shape;
}

// A veil's faint broad bands along the wind at the sheet's point `w` (in
// its wind's turns, cirrus_at).
fn cirrus_bands(w: vec2<f32>) -> f32 {
  return textureSampleLevel(cloud_noise, cloud_sampler, vec3<f32>(w.x, w.y * 3.0, 0.53), 2.0).r;
}

// Ice crystals' phase function for the high sheet: a forward lobe and a
// little back light (a Henyey-Greenstein pair), and the halos hexagonal
// plates and columns draw round the key, 22° and faintly 46° off it, red on
// their inner edge (the refraction's dispersion), `halo` of them.
fn cirrus_phase(cos_t: f32, halo: f32) -> vec3<f32> {
  let ice = mix(hg_phase(cos_t, 0.75), hg_phase(cos_t, -0.2), 0.3);
  let theta = degrees(acos(clamp(cos_t, -1.0, 1.0)));
  let ring = vec3<f32>(
    exp(-pow((theta - 21.7) / 0.7, 2.0)),
    exp(-pow((theta - 22.0) / 0.8, 2.0)),
    exp(-pow((theta - 22.4) / 1.0, 2.0)),
  ) + 0.3 * exp(-pow((theta - 46.0) / 1.5, 2.0));
  // (Inside the ring the sky is darker: no light is refracted there.)
  let inside = 1.0 - 0.35 * smoothstep(22.5, 20.0, theta) * smoothstep(4.0, 12.0, theta);
  return vec3<f32>(ice) * mix(1.0, inside, halo) + halo * 0.35 * ring;
}

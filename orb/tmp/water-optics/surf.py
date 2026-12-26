import re
D='crates/og-render-data/shaders/'
def ed(p,*rs):
    s=open(p).read()
    for a,b in rs:
        assert s.count(a)==1,(p,s.count(a),a[:70]); s=s.replace(a,b)
    open(p,'w').write(s)
ed(D+'water_optics.wgsl',('''      let leaves = crest_way(crest, into * 1e-3, into);
      if (leaves > 0.0) { inside = min(inside, leaves); }
''','''      // Out by the crest's far side, where it falls away before the ray does.
      let falls = -0.5 * dot(into.xz, crest_bent(crest, into.xz));
      if (falls > 1e-5) { inside = min(inside, (dot(crest.slope, into.xz) - into.y) / falls); }
'''))
ed(D+'water_waves.wgsl',
 ('return WaveSum(a.s + b.s, a.cov + b.cov, a.j + b.j, a.h + b.h);','return WaveSum(a.s + b.s, a.cov + b.cov, a.j + b.j, a.h + b.h, a.bend + b.bend);'),
 ('a.j * w, a.h * w));','a.j * w, a.h * w, a.bend * w));'))
ed(D+'water_surface.wgsl',
 ('''    let o = water_optics(-v, l, 1e4);
    let body = o.scatter * sun_e * hg_water(dot(l, v)) + o.scatter_sky * sky_e;
''','''    let body = water_deep(vec3<f32>(-v.x, max(-v.y, 0.0), -v.z), l, sun_e, sky_e);
'''),
 ('''  let below = refracted_color(ruv, path, water_roughness(cov), pw.footprint);
  let o = water_optics(v, l, path);
  let deep_o = water_optics(v, l, 1e4);
  var body = water_body(o, below, v, l, sun_e, sky_e);
  let deep = water_body(deep_o, vec3<f32>(0.0), v, l, sun_e, sky_e);
  body += crest_light(ws.height, length(slope), n, v, l, sun_e);
''','''  let o = water_optics(px, p, v, l, path, ws.crest, frame.light_color.rgb, sun, sky_e);
  var body = refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.through + o.light;
  if (water.body.look.w > 0.0 && luma(o.blurred) > 0.002) {
    body += refracted_color(ruv, path, WATER_BLUR, pw.footprint) * o.blurred;
  } else {
    body += refracted_color(ruv, path, water_roughness(cov), pw.footprint) * o.blurred;
  }
  let deep = water_deep(water_bent(v), l, sun_e, sky_e) * WATER_LEAVING;
'''),
 ('''// The facets' roughness the slopes a pixel does not hold give''','''// The roughness of a surface that spreads what is seen through it as wide as light scattered nearly along its way in
// the water is spread (hg_water's forward lobe: half of it within 6 degrees, over a quarter of the facets' tilt).
const WATER_BLUR: f32 = 0.45;

// The facets' roughness the slopes a pixel does not hold give'''),
 ('''//    scatters back, by its medium; a backlit crest passing the sun;''','''//    scatters back, by its medium and through its crests;'''))
ed(D+'water_curtain.wgsl',('water.body.scattering.rgb * (1.0 - through) / ext * (sun_e * hg_water(dot(l, -v)) + around);','water_glow(water.body.scattering.rgb / ext, 1.0 - through, -dot(l, v), sun_e, around);'))
ed('crates/og-render/src/systems/water/pipelines.rs',('        wgsl!("water_optics.wgsl"),\n','        wgsl!("water_light.wgsl"),\n        wgsl!("water_optics.wgsl"),\n'))

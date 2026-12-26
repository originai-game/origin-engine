def ed(p,*rs):
    s=open(p).read()
    for a,b in rs:
        assert s.count(a)==1,(p,s.count(a),a[:70]); s=s.replace(a,b)
    open(p,'w').write(s)
F='crates/og-render/src/systems/'
ed('crates/og-render-data/shaders/fluid3d.wgsl',
 ('  s.albedo = mix(color, fluid.scattered.rgb, fluid.scattered.w);\n','  s.albedo = color * (1.0 - fluid.scattered.w);\n'),
 ('  var out = through + (lit.direct + lit.diffuse) * (1.0 - transmit);\n','''  var out = through + (lit.direct + lit.diffuse) * (1.0 - transmit);
  // Water's own scattering, as the curtain's over the lip (water_light.wgsl), half of the light around it the sky's.
  if (fluid.scattered.w > 0.5) {
    let up = vec3<f32>(0.0, 1.0, 0.0);
    let around = surface_irradiance(ShadeAt(p, up, up, v, in.pos.xy, false, false, false), up, gi_sample_at(p, up)) * 0.5;
    out += water_glow(fluid.scattered.rgb, 1.0 - transmit3, -dot(l, v), frame.light_color.rgb * shadow, around);
  }
'''),
 ('w: 1 where it is told (0: its colour)','w: 1 where it is told, of water (0: its colour, evenly)'))
ed(F+'fluids/fluid3d.rs',('&[shared, wgsl!("fluid3d.wgsl")]','&[shared, wgsl!("water_light.wgsl"), wgsl!("fluid3d.wgsl")]'))
ed(F+'water/fall/fluid.rs',('''/// The share of the light water scatters that it sends back
/// (water_optics.wgsl `WATER_BACKSCATTER`).
const BACKSCATTER: f32 = 2.0 * (0.8 * 0.0229 + 0.2 * 0.5);
''',''),('Some(BACKSCATTER * body.optics.scattering.max(Vec3::ZERO) / extinction)','Some(body.optics.scattering.max(Vec3::ZERO) / extinction)'))
ed('crates/og-render/src/fields/fluid.rs',('''    /// The share of the light the body takes that it scatters back, linear
    /// rgb (`None`: `color`, a fluid milky with what it carries). Clear
    /// water absorbs nearly all of it.
''','''    /// Of water, the share of the light it takes that it scatters, by
    /// water's phase function, linear rgb (`None`: `color`, evenly, a fluid
    /// milky with what it carries).
'''))
ed(F+'water/medium.rs',('''//! of every body (Beer–Lambert along the light's path, single scattering
//! of the sun and the sky; water_optics.wgsl), and of the view under its
''','''//! of every body (Beer–Lambert along the light's path, the sun's, the
//! sky's and the local lights' light scattered once and many times;
//! water_light.wgsl, water_optics.wgsl), and of the view under its
'''))

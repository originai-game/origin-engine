def ed(p,*rs):
    s=open(p).read()
    for a,b in rs:
        assert s.count(a)==1,(p,s.count(a),a[:80]); s=s.replace(a,b)
    open(p,'w').write(s)
D='crates/og-render-data/shaders/'
ed(D+'water_light.wgsl',
('''// every form of it is lit by, a sea or a river (water_optics.wgsl), a fall's curtain and the simulated fluid.
''','''// every form of it is lit by, a sea or a river (water_optics.wgsl), a fall's curtain and the simulated fluid, and the
// view under its surface (media.wgsl `water_path`).
'''),
('''// light that leaves is right to about 11%.
''','''// light that leaves is right to about 11%, and what an eye in it sees to about 25%; but where much is scattered and
// little absorbed (glacial melt), light comes down some metres of it spread wider than here, and towards the sun this
// is up to three times as bright.
'''),
('''// The share of a beam at cosine `out`''','''// The same inside a level body, for an eye `depth` metres under its surface whose view rises by `rise` a metre (down
// under 0) and runs `path` metres in it: the light scattered on to it, `once` less the phase function.
fn water_within(m: WaterLight, depth: f32, rise: f32, path: f32, down: f32) -> WaterReturn {
  let sinks = m.taken * (depth / down);
  let rate = m.taken * (1.0 - rise / down);
  let near = abs(rate * path) < vec3<f32>(1e-3);
  let safe = select(rate, vec3<f32>(1.0), near);
  let once = select((exp(-sinks) - exp(-sinks - safe * path)) / safe, exp(-sinks) * path, near);
  // Light scattered many times comes from all about, and falls with depth by its own rate.
  let falls = m.taken * m.held;
  let from_there = m.taken - falls * rise;
  let source = water_return(m, 1.0, down, 1e5).more * (m.taken + falls);
  let more = source * (exp(-falls * depth) - exp(-falls * depth - from_there * path)) / from_there;
  return WaterReturn(m.scattering * once, more);
}

// The same of the sky's light, per unit of its irradiance over π: its cone is a lobe about the vertical, and widens the
// phase function's by its own mean cosine.
fn water_sky_within(m: WaterLight, depth: f32, rise: f32, path: f32) -> vec3<f32> {
  let r = water_within(m, depth, rise, path, WATER_SKY_COS);
  let phase = mix(hg_phase(rise, 0.75), 0.25 / PI, 0.2);
  return (r.once * phase + r.more) * (PI * WATER_SKY_IN / WATER_SKY_COS);
}

// A direction in the air over a level surface, bent into the water (both towards what is seen or shines).
fn water_bent(d: vec3<f32>) -> vec3<f32> {
  return vec3<f32>(d.x / WATER_IOR, sqrt(1.0 - (1.0 - d.y * d.y) / (WATER_IOR * WATER_IOR)), d.z / WATER_IOR);
}

// The share of a beam at cosine `out`'''))
ed(D+'water_optics.wgsl',('''// A direction in the air over a level surface, bent into the water (both towards what is seen or shines).
fn water_bent(d: vec3<f32>) -> vec3<f32> {
  return vec3<f32>(d.x / WATER_IOR, sqrt(1.0 - (1.0 - d.y * d.y) / (WATER_IOR * WATER_IOR)), d.z / WATER_IOR);
}

''',''))
s=open(D+'media.wgsl').read()
a=s.index('fn underwater_daylight');b=s.index('fn global_depth')
s=s[:a]+'''// The share of the sun's light scattered once in the water that the water volume draws, as shafts.
fn underwater_shafts() -> f32 {
  return frame.fog_sun.w * smoothstep(0.0, 0.15, media_light_dir().y);
}

// The view in water whose surface lies at `level`, which scatters `b` and takes out `c` per metre (water_light.wgsl),
// less the share `shafts` of what it scatters of the sun's light once. The near-plane waterline and a submerged eye
// evaluate the same integral. What is seen through it is dimmed by the water over it too.
fn water_path(ray: FogRay, level: f32, b: vec3<f32>, c: vec3<f32>, shafts: f32) -> MediaPath {
  let m = water_light(c - b, b);
  let depth = max(level - ray.origin.y, 0.0);
  var d = ray.d;
  if (ray.dir.y > 0.0) { d = min(d, depth / max(ray.dir.y, 1e-20)); }
  var light = water_sky_within(m, depth, ray.dir.y, d) * (sky_irradiance(vec3<f32>(0.0, 1.0, 0.0)) * frame.params.x);
  let l = media_light_dir();
  if (l.y > 0.0) {
    let sun = water_bent(l);
    let r = water_within(m, depth, ray.dir.y, d, sun.y);
    light += (r.once * (hg_water(dot(ray.dir, sun)) * (1.0 - shafts)) + r.more) * water_entering(l.y, sun.y) * frame.light_color.rgb;
  }
  return MediaPath(light, exp(-c * d - m.taken * (max(depth - ray.dir.y * d, 0.0) / WATER_SKY_COS)));
}

'''+s[b:]
s=s.replace('max(frame.fog_sun.rgb, vec3<f32>(1e-5)), frame.fog_height.y, underwater_daylight(underwater_sun()));','max(frame.fog_sun.rgb, vec3<f32>(1e-5)), underwater_shafts());')
open(D+'media.wgsl','w').write(s)
ed(D+'water_waterline.wgsl',
('''// The daylight's diffuse attenuation over the water's extinction (systems/water/underwater.rs DIFFUSE_SHARE).
const WATER_DIFFUSE: f32 = 0.45;

''',''),
('`underwater_path`','`water_path`'),
('level, b, c, WATER_DIFFUSE, underwater_daylight(0.0));','level, b, c, 0.0);'),
('''  let colour = b / c * underwater_daylight(0.0);
''','''  let colour = water_path(FogRay(frame.view_pos.xyz, vec3<f32>(dir.x, 0.0, dir.z), 1e5), level, b, c, 0.0).light;
'''))
ed(D+'frame.wgsl',('`underwater_path`','`water_path`'))
s=open(D+'volumetric.wgsl').read()
a=s.index("// (media.wgsl `underwater_sun`), on a level");b=s.index("// times what the waves make of the sun at p (caustics")
s=s[:a]+'''// (media.wgsl `underwater_shafts`), scattered once on to the view ray as the water's path has it (`water_path`),
'''+s[b:]
s=s.replace('''the bed), the sun's shadow there, and a Henyey-Greenstein phase about the sun's refracted direction over an even
// one (water scatters forwards: brighter looking up the light). Summed''','''the bed) and the sun's shadow there (water scatters forwards: brighter looking up the light). The volume takes one
// extinction, frame.fog_distance.x, over the way to the eye; what each colour takes otherwise is made up here. Summed''')
a=s.index('  let up_light = -refract(');b=s.index('// The light scattered towards the eye at p (frag: its pixel; `most`')
s=s[:a]+'''  let sun = water_bent(l);
  let b = frame.fog_color.rgb;
  let m = water_light(max(frame.fog_sun.rgb - b, vec3<f32>(0.0)), b);
  let seen = max(frame.fog_distance.x, 1e-5);
  let arrives = exp(-m.taken * (depth / sun.y) + (seen - m.taken) * distance(p, frame.view_pos.xyz));
  let once = b / seen * arrives * (hg_water(dot(dir, sun)) * water_entering(l.y, sun.y) * underwater_shafts());
  return once * frame.light_color.rgb * (shadow * max(1.0 + water_focus(p, width), 0.0));
}

'''+s[b:]
open(D+'volumetric.wgsl','w').write(s)
ed('crates/og-render-data/src/shader_source.rs',('    wgsl!("media.wgsl"),\n','    wgsl!("water_light.wgsl"),\n    wgsl!("media.wgsl"),\n'),
('''/// the water do to a point's light (media.wgsl), the sky''','''/// the water do to a point's light (water_light.wgsl, media.wgsl), the sky'''))
ed('crates/og-render/src/systems/water/pipelines.rs',('        wgsl!("water_light.wgsl"),\n',''))
ed('crates/og-render/src/systems/fluids/fluid3d.rs',('&[shared, wgsl!("water_light.wgsl"), wgsl!("fluid3d.wgsl")]','&[shared, wgsl!("fluid3d.wgsl")]'))
U='crates/og-render/src/systems/water/underwater.rs'
s=open(U).read()
s=s.replace('''//! under it ([`Underwater`]): the body's medium, per colour, and how
//! daylight falls off in it (media.wgsl `underwater_*`).''','''//! under it ([`Underwater`]): the body's medium, per colour (media.wgsl
//! `water_path`).''')
s=s.replace('''/// The view under a body ([`Underwater::fog`], media.wgsl
/// `underwater_*`): the frame's fog becomes its water, lit by the daylight
/// that enters through its surface (the sun's and the sky's, as the shader
/// has them), which falls off with depth by the diffuse attenuation,
/// [`DIFFUSE_SHARE`] of the extinction, colour by colour.''','''/// The view under a body ([`Underwater::fog`], media.wgsl `water_path`):
/// the frame's fog becomes its water, lit by the daylight that enters
/// through its surface (the sun's and the sky's, as the shader has them).''')
s=s.replace('''    /// The share of the sun's light in the water that the water volume
    /// draws as shafts''','''    /// The share of the sun's light scattered once in the water that the
    /// water volume draws as shafts''')
s=s.replace('(media.wgsl `underwater_*`)','(media.wgsl `water_path`)')
s=s.replace('''fog_height x the surface's height
    /// and y the daylight's diffuse attenuation over the extinction,
''','''fog_height x the surface's height,
''')
s=s.replace('[self.surface, DIFFUSE_SHARE, 0.0, 0.0]','[self.surface, 0.0, 0.0, 0.0]')
s=s.replace('''caustics, so it takes the caustics' strength, up to [`SUN_SHARE`].''',"caustics, so it takes the caustics' strength.")
s=s.replace('SUN_SHARE * body.caustics.clamp(0.0, 1.0)','body.caustics.clamp(0.0, 1.0)')
i=s.index('/// The most of the sun\'s light in the water that is still in its beam');j=s.index('const SUN_SHARE: f32 = 0.6;')+len('const SUN_SHARE: f32 = 0.6;\n')
s=s[:i].rstrip()+'\n'+s[j:]
s=s.replace("and 5). Also how fast the caustics fade with depth.","and 5): how fast the caustics fade with depth.")
open(U,'w').write(s)

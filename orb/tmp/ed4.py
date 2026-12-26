exec(open('/tmp/ed1.py').read().split("R='crates/'")[0])
p='crates/og-render-data/shaders/weather_surface.wgsl'
s=open(p).read()
a=s.index("  for (var i = 0u; i < 16u; i++) {\n    let ends = frame.river_shores"); b=s.index("  return o;\n}\n",a)
s=s[:a]+'''  // The one nearest wets it alone: past a reach's ends its neighbour's water stands, higher or lower.
  var nearest = 1e12;
  var at = vec2<f32>(0.0);
  var row = 0u;
  for (var i = 0u; i < 16u; i++) {
    let ends = frame.river_shores[3u * i];
    let water = frame.river_shores[3u * i + 1u];
    if (water.z <= 0.0) { break; }
    let ab = ends.zw - ends.xy;
    let t = saturate(dot(p.xz - ends.xy, ab) / max(dot(ab, ab), 1e-12));
    let by = vec2<f32>(length(p.xz - (ends.xy + ab * t)), p.y - mix(water.x, water.y, t));
    if (dot(by, by) < nearest) { nearest = dot(by, by); at = by; row = 3u * i; }
  }
  let water = frame.river_shores[row + 1u];
  let wet = frame.river_shores[row + 2u];
  // The current slackens to the banks, and what it runs up with it.
  let slack = max(1.0 - (at.x * at.x) / (water.z * water.z), 0.0);
  let head = water.w * slack * slack;
  let film = wet.y + head;
  let damp = wet.x + 2.0 * head;
  if (at.y < -(wet.z + damp)) { return o; }
  // The bank's wet thins out from the water's edge to its reach, and up from the water to the driest it draws it.
  let near = held * (1.0 - smoothstep(0.5 * SHORE_BANK, SHORE_BANK, at.x - water.z));
  o.x = max(o.x, SHORE_SOAK * near * (1.0 - smoothstep(0.15 * damp, damp, at.y + uneven * damp)));
  o.y = max(o.y, near * (1.0 - smoothstep(0.0, film, at.y + uneven * film)));
'''+s[b:]
open(p,'w').write(s)

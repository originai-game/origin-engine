f='/tmp/wl/crates/og-render-data/shaders/water_foam.wgsl'
s=open(f).read()
a=s.index("  // How far a pixel spans the clumps (some half"); b=s.index("  // The clumps' relief, drawn out along the drift")
s=s[:a]+"""  // How far a pixel spans the clumps (some half a metre across) and the net's holes (some decimetres): past them, the
  // share of the water they cover.
  let spans_mass = smoothstep(0.08, 0.5, footprint);
  let spans_net = smoothstep(0.05, 0.25, footprint);

"""+s[b:]
a=s.index("  // What opens foam as its bubbles burst, the clumps as they age"); b=s.index("  let thickness = clamp((thick + skin * 0.08)")
e=s.index("  let wet = clamp(max((1.0 - thickness)"); e=s.index("}\n",e)
new="""  var bump = slope * (FOAM_RELIEF / tiles.x) * (1.0 - spans_mass);
  var hollow = 0.0;
  // White water laid moments ago churns: domes boil up under the clumps and heap the bubbles on their crowns.
  let churn = smoothstep(0.3, 0.8, cover) * smoothstep(0.15, 0.6, fresh) * (1.0 - smoothstep(0.3, 1.2, footprint));
  if (!river && churn > 0.01) {
    let b = foam_boil(p, footprint);
    relief = mix(relief, b.x, 0.6 * churn);
    bump += b.yz * (FOAM_BOIL_HEIGHT * churn);
    hollow = churn * (1.0 - smoothstep(0.3, 0.8, b.x));
  }

  // The net's holes: x how late they open at a place, y the low noise that thins the film in patches. A tile some
  // decimetres' holes repeat over, and past the pixels that hold them the clumps' tile, the same holes wider. Seen from
  // close the tile is its own detail: small holes fray the edges, and the foam is the bubbles packed in it, their rims
  // whiter than their tops.
  let film = clamp(lace - 0.8 * cover, 0.0, 1.0);
  var holed = vec2<f32>(0.5);
  var packed = 1.0;
  if (spans_net < 1.0) {
    let wide = smoothstep(0.02, 0.07, footprint);
    if (wide < 1.0) {
      let at = p / tiles.y + water.foam.micro.zw;
      let t = foam_taps(layer + 1u, at, tiles.y, flow, shares, footprint);
      holed = (t.still * holds.x + t.a * holds.y + t.b * holds.z).rb;
      let near = 1.0 - smoothstep(0.0015, 0.006, footprint);
      if (near > 0.0) {
        let turned = FOAM_FINE * flow / FOAM_FINER;
        let d = foam_taps(layer + 1u, FOAM_FINE * at, tiles.y / FOAM_FINER, turned, shares, footprint);
        let fine = d.still * holds.x + d.a * holds.y + d.b * holds.z;
        holed.x += 0.2 * near * (fine.r - 0.5);
        packed += near * (0.35 * fine.g - 0.45 * fine.a);
      }
    }
    if (wide > 0.0) {
      let t = foam_taps(layer + 1u, p / tiles.x + water.foam.micro.xy, tiles.x, flow, shares, footprint);
      holed = mix(holed, (t.still * holds.x + t.a * holds.y + t.b * holds.z).rb, wide);
    }
  }

  // The share of the water the bubbles hold here: heaped whole on the clumps' crowns while they are fresh and ever less
  // of it down their sides, then the film they leave, thinner here than there and gathered along the windrows' streaks.
  let heap = cover * (1.0 + 0.4 * fresh) * mix(0.25 + 1.5 * relief, 1.0, spans_mass);
  let left = clamp(FOAM_LACE_COVER * film * (0.35 + 1.3 * holed.y), 0.0, 1.0) * mix(1.0, 1.6 * smoothstep(0.35, 0.75, relief), drawn);
  let share = 1.0 - (1.0 - min(heap, 1.0)) * (1.0 - min(left, 1.0));

  // They stand where the holes have not opened yet: no gap in a heap, round holes where it thins, a net of ever finer
  // strands past that and shards at the last, so foam never ends at an outline. A strand is thick along its middle.
  let stands = holed.x - (1.0 - share);
  let edge = 0.06 + 3.0 * footprint;
  let deep = smoothstep(0.0, 0.75, stands + 0.7 * max(heap - 0.8, 0.0));
  var opacity = mix(smoothstep(-edge, edge, stands) * mix(0.6, 1.0, deep), 0.8 * share, spans_net);
  // The film is fainter than the heap, the less of it is left.
  opacity *= mix(FOAM_LACE_OPACITY * mix(0.2, 1.0, smoothstep(0.0, 0.6, film)), 1.0, min(heap / max(share, 1e-3), 1.0));
  opacity *= mix(1.0, bubbles, 0.5 * (1.0 - fresh) * (1.0 - spans_mass)) * mix(min(packed, 1.0), 1.0, fresh);
  let body = mix(mix(0.3, 1.0, deep), 0.65 * share, spans_net);
  let thickness = clamp(body * (0.3 + 0.7 * min(heap, 1.0)) * (0.45 + 0.55 * fresh), 0.0, 1.0);
  let wet = clamp(max((1.0 - thickness) * smoothstep(0.5, 4.0, s.age), 0.6 * hollow), 0.0, 1.0);
  return FoamLook(clamp(opacity, 0.0, 1.0), thickness, wet, bump * thickness);
"""
s=s[:a]+new+s[e:]
def r(a,b):
    global s
    assert s.count(a)==1,a[:60]; s=s.replace(a,b)
a=s.index("// The foam's look is a micro-structure laid over"); b=s.index("// White water laid moments ago (a plunge pool")
s=s[:a]+"""// The foam's look is a micro-structure laid over the world and carried with the foam (two tiles of water_foam's last
// layers, water_foam_micro.wgsl). The clumps' relief says how much of the foam's cover a place bears, drawn out along
// its drift as the foam ages and the windrows gather it; the net's holes say where it stands: a heap has none, and as it
// thins, down a clump's side as through its age, round holes open, widen and meet, until strands and then shards are left.
"""+s[b:]
r("settles into the clumps, which open into drifting patches.","settles into the clumps, which open into drifting nets.")
open(f,'w').write(s)

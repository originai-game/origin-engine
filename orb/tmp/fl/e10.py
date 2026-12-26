W='/tmp/wl/crates/'
def sub(path, pairs):
    s=open(path).read()
    for a,b in pairs:
        assert s.count(a)==1,(path,s.count(a),a)
        s=s.replace(a,b)
    open(path,'w').write(s)
sub(W+'og-render/src/systems/water/shore.rs',[
("""        at.map_or((0.0, 0.0), |sp| (sp.slope, sp.slope * sp.distance))
""","""        at.map_or((0.0, 0.0), |sp| {
            // As Ocean::shoaling: lower where two shores meet and at the
            // seabed's edge, and fading seaward.
            let here = height * sp.coherence * sp.inside;
            let whole = trains.run_up(height, sp.slope).max(1e-6);
            let fade = 1.0 - smoothstep(0.0, here.max(1e-6), sp.slope * sp.distance);
            (sp.slope, trains.run_up(here, sp.slope) / whole * fade)
        })
"""),
("""        let rise = 1.0 - smoothstep(0.0, height.max(1e-6), beach[k].1);
        rises[k >> 5][(k >> 3) & 3] |= ((rise * 15.0)""","""        rises[k >> 5][(k >> 3) & 3] |= ((beach[k].1 * 15.0)"""),
("much of the swash rises there (its fade seaward at their mean group); the","much of the swash rises there at their mean group; the"),
])
sub(W+'og-render-data/shaders/water_waves.wgsl',[
("""// (the seabed, from the module that includes this), after water_swash.wgsl, so the compute passes that need the waves include it too.
""","""// (the seabed, from the module that includes this), after water_swash.wgsl, so the compute passes that need the waves
// include it too.
""")])
s=open(W+'og-render-data/shaders/frame.wgsl').read()
a="(64x64 4-bit texels: 1 on the beach, fading seaward)."
assert s.count(a)==1
open(W+'og-render-data/shaders/frame.wgsl','w').write(s.replace(a,"(64x64 4-bit texels: 1 on the beach, fading seaward\n  // and where two shores meet)."))
b=open('/tmp/fl/b132.sh').read()
assert '--test shaders' in b
open('/tmp/fl/b132.sh','w').write(b.replace('--test shaders','--test tests shaders'))

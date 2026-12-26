p='/home/user/workspace/repo/crates/og-render-data/shaders/visual_fluid.wgsl'
s=open(p).read()
o1='''            // Rayleigh–Plateau fastest mode, in seconds. Axial extension
            // thins the neck at constant volume and accelerates growth.
'''
n1='''            // The fastest mode's growth, in seconds: Rayleigh–Plateau, and
            // the air's pressure on the waves of a jet moving through it
            // (Weber 1931, its air term by the 0.175 Sterling & Sleicher,
            // J. Fluid Mech. 68, 1975, measured), fitted over the gas Weber
            // number to 16. Axial extension thins the neck at constant
            // volume and accelerates growth.
'''
o2="            p.C[0].w = min(12.0, p.C[0].w + exposed * dt * 0.343 * sqrt(CAPILLARY / (radius * radius * radius)));\n"
n2='''            let gas = min(AIR_TO_WATER * dot(v, v) * per_ms * per_ms * radius / CAPILLARY, 16.0);
            let growth = 0.354 * exp(0.1 * gas) * sqrt(CAPILLARY / (radius * radius * radius));
            p.C[0].w = min(12.0, p.C[0].w + exposed * dt * growth);
'''
for o,n in((o1,n1),(o2,n2)):
    assert s.count(o)==1; s=s.replace(o,n)
open(p,'w').write(s)

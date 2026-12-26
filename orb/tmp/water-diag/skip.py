import re
R='crates/og-render/src/'
def sub(p,a,b):
    s=open(R+p).read(); assert s.count(a)==1,(p,a,s.count(a)); open(R+p,'w').write(s.replace(a,b))
sub('lib.rs','mod fields;\n','pub(crate) fn scratch_skip(k: &str) -> bool { std::env::var("OG_SKIP").is_ok_and(|v| v.split(\',\').any(|x| x == k)) }\npub(crate) fn scratch_edit(s: String, k: &str, a: &str, b: &str) -> String { if !scratch_skip(k) { return s; } assert!(s.contains(a), "SCRATCH {k}"); s.replace(a, b) }\nmod fields;\n')
sub('systems/fluids/visual_fluid.rs','    format!("{COLLIDERS}\\n{WGSL}")\n','''    let s = format!("{COLLIDERS}\\n{WGSL}");
    let s = crate::scratch_edit(s, "secondary", "let area = select(2.0 * PI * reach * reach, 0.012 * mist * word(WHITE), fine);", "let area = 0.0 * mist;");
    let s = crate::scratch_edit(s, "mist", "let area = select(2.0 * PI * reach * reach, 0.012 * mist * word(WHITE), fine);", "let area = select(2.0 * PI * reach * reach, 0.0 * mist, fine);");
    s
''')
p='systems/water/pipelines.rs'
s=open(R+p).read(); a='''        wgsl!("water_waterline.wgsl"),
    ]
    .concat()
'''; assert s.count(a)==1
s=s.replace(a,'''        wgsl!("water_waterline.wgsl"),
    ]
    .concat();
    crate::scratch_edit(s, "foam", "foam_s.cover *= amount;", "foam_s.cover *= 0.0 * amount; foam_s.lace *= 0.0;")
''').replace('fn surface_parts() -> String {\n    [','fn surface_parts() -> String {\n    let s = [',1)
open(R+p,'w').write(s)
sub('systems/water/draw.rs','''            let Some(pipeline) = pipeline else {
                continue;
            };''','''            let Some(pipeline) = pipeline else {
                continue;
            };
            if crate::scratch_skip("ribbon") { continue; }''')
sub('systems/water/draw.rs','if !self.falls_frame.draws.is_empty()\n            && let','if !self.falls_frame.draws.is_empty()\n            && !crate::scratch_skip("curtain")\n            && let')
sub('systems/fluids/fluid3d.rs','        pass.set_pipeline(composite);','        if crate::scratch_skip("fluid") { return 0; }\n        pass.set_pipeline(composite);')

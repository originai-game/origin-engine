import sys
R=sys.argv[1]
def sub(p,prs):
    p=R+'/'+p; s=open(p).read()
    for a,b,*n in prs:
        n=n[0] if n else 1
        assert s.count(a)==n,(p,a,s.count(a)); s=s.replace(a,b)
    open(p,'w').write(s)
sub('crates/og-render/src/systems/fluids/fluid3d.rs',[
 ('                label: Some("fluid 3d depth"),\n                color','                label: Some("fluid-3d: depth"),\n                color'),
 ('                label: Some("fluid 3d thickness"),\n                color','                label: Some("fluid-3d: thickness"),\n                color'),
 ('                label: Some("fluid 3d white"),\n                color','                label: Some("fluid-3d: white"),\n                color'),
 ('                label: Some("fluid 3d white front"),\n                color','                label: Some("fluid-3d: front"),\n                color'),
 ('        for (target, group) in [\n            (views.blur, x_depth),','        for (k, (target, group)) in [\n            (views.blur, x_depth),'),
 ('            (views.smooth, square_blur),\n        ] {','            (views.smooth, square_blur),\n        ].into_iter().enumerate() {'),
 ('                "fluid 3d smoothing",','                if k < 4 { "fluid-3d: smooth line" } else { "fluid-3d: smooth square" },'),
 ('        pass.set_pipeline(composite);','        let draws = std::env::var("FL_DRAWS").unwrap_or_default();\n        if draws == "none" { return 0; }\n        pass.set_pipeline(composite);'),
 ('        pass.set_pipeline(veil);\n','        if draws == "surface" { return 1; }\n        pass.set_pipeline(veil);\n'),
 ('                label: Some("fluid 3d within"),\n                color','                label: Some("fluid-3d: within"),\n                color'),
 ('    crate::assemble(\n        &[shared, wgsl!("fluid3d.wgsl")],\n        &[crate::Capability::ScreenAo],\n    )','''    let source = match std::env::var("FL_PACK").unwrap_or_default().as_str() {
        "mark" => include_str!("f-mark.wgsl"),
        "base" => include_str!("f-base.wgsl"),
        "step1" => include_str!("f-step1.wgsl"),
        "full" => include_str!("f-full.wgsl"),
        _ => wgsl!("fluid3d.wgsl"),
    };
    crate::assemble(&[shared, source], &[crate::Capability::ScreenAo])'''),
])
sub('crates/og-render/src/renderer/render/pass_main.rs',[('"main (fluid)"','"main: fluid"')])

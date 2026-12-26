import sys
p=sys.argv[1]+'/crates/og-gpu/src/lib.rs'; s=open(p).read()
a="    if let wgpu::ShaderSource::Wgsl(wgsl) = desc.source {\n        desc.source = wgpu::ShaderSource::Wgsl(maybe_compat_wgsl(device, wgsl));"
assert s.count(a)==1
s=s.replace(a,'''    if let wgpu::ShaderSource::Wgsl(wgsl) = desc.source {
        let wgsl = match std::env::var("OG_SUB") {
            Ok(path) => {
                let text = std::fs::read_to_string(path).expect("OG_SUB");
                let mut out = wgsl.into_owned();
                for pair in text.split("\\n====\\n") {
                    if let Some((from, to)) = pair.split_once("\\n=>\\n") {
                        out = out.replace(from, to.trim_end_matches('\\n'));
                    }
                }
                std::borrow::Cow::Owned(out)
            }
            _ => wgsl,
        };
        desc.source = wgpu::ShaderSource::Wgsl(maybe_compat_wgsl(device, wgsl));''')
open(p,'w').write(s)

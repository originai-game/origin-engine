import sys
p=sys.argv[1]+'/crates/og-render/src/systems/water/pipelines.rs'; s=open(p).read()
a="    .concat()\n}\n"; assert s.count(a)==1
s=s.replace(a,'''    .concat()
    .replacen(DIAG_AT, &diag(), 1)
}

const DIAG_AT: &str = "  return WaterShade(apply_fog(color, p), held * vec2<f32>(a * FOAM_REACTIVE, luma(exposed(lit_spec))));";

fn diag() -> String {
    assert!(wgsl!("water_surface.wgsl").contains(DIAG_AT));
    let show = match std::env::var("WDIAG").unwrap_or_default().as_str() {
        "mark" => "vec3f(1.0, 0.0, 1.0)",
        "depth" => "vec3f(depth_under, path, fresnel)",
        "slope" => "vec3f(0.5 + 2.0 * slope, 0.5)",
        "cov" => "vec3f(cov.x, cov.y, abs(cov.z)) * 20.0",
        "flow" => "vec3f(10.0 * length(flow), length(flow), pw.white)",
        "film" => "vec3f(foam_look(in.rest, flow, true, pw.footprint, FoamSample(0.45, 3.0, 0.8, 0.0)).opacity)",
        "flat" => "vec3f(select(0.0, 1.0, foam_look(in.clip.xy * 0.0531, vec2<f32>(1.0, 0.3), true, array<f32, 4>(0.004, 0.03, 0.08, 0.15)[(u32(in.clip.x) / 8u) % 4u], FoamSample(0.45, 3.0, 0.8, 0.0)).opacity > fract(52.9829189 * fract(dot(floor(in.clip.xy), vec2<f32>(0.06711056, 0.00583715))))))",
        "foam" => "vec3f(a, foam_s.cover, foam_s.lace)",
        "body" => "body * frame.view_pos.w * 0.0 + body",
        "reflected" => "reflected * fresnel",
        "spec" => "spec",
        "through" => "o.through",
        "light" => "o.light",
        _ => return DIAG_AT.to_string(),
    };
    let lit = matches!(std::env::var("WDIAG").as_deref(), Ok("body" | "reflected" | "spec" | "light"));
    let show = if lit { show.to_string() } else { format!("unexposed({show})") };
    format!("  return WaterShade({show}, vec2<f32>(0.0));")
}
''')
open(p,'w').write(s)

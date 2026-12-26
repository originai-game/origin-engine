exec(open('/tmp/ed_a.py').read().split("V='")[0])
V='crates/og-render-data/shaders/visual_fluid.wgsl'
ed(V,[
("""// A particle's `position.w` on the step the emitter made it: alive, and with no foam yet.
const NEWBORN: f32 = 0.5;
""","""// A particle's `position.w` on the step the emitter made it: alive, and what is over this is the air it brought.
const NEWBORN: f32 = 0.5;
// The air in white water running off a lip, by volume (water_curtain.wgsl).
const BRINK_AIR: f32 = 0.08;
"""),
("""        particles[i].position = vec4<f32>(in_grid(to_cells(leaves) + run), NEWBORN);
""","""        // It leaves as white as the river breaks at the speed and depth it
        // has over the lip, in streaks along the flow.
        let white = river_white(own.xz / word(METRE_SPEED), word(LIP_BRINK) * depth, 0.0);
        let streak = saturate(0.4 + 1.2 * grad_noise2(vec2f(lane_m * 13.0, seconds * 1.5), s ^ 77u));
        particles[i].position = vec4<f32>(in_grid(to_cells(leaves) + run), NEWBORN + BRINK_AIR * white * streak);
"""),
("    if born { foam = 0.0; }\n","    if born { foam = max(abs(p.position.w) - NEWBORN, 0.0); }\n"),
])
ed('crates/og-render/src/systems/fluids/visual_fluid.rs',[
("""pub(crate) const WGSL: &str = wgsl_library!("visual_fluid.wgsl");""","""pub(crate) const WGSL: &str = wgsl_library!("water_white.wgsl", "visual_fluid.wgsl");"""),
])

exec(open('/tmp/ed_a.py').read().split("V='")[0])
V='crates/og-render-data/shaders/visual_fluid.wgsl'
ed(V,[
("""    let foam = max(pinch, clamp(abs(p.position.w) - 1.0, 0.0, 1.0));
""","""    let air = clamp(abs(p.position.w) - 1.0, 0.0, 1.0);
    let foam = max(pinch, air);
"""),
("""    let clump = disc * (1.0 - exp(-area / disc));
    instances[out + 2u] = vec4f(select(0.0, foam, p.position.w != 0.0), mix(word(WHITE), clump, pinch), reach""","""    let clump = disc * (1.0 - exp(-area / disc));
    // What the air has torn is fine drops, what the thread has pinched off
    // is of the thread's size, however far along either is.
    let torn = mix(clump, word(WHITE), air / max(foam, 1e-6));
    instances[out + 2u] = vec4f(select(0.0, foam, p.position.w != 0.0), torn, reach"""),
("""        let streak = saturate(0.4 + 1.2 * grad_noise2(vec2f(lane_m * 13.0, seconds * 1.5), s ^ 77u));
""","""        let streak = saturate(2.5 * grad_noise2(vec2f(lane_m * 6.0, seconds * 1.5), s ^ 77u));
"""),
])

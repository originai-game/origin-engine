exec(open('/tmp/water-diag/variants.py').read().split("R=[")[0]+'''R=[
 (1,"mix(gi_eval(gi, r) * o.left, o.sky, water_open_sky(r, gi))","o.sky"),
 (2,"let foam_c = foam_light(f, n, l, sun_e, sky_e);","let foam_c = foam_light(f, n, l, sun_e, sky_e); if (true) { return WaterShade(unexposed(vec3<f32>(water_open_sky(r, gi), 0.0, textureLoad(ssr_tex, vec2<i32>(in.clip.xy)).a)), vec2<f32>(0.0)); }"),
]
'''+open('/tmp/water-diag/variants.py').read().split("]\n",1)[1])

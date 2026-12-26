import re
def ed(p,f):
    s=open(p).read(); n=f(s); assert n!=s,p; open(p,'w').write(n)
one=lambda a,b:(lambda s:(s.replace(a,b,1) if a in s else (_ for _ in ()).throw(AssertionError(a))))
ed('crates/og-render/src/systems/water/fields.rs',one("                mesh.refresh(queue, c);",'                let t0 = std::time::Instant::now(); mesh.refresh(queue, c); eprintln!("RIVER {:.4}", t0.elapsed().as_secs_f64() * 1e3);'))
ed('crates/og-runtime/src/bind/water.rs',lambda s:re.sub(r'\n( *)Arc::make_mut\(course\)\.advance\(dt\);',r'\n\1let t0 = std::time::Instant::now(); Arc::make_mut(course).advance(dt); eprintln!("SOLVE {:.4}", t0.elapsed().as_secs_f64() * 1e3);',s))
ed('crates/og-runtime/src/present/atmosphere/fluid.rs',lambda s:re.sub(r'\.extend\(og_render::fall_fluids\(body, gravity\)\);',r'.extend({ let t0 = std::time::Instant::now(); let f = og_render::fall_fluids(body, gravity); eprintln!("FALLS {:.4}", t0.elapsed().as_secs_f64() * 1e3); f });',s))
ed('crates/og-render/src/renderer/render/frame_uniform.rs',one("river_shores: water::river_shores(scene_water, scene.frame.camera.position),",'river_shores: { let t0 = std::time::Instant::now(); let f = water::river_shores(scene_water, scene.frame.camera.position); eprintln!("SHORE {:.4}", t0.elapsed().as_secs_f64() * 1e3); f },'))
def clear(s):
    s=one("    let clear = Arc::new(build(&inputs));",'    let t0 = std::time::Instant::now(); let clear = Arc::new(build(&inputs)); eprintln!("CLEAR {:.4}", t0.elapsed().as_secs_f64() * 1e3);')(s)
    s=one("a.same_course(b)","(if old() { a == b } else { a.same_course(b) })")(s)
    s=one("course.course_level(at)","if old() { course.at(at).map(|p| p.level) } else { course.course_level(at) }")(s)
    return s+'\nfn old() -> bool { static O: std::sync::OnceLock<bool> = std::sync::OnceLock::new(); *O.get_or_init(|| std::env::var("COVER_OLD").is_ok()) }\n'
ed('crates/og-render/src/systems/cover/clear.rs',clear)

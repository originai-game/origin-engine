f='crates/og-render/src/fields/scene_colliders/hits.rs'
s=open(f).read()
def r(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a); s=s.replace(a,b)
r("/// The slab every ground is: 6 m square,","/// The slab every ground is: 16 m square,")
r("const HALF: f32 = 3.0;","const HALF: f32 = 8.0;")
r("(0..36)","(0..256)")
s=s.replace("(k % 6) as f32 - 2.5","(k % 16) as f32 - 7.5").replace("(k / 6) as f32 - 2.5","(k / 16) as f32 - 7.5")
s=s.replace("block(24, thick)","block(48, thick)").replace("block(24, thin)","block(48, thin)")
# only what is under the slab itself went through it: what ran off its edge did not
i=s.index("    let deep = "); j=s.index("    (\n",i)
s=s[:i]+"""    let deep = points
        .iter()
        .map(|p| inv.transform_point3(*p - Vec3::Y * rise))
        .filter(|p| p.x.abs() < HALF - 1.0 && p.z.abs() < HALF - 1.0)
        .map(|p| -p.y);
"""+s[j:]
# which grounds, how many substeps, and where a first tick stops
r("    for (name, ground) in grounds() {\n        println!","    let ground_on = std::env::var(\"GROUND\").unwrap_or_default();\n    for (name, ground) in grounds() {\n        if !ground_on.is_empty() && ground_on != name {\n            continue;\n        }\n        println!")
r("            queue.submit([enc.finish()]);\n        }\n        let rows = self.read(&output);\n        rows.chunks(4)\n            .map(|c| Vec3::new(c[0][0]","            if tick < 3 {\n                println!(\"  encoded {tick} at {:.1} s\", began.elapsed().as_secs_f32());\n            }\n            queue.submit([enc.finish()]);\n        }\n        let rows = self.read(&output);\n        rows.chunks(4)\n            .map(|c| Vec3::new(c[0][0]")
r("[(1.0, 16, 0.02), (3.0, 16, 0.02), (4.0, 4, 0.01)]","[(1.0, 1, 0.02), (1.0, 4, 0.02), (1.0, 16, 0.02), (3.0, 16, 0.02), (4.0, 4, 0.01)]")
k=s.index('"cloth",\n'); k=s.rindex("            say(",0,k)
s=s[:k]+'            println!("  drop {drop} x{sub}");\n'+s[k:]
open(f,'w').write(s)
f='crates/og-render-data/shaders/debris.wgsl'
s=open(f).read()
r("  // Wake sleeping bodies if their supporting collider was removed or moved.","  // Wake a sleeping body its ground has left, or has risen into.")
r("""      if (push_out(p, 0.0, list).hit) {
        supported = true;
        break;
      }
""","""      let under = push_out(p, 0.0, list);
      if (under.hit) {
        supported = dot(under.p - p, under.n) < 0.022;
        if (!supported) { break; }
      }
""")
open(f,'w').write(s)

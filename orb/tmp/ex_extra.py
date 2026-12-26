p='/home/user/workspace/repo/crates/og-env/examples/scratch_dump.rs'
s=open(p).read()
s=s.replace("fn along(st","fn _x(){}\nfn along(st",1)
i=s.index("}\nfn _x")
s=s[:i]+'''    for i in (9..n).step_by(4) {
        let w = r.on_reach(st[i].at.xz(), i..i + 1);
        let side = |k: f32| { let t = (st[i + 1].at - st[i].at).xz().normalize().perp() * k * st[i].width * 0.5; r.on_reach(st[i].at.xz() + t, lip + 1..n).map_or("-".into(), |w| if w.dry.is_some() { format!("dry{:+.2}", w.dry.unwrap()) } else { format!("{:+.3}/{:.2}", w.level, w.depth) }) };
        eprintln!("CENTRE {i} z {:.1} course {:+.3} solved {:?} across {} {} {} {} {} {}", st[i].at.z, st[i].at.y, w.map(|w| (w.level, w.dry)), side(-0.97), side(-0.8), side(-0.4), side(0.4), side(0.8), side(0.97));
    }
'''+s[i:]
open(p,'w').write(s)

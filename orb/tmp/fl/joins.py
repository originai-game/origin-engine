p='/home/user/workspace/repo/crates/og-runtime/src/bind/terrain_water.rs'; s=open(p).read()
a="        .unwrap_or_default();\n    let lakes = water\n"
assert s.count(a)==1
s=s.replace(a,'''        .unwrap_or_default();
    if std::env::var_os("JOINS").is_some() {
        let rivers: &Vec<(Arc<River>, f32)> = &rivers;
        let mut ran: Vec<River> = rivers.iter().map(|(r, _)| (**r).clone()).collect();
        let mut worst = std::time::Duration::ZERO;
        for tick in 0..3600 {
            let t = std::time::Instant::now();
            let ends: Vec<Option<f32>> = ran.iter().enumerate().map(|(i, r)| ran.iter().enumerate().filter(|(j, _)| *j != i).find_map(|(_, o)| r.joins(o))).collect();
            worst = worst.max(t.elapsed());
            if tick % 600 == 0 { eprintln!("JOIN ends {ends:?} {worst:?}"); }
            for (r, end) in ran.iter_mut().zip(ends) { if let Some(l) = end { r.end_at(l); } r.advance(1.0 / 60.0); }
        }
        for (i, r) in ran.iter().enumerate() {
            eprintln!("RIVER {i} length {:.0} points {} falls {} width {:.1}..{:.1}", r.length(), r.points().len(), r.falls().len(), r.widths()[0], r.widths()[r.widths().len() - 1]);
            let end = r.points()[r.points().len() - 1];
            let start = r.points().iter().rposition(|p| p.distance(end) > 12.0).unwrap_or(0);
            for (j, main) in ran.iter().enumerate() {
                if i == j { continue }
                let Some(level) = main.course_level(end.xz()) else { continue };
                let mut said = String::new();
                for p in &r.points()[start..] {
                    let (Some(t), Some(m)) = (r.on_reach(p.xz(), r.points().len().saturating_sub(12)..r.points().len() - 1), main.at(p.xz())) else { continue };
                    said += &format!(" {:.1}m {:+.2}{}", p.xz().distance(end.xz()), t.level - m.level, if m.dry.is_some() { "dry" } else { "" });
                }
                eprintln!("JOIN {i}->{j} authored {:+.2} trib over main:{said}", end.y - level);
            }
        }
    }
    let lakes = water
''')
open(p,'w').write(s)

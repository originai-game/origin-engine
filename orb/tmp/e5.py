import re
p='crates/og-render/src/systems/water/river.rs'
s=open(p).read()
def one(a,b):
    global s
    assert s.count(a)==1,(s.count(a),a[:80]); s=s.replace(a,b)
one('''            if (1..=ACROSS as usize).contains(&k)
                && let Some(water) = river
                    .on_reach(p.xz(), segments.clone())
                    .filter(|water| water.wet)
            {
                sampled[k] = true;
                p.y = water.level;
''','''            // At a lip it runs to, it draws down onto the water that leaves,
            // sampled a hair short of it, so on the reach.
            let lip = to < n && i == to - 1 && course.station[i].1 == 1.0;
            let at = p.xz() - if lip { 0.001 * course.forward(i) } else { Vec2::ZERO };
            let water = (1..=ACROSS as usize)
                .contains(&k)
                .then(|| river.on_reach(at, segments.clone()))
                .flatten();
            ground[k] = water.filter(|water| !water.wet).map(|water| water.level);
            if let Some(water) = water.filter(|water| water.wet) {
                sampled[k] = true;
                p.y = if lip {
                    super::fall::brink_level(&water)
                } else {
                    water.level
                };
''')
one('''            } else if (1..=ACROSS as usize).contains(&k) {
                p.y -= SKIRT_DEPTH;
            }
            vertices.push''','''            } else if let Some(ground) = ground[k] {
                p.y = ground - SKIRT_DEPTH;
            }
            vertices.push''')
one('extend_banks(&mut vertices[start..], &sampled);','extend_banks(&mut vertices[start..], &sampled, &ground);')
one('''        let mut sampled = [false; ACROSS as usize + 2];
''','''        let mut sampled = [false; ACROSS as usize + 2];
        let mut ground = [None; ACROSS as usize + 2];
''')
a=s.index("        // At a lip it runs to, it draws down onto the water that leaves,\n        // and where none"); b=s.index("        // Behind a fall's foot the pool stands",a)
s=s[:a]+s[b:]
a=s.index("// The sweep can extend past the hydraulic section"); b=s.index("/// A river's ribbon and flow map on the GPU",a)
s=s[:a]+'''// The sweep can extend past the hydraulic section on a bend, and past the
// water where the bed stands out of it. Carry the solved edge on to the skirt,
// level, into the rock that rises there, instead of climbing back to the
// authored level; where the ground (known on the dry section) falls away
// below it instead, as beside a fall's lip, the ribbon goes under that.
// Keep the current zero outside the section and never bridge a dry row.
fn extend_banks(row: &mut [Vertex], sampled: &[bool], ground: &[Option<f32>]) {
    for (end, edge) in [
        (0, sampled.iter().position(|&wet| wet)),
        (row.len() - 1, sampled.iter().rposition(|&wet| wet)),
    ] {
        let Some(edge) = edge else { return };
        let level = row[edge].position[1];
        for k in edge.min(end)..=edge.max(end) {
            let skirt = if k == end { SKIRT_DEPTH } else { 0.0 };
            row[k].position[1] = match ground[k] {
                Some(ground) if ground < level => ground - SKIRT_DEPTH,
                _ => level - skirt,
            };
            row[k].normal = row[edge].normal;
        }
    }
}

'''+s[b:]
open(p,'w').write(s)

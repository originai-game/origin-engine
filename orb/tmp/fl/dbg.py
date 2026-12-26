import sys
p='/home/user/workspace/repo/crates/og-env/src/river/channel.rs'
s=open(p).read()
a="        if self.terrain && weight == 0.0 {\n            let ground = if total > 0.0 {"
assert s.count(a)==1
s=s.replace(a,'''        if std::env::var("DBGS").is_ok() {
            eprintln!("DBG datum {datum}");
            for &(i, w, _) in among {
                let c = self.grid.cells[i];
                let r = read(i);
                eprintln!("DBG  cell {i} w {w:.3} bed {:.3} depth {:.4} wall {} rise {:?} size {:.2} beside {:?}", datum + c.bed, c.depth, self.grid.is_wall(i), r.rise, self.mesh.size(i),
                    self.mesh.beside(i, 8).map(|j| (j, datum + self.grid.cells[j].bed, self.grid.cells[j].depth, self.grid.is_wall(j))).collect::<Vec<_>>());
            }
        }
'''+a)
open(p,'w').write(s)
p='/home/user/workspace/repo/crates/og-render/src/systems/water/river.rs'
s=open(p).read()
a="    let y0 = st[0].at.y;\n"
assert s.count(a)==1
s=s.replace(a,a+'''    for row in 6..9 { for k in 1..4 { let i = row * SECTION + k; if let Some(q) = sweep.spots[i].as_ref() { eprintln!("DBG ==== {row} {k} {:?}", m.vertices[i].position); unsafe { std::env::set_var("DBGS", "1") }; let w = surface.at(&q.at); unsafe { std::env::remove_var("DBGS") }; eprintln!("DBG level {} depth {} dry {:?}", w.level - y0, w.depth, w.dry); } } }
''')
open(p,'w').write(s)

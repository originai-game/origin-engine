f='/home/user/workspace/repo/crates/og-render/src/systems/water/river.rs'
s=open(f).read()
a='        assert_eq!(v.position[1], water.level);\n'
assert s.count(a)==1
s=s.replace(a,a+'        eprintln!("CHUTE x {x:.3} level {:.4} depth {:.4} u {:.3} nx {:.4}", water.level, water.depth, water.velocity.x, v.normal[0]);\n')
open(f,'w').write(s)

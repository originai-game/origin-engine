cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done82
git checkout -q -f --detach f9367c7570
(echo; cat /tmp/fl/newtest.rs) >> crates/og-env/src/river/channel.rs
python3 -I - <<'P'
p='crates/og-env/src/river/channel.rs'
s=open(p).read()
i=s.index("a_risen_pool_is_level")
t=s[i:].replace("            let water = river.at(Vec2::new(x, z)).unwrap();","            let water = river.at(Vec2::new(x, z)).unwrap(); eprintln!(\"P {x} {z:.2} {:.3} depth {:.3} dry {:?} pool {pool:.3} among {:?}\", water.level, water.depth, water.dry, river.channels[0].among(Vec2::new(x,z)-river.grid_origin).iter().map(|&(i,w,_)| (i,w,river.channels[0].grid.is_wall(i),river.channels[0].stage(i),river.channels[0].mesh.size(i))).collect::<Vec<_>>());")
open(p,'w').write(s[:i]+t)
P
bash /tmp/fast.sh cargo test --release -p og-env --lib a_risen -- --nocapture; cp /tmp/sh.log /tmp/fl/t82.log
git checkout -q -f; echo d > /tmp/fl/done82

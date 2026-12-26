# pack.sh: timed world-study bundles at the shipping profile: cp (this branch), cm (main).
cd /home/user/workspace/repo; . .agents/environment
while ! grep -q ALLDONE /tmp/make-main.log 2>/dev/null; do sleep 2; done
timers(){
  sed -i 's/^\( *\)mesh\.refresh(queue, c);/\1let t0 = std::time::Instant::now(); mesh.refresh(queue, c); eprintln!("RIVER {:.4}", t0.elapsed().as_secs_f64() * 1e3);/' crates/og-render/src/systems/water/fields.rs
  sed -i 's/^\( *\)Arc::make_mut(course)\.advance(dt);/\1let t0 = std::time::Instant::now(); Arc::make_mut(course).advance(dt); eprintln!("SOLVE {:.4}", t0.elapsed().as_secs_f64() * 1e3);/' crates/og-runtime/src/bind/water.rs
  python3 -I - <<'P'
p='crates/og-runtime/src/bind/terrain_water.rs'; s=open(p).read()
a='loaded.with_heights(|height| {\n                            River::over_bed('
assert s.count(a)==1
s=s.replace(a,'loaded.with_heights(|height| {\n let t0 = std::time::Instant::now(); let made = River::over_bed(')
b='''                                }),
                            )
                        })'''
assert s.count(b)==1
s=s.replace(b,'''                                }),
                            ); eprintln!("MAKE {:.4}", t0.elapsed().as_secs_f64() * 1e3); made
                        })''')
open(p,'w').write(s)
P
}
one(){ # tag
  timers; git diff --stat -- crates | tail -4
  cargo build -q --release -j 16 -p og-cli -p og-host-node 2>&1 | tail -30
  cp target/release/og /tmp/og-$1; cp target/release/libog_host_node.so /tmp/w-$1.node
  bash /tmp/rtx/stage.sh $1 /tmp/og-$1 /tmp/w-$1.node /tmp/runs-cells.sh
  git restore --staged --worktree --source=HEAD crates
  echo "PACKED $1 $(date)"
}
one cq
git status --short; echo PACKDONE

cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/ship.log 2>&1
env | grep CARGO_PROFILE
one(){ OG_GEN_API_FORCE=1 bash scripts/gen-api.sh; echo "EXIT gen $?"; sed -i 's/^\( *\)Arc::make_mut(course)\.advance(dt);/\1let t0 = std::time::Instant::now(); Arc::make_mut(course).advance(dt); eprintln!("SOLVE {:.4}", t0.elapsed().as_secs_f64() * 1e3);/' crates/og-runtime/src/bind/water.rs
git diff --stat | cat
cargo build --release -p og-cli -p og-host-node || { echo "EXIT build $1 failed"; exit 1; }
[ $? = 0 ] || true; cp target/release/og /tmp/og-$1; cp target/release/libog_host_node.so /tmp/w-$1.node; git checkout -q crates
bash /tmp/rtx/stage2.sh $1 /tmp/og-$1 /tmp/w-$1.node /tmp/runs-final.sh; echo "PACKED $1"; }
one zb
git switch -q --detach fa9cd02be7; one zm; git switch -q water-bank-main; echo SHIPDONE

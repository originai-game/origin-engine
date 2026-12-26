while [ ! -f /tmp/fl/donep ]; do sleep 1; done; rm -f /tmp/fl/donev
BR=water-thin-walls bash /tmp/fl/go.sh cargo test --release -p og-env --lib; cp /tmp/sh.log /tmp/envt-new.log
cd /home/user/workspace/repo; . .agents/environment; git checkout -q e36f5ec7df -- crates/og-env/src/river/mesh.rs; sed -i 's/mesh.faces(&parts, &open)/mesh.faces(\&open)/' crates/og-env/src/river/channel.rs
cargo test --release -p og-env --lib a_wall_thinner > /tmp/envt-old.log 2>&1; git checkout -q -f; echo d > /tmp/fl/donev

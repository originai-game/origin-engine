# Timed world-study bundles of this branch (cn) and of main's rivers (co).
cd /home/user/workspace/repo; . .agents/environment
rm -f /tmp/rtx/cn.tar.gz /tmp/rtx/co.tar.gz
cargo test --release -p og-render --lib systems::water::river 2>&1 | grep -E "^error|FAILED|panicked|test result" -A6
R="crates/og-env/src crates/og-runtime/src/bind/terrain_water.rs"
time_it(){
  sed -i 's/^\( *\)mesh\.refresh(queue, c);/\1let t0 = std::time::Instant::now(); mesh.refresh(queue, c); eprintln!("RIVER {:.4}", t0.elapsed().as_secs_f64() * 1e3);/' crates/og-render/src/systems/water/fields.rs
  sed -i 's/^\( *\)Arc::make_mut(course)\.advance(dt);/\1let t0 = std::time::Instant::now(); Arc::make_mut(course).advance(dt); eprintln!("SOLVE {:.4}", t0.elapsed().as_secs_f64() * 1e3);/' crates/og-runtime/src/bind/water.rs
}
time_it
bash /tmp/water-diag/build.sh cn && bash /tmp/rtx/stage.sh cn /tmp/og-cn /tmp/w-cn.node /tmp/runs-cells.sh
git rm -q --cached crates/og-env/src/river/mesh.rs; rm crates/og-env/src/river/mesh.rs
git checkout -q origin/main -- $R
bash /tmp/water-diag/build.sh co && bash /tmp/rtx/stage.sh co /tmp/og-co /tmp/w-co.node /tmp/runs-cells.sh
git restore --staged --worktree --source=HEAD crates
git status --short; echo PACKED

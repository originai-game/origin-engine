cd /home/user/workspace/repo; . .agents/environment
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_PROFILE_RELEASE_INCREMENTAL=true
cargo test --release -p og-render --lib water > /tmp/rend2.log 2>&1; echo "RENDER $(grep 'test result' /tmp/rend2.log)"
cargo test --release -p og-env --lib river > /tmp/env2.log 2>&1; echo "ENV $(grep 'test result' /tmp/env2.log)"
one(){
  python3 -I /tmp/make.py && cargo build -q --release -j 16 -p og-cli -p og-host-node 2>&1 | grep -v "^warning" | tail -20
  cp target/release/og /tmp/og-$1; cp target/release/libog_host_node.so /tmp/w-$1.node
  for k in 1 2 3; do (cd /tmp/world-study; OG_NATIVE_ADDON=/tmp/w-$1.node OG_ENGINE_PACKAGE=/home/user/workspace/repo/packages/engine OG_RENDERER=none PATH=/usr/local/bin:$PATH timeout 300 /tmp/og-$1 run . --headless --seed 5381 --commands 0.1:quit --json 2>&1 | grep MAKE | sed "s/^/$1 /"); done
  [ $1 = cf ] && bash /tmp/rtx/stage.sh $1 /tmp/og-$1 /tmp/w-$1.node /tmp/runs-shots.sh 2>&1 | tail -3
  git restore --staged --worktree --source=HEAD crates; echo "PACKED $1 $(date)"
}
one cf
git switch -q --detach origin/main && one cg
git switch -q water-cells; git status --short; echo PACKDONE

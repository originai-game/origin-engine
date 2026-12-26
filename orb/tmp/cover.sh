cd /home/user/workspace/repo; . .agents/environment
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_PROFILE_RELEASE_INCREMENTAL=true
cargo test --release -p og-render --lib cover > /tmp/covert.log 2>&1; echo "TESTED $(grep 'test result' /tmp/covert.log)"
one(){
  python3 -I /tmp/timers2.py && cargo build -q --release -j 16 -p og-cli -p og-host-node 2>&1 | grep -v "^warning" | tail -20
  cp target/release/og /tmp/og-$1; cp target/release/libog_host_node.so /tmp/w-$1.node
  bash /tmp/rtx/stage.sh $1 /tmp/og-$1 /tmp/w-$1.node /tmp/runs-cover.sh 2>&1 | tail -3
  git restore --staged --worktree --source=HEAD crates; echo "PACKED $1 $(date)"
}
one mt
git switch -q water-cells && git cherry-pick --no-commit water-cover && one ct
git status --short; echo PACKDONE

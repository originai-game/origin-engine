# world-study bundles: la (main), lb (this branch), with views and frame timings
cd /home/user/workspace/repo; . .agents/environment
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_PROFILE_RELEASE_INCREMENTAL=true
b=$(git branch --show-current)
one(){ cargo build -q --release -j 16 -p og-cli -p og-host-node 2>&1 | grep -v '^warning' | tail -20
  cp target/release/og /tmp/og-$1; cp target/release/libog_host_node.so /tmp/w-$1.node
  bash /tmp/rtx/stage.sh $1 /tmp/og-$1 /tmp/w-$1.node /tmp/runs-shots.sh 2>&1 | tail -3; echo "PACKED $1 $(date)"; }
one lb; git switch -q --detach origin/main && one la; git switch -q $b; echo WORLDDONE

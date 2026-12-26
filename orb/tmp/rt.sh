cd /home/user/workspace/repo; . .agents/environment
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=3 CARGO_PROFILE_RELEASE_INCREMENTAL=true
cargo test --release -p og-render --lib water > /tmp/rend2.log 2>&1
cargo test --release -p og-env --lib river > /tmp/env2.log 2>&1
echo DONE >> /tmp/env2.log

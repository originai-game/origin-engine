#!/bin/bash
# build.sh <tag>: optimised og + host library, copied to /tmp/og-<tag>, /tmp/w-<tag>.node
cd /home/user/workspace/repo && . .agents/environment
export CARGO_PROFILE_RELEASE_LTO=off CARGO_PROFILE_RELEASE_CODEGEN_UNITS=16 CARGO_PROFILE_RELEASE_OPT_LEVEL=2 CARGO_PROFILE_RELEASE_INCREMENTAL=true
cargo build -q --release -j 16 -p og-cli -p og-host-node 2>&1 | tail -40
cp target/release/og /tmp/og-$1.tmp && mv /tmp/og-$1.tmp /tmp/og-$1 && cp target/release/libog_host_node.so /tmp/w-$1.node && ls -la /tmp/og-$1 /tmp/w-$1.node

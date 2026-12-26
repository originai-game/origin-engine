cd /home/user/workspace/repo; git checkout -q --detach water-light-3; . .agents/environment
mkdir -p crates/og-render/examples; cp /tmp/water-optics/{lt,waters}.rs crates/og-render/examples/
bash /tmp/fast.sh cargo build --release -p og-render --example lt --example waters; cp target/release/examples/{lt,waters} /tmp/water-optics/ ; mv /tmp/water-optics/waters /tmp/water-optics/waters-l4; rm -r crates/og-render/examples
export XDG_RUNTIME_DIR=/tmp; /tmp/water-optics/lt
bash /tmp/fast.sh cargo test --release -p og-render --test tests --no-run
$(grep 'tests/' /tmp/sh.log | grep -oE 'target/release/[^)]*'|tail -1) shaders 2>&1 | tail -4
echo LTDONE

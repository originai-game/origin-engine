cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done4; exec > /tmp/fl/b4.log 2>&1
one() { git checkout -q --detach $1 || return 1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1; mkdir -p crates/og-render/examples; cp /tmp/fl/warmth.rs crates/og-render/examples/
bash /tmp/fast.sh cargo build --release -p og-render --example warmth; grep -A9 '^error' /tmp/sh.log | head -40; tail -1 /tmp/sh.log; cp target/release/examples/warmth /tmp/fl/warmth-$2; rm -r crates/og-render/examples; }
rm -f /tmp/fl/warmth-pre /tmp/fl/warmth-main
one water-lamps-3 pre; one $(cat /tmp/fl/merge.sha) main
git checkout -q --detach water-bed-foam; git status --short; df -h /tmp | tail -1; echo DONE > /tmp/fl/done4

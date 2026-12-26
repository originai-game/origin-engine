cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done80
git checkout -q -f --detach $1; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
sed -i '/^pub struct Place {/,/^}/s/^    course:/    pub course:/' crates/og-env/src/river.rs
cat /tmp/fl/scratch2.rs >> crates/og-render/src/systems/water/river.rs
python3 -I /tmp/fl/dbg.py
RD=/tmp/rd-a/0.txt bash /tmp/fast.sh cargo test --release -p og-render --lib scratch_ribbon -- --nocapture; cp /tmp/sh.log /tmp/fl/dbg.log
git checkout -q -f; echo d > /tmp/fl/done80

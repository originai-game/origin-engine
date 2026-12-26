# b18.sh <commit>: the offline ribbon over the dumped beds
cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done18
git checkout -q -f --detach $1; [ -n "$2" ] && (cd /tmp/wl && git diff) | git apply
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
sed -i '/^pub struct Place {/,/^}/s/^    course:/    pub course:/' crates/og-env/src/river.rs
cat /tmp/fl/scratch2.rs >> crates/og-render/src/systems/water/river.rs
RD=$(ls ${RDS:-/tmp/rd-a/*.txt /tmp/rd-r/*.txt} | tr '\n' ',' | sed 's/,$//') bash /tmp/fast.sh cargo test --release -p og-render --lib scratch_ribbon -- --nocapture; cp /tmp/sh.log /tmp/fl/rib.log
git checkout -q -f; echo DONE > /tmp/fl/done18

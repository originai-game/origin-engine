cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done22; : > /tmp/fl/old.log
for old in 1 0; do git checkout -q -f --detach water-head
[ $old = 1 ] && sed -i 's/let most = if self.grid.is_wall(i) {/let most = if false \&\& self.grid.is_wall(i) {/' crates/og-env/src/river/channel.rs
echo "OLD=$old changed: $(git diff --stat | tail -1)" >> /tmp/fl/old.log
bash /tmp/fast.sh cargo test --release -p og-env --lib river; grep -E "panicked|^test result|FAILED|^error" -A1 /tmp/sh.log >> /tmp/fl/old.log; done
git checkout -q -f; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
df -h /tmp | tail -1 >> /tmp/fl/old.log; bash /tmp/chk.sh; echo DONE > /tmp/fl/done22

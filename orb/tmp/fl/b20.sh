cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done20
git checkout -q -f --detach water-head; python3 - <<'P'
f='crates/og-env/src/river/channel.rs'; s=open(f).read(); a="let most = if self.grid.is_wall(i) {"; assert a in s
open(f,'w').write(s.replace(a,"let most = if false && self.grid.is_wall(i) {"))
P
bash /tmp/fast.sh cargo test --release -p og-env --lib water_beside_a_dry_rock; grep -E "panicked|^test " -A1 /tmp/sh.log > /tmp/fl/old.log
git checkout -q -f; OG_GEN_API_FORCE=1 bash scripts/gen-api.sh > /tmp/gen.log 2>&1
bash /tmp/chk.sh; echo DONE > /tmp/fl/done20

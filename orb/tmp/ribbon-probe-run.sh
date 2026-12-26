# Appends the probe to the final code, compares against main's 40 outputs, removes it again.
cd /home/user/workspace/repo; . .agents/environment
F=crates/og-render/src/systems/water/river.rs
cp $F /tmp/river.final.rs
sed -n '/^mod scratch_probe/,$p' /tmp/river.probe.rs > /tmp/probe.mod
(echo; echo '#[cfg(test)]'; cat /tmp/probe.mod) >> $F
cargo test --release -p og-render --lib systems::water::river -- --nocapture --test-threads 1 > /tmp/ribbon2.log 2>&1
cp /tmp/river.final.rs $F
echo "SAME total $(grep -c 'SAME' /tmp/ribbon2.log) false $(grep 'SAME' /tmp/ribbon2.log | grep -vc 'true$')"
grep -E "COST|test result|^error" /tmp/ribbon2.log
git diff --stat; grep -c scratch $F

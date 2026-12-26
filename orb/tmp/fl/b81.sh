cd /home/user/workspace/repo; . .agents/environment; rm -f /tmp/fl/done81
git checkout -q -f --detach f9367c7570
# old code with the new test
sed -n '/^\/\/\/ Water dammed over its course/,$p' /tmp/fl/channel-new.rs > /tmp/fl/newtest.rs; (echo; cat /tmp/fl/newtest.rs) >> crates/og-env/src/river/channel.rs
bash /tmp/fast.sh cargo test --release -p og-env --lib river; cp /tmp/sh.log /tmp/fl/t81-old.log
cp /tmp/fl/channel-new.rs crates/og-env/src/river/channel.rs
bash /tmp/fast.sh cargo test --release -p og-env --lib; cp /tmp/sh.log /tmp/fl/t81-new.log
git checkout -q -f; echo d > /tmp/fl/done81

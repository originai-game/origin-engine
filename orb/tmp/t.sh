cd /home/user/workspace/repo
cp /tmp/next/shallow.rs crates/og-env/src/river/shallow.rs
python3 -I /tmp/clock.py; bash /tmp/dumprun.sh new; grep -E "^error" -A7 /tmp/dump-new.log | head -40; grep -E "CLOCK|^T" /tmp/dump-new.log; diff <(grep HASH /tmp/dump-prev.log) <(grep HASH /tmp/dump-new.log) > /dev/null && echo SAMEBITS
cp /tmp/next/shallow.rs crates/og-env/src/river/shallow.rs; cp /tmp/next/river.rs crates/og-env/src/river.rs; cp /tmp/scratch_dump.rs crates/og-env/examples/

cd /home/user/workspace/repo; git switch -q --detach origin/water-bank
bash /tmp/fast.sh cargo test --release -p og-render --lib --no-run
cp "$(grep -oE 'target/release/[^)]*' /tmp/sh.log | tail -1)" /tmp/libtest-bank; tail -3 /tmp/sh.log
git switch -q water-falls-budget; echo BANKDONE

cd /home/user/workspace/repo; . .agents/environment
bash /tmp/fast.sh cargo test --release -p og-worldgen --lib --tests; grep -E "test result|panicked|^error|FAILED|left|right" -A3 /tmp/sh.log > /tmp/w3.log
: > /tmp/w2.log; bash /tmp/db2.sh; bash /tmp/dump2.sh; cp /tmp/sh.log /tmp/dv3.log; echo W3DONE >> /tmp/w3.log

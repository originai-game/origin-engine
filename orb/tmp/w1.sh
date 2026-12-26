bash /tmp/fast.sh cargo test --release -p og-worldgen --lib -- water; grep -E "test result|panicked|^error|FAILED" -A6 /tmp/sh.log > /tmp/w1.log
bash /tmp/fast.sh cargo test --release -p og-env --lib river; grep -E "test result|panicked|^error|FAILED" -A6 /tmp/sh.log >> /tmp/w1.log; echo W1DONE >> /tmp/w1.log

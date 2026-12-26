bash /tmp/fast.sh cargo test --release -p og-worldgen --lib --tests; grep -E "test result|panicked|^error|FAILED" -A4 /tmp/sh.log > /tmp/w6.log; echo W6DONE >> /tmp/w6.log

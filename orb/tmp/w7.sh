bash /tmp/fast.sh cargo test --release -p og-render --lib -- water::river; grep -E "test result|panicked|^error|FAILED" -A6 /tmp/sh.log > /tmp/w7.log
bash /tmp/fast.sh cargo test --release -p og-env --lib river; grep -E "test result|panicked|^error|FAILED" -A6 /tmp/sh.log >> /tmp/w7.log; echo W7DONE >> /tmp/w7.log

cd /home/user/workspace/repo; . .agents/environment
rm -f /tmp/t1.log
{ cargo test --release -p og-env --lib river; echo "EXIT env $?"
cargo test --release -p og-worldgen; echo "EXIT worldgen $?"
cargo test --release -p og-render --lib -- systems::water fluid; echo "EXIT render $?"
cargo test --release -p og-cook; echo "EXIT cook $?"
cargo build --release -p og-cli -p og-host-node; echo "EXIT build $?"; echo ALLDONE; } > /tmp/t1.log 2>&1

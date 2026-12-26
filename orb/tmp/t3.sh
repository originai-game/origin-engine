cd /home/user/workspace/repo; . .agents/environment; exec > /tmp/t3.log 2>&1
OG_GEN_API_FORCE=1 bash scripts/gen-api.sh; echo "EXIT gen $?"
cargo test --release -p og-env --lib river; echo "EXIT env $?"
cargo test --release -p og-worldgen --lib --tests; echo "EXIT worldgen $?"
cargo test --release -p og-render --lib -- water fluid; echo "EXIT render $?"
echo ALLDONE
